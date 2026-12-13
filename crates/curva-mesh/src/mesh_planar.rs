//! Rhino 8's PlanarMesh, as far as Curva matches it (probes on 13 December 2026: raw in
//! `C:\curva-scratch\mesh\item24-planarmesh-probes-raw.txt`, `item24-planarmesh-probes2-raw.txt`
//! and `item24-planarmesh-strips-raw.txt`).
//!
//! A closed planar outline with four corners that form a rectangle is filled with a quad grid of
//! four cells along each side, whatever the lengths: Rhino gives that for squares of 4 and 8, for a
//! 3 × 2 rectangle, and for strips 1 × 2 to 1 × 8. Any other closed outline is filled with
//! triangles by [`Mesh::from_polyline`] (the MeshPolyline fill). The outline's corners are kept
//! exactly, the mesh lies flat in the outline's plane, and there are no gaps.
//!
//! Known differences from Rhino: a strip longer than 8 along its long side (Rhino gives 5 cells
//! for 1 × 10, 7 × 3 for 1 × 20 and 8 × 2 for 1 × 40, where this gives 4 × 4), and the triangle,
//! the regular hexagon and the circle, which Rhino does not fill with triangles of this kind.

use crate::triangulate::newell_normal;
use crate::{Mesh, MeshError, Point};

/// Cells along each side of a rectangle, as Rhino's probes give them.
const CELLS: usize = 4;

/// The corners of a rectangle, as a grid of vertices and quad faces, or `None` if the outline has
/// other than four corners or they do not form a rectangle.
fn rectangle_grid(points: &[Point]) -> Option<(Vec<Point>, Vec<[u32; 4]>)> {
    let [p0, p1, p2, p3] = points else {
        return None;
    };
    let sub = |a: Point, b: Point| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let len = |a: Point| dot(a, a).sqrt();
    let cross = |a: Point, b: Point| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let a = sub(*p1, *p0);
    let b = sub(*p3, *p0);
    let (la, lb) = (len(a), len(b));
    if la <= 0.0 || lb <= 0.0 || dot(a, b).abs() > 1e-9 * la * lb {
        return None;
    }
    // p2 must be p1 + b, so the fourth corner closes the rectangle.
    let off = sub(*p2, *p1);
    let tol = 1e-9 * (la + lb);
    if (0..3).any(|i| (off[i] - b[i]).abs() > tol) {
        return None;
    }
    let mut vertices = Vec::with_capacity((CELLS + 1) * (CELLS + 1));
    for i in 0..=CELLS {
        for j in 0..=CELLS {
            let s = i as f64 / CELLS as f64;
            let l = j as f64 / CELLS as f64;
            vertices.push([
                p0[0] + s * a[0] + l * b[0],
                p0[1] + s * a[1] + l * b[1],
                p0[2] + s * a[2] + l * b[2],
            ]);
        }
    }
    let index = |i: usize, j: usize| u32::try_from(i * (CELLS + 1) + j).unwrap_or(u32::MAX);
    // Faces run along a then b, so their normal is a x b. Turn them to the outline's own normal.
    let flip = dot(newell_normal(points), cross(a, b)) < 0.0;
    let mut faces = Vec::with_capacity(CELLS * CELLS);
    for i in 0..CELLS {
        for j in 0..CELLS {
            let quad = [
                index(i, j),
                index(i + 1, j),
                index(i + 1, j + 1),
                index(i, j + 1),
            ];
            faces.push(if flip {
                [quad[0], quad[3], quad[2], quad[1]]
            } else {
                quad
            });
        }
    }
    Some((vertices, faces))
}

impl Mesh {
    /// The planar fill of a closed outline, as Rhino's PlanarMesh is matched here: a quad grid on a
    /// rectangle, triangles on any other outline (see the module notes). `points` are the corners,
    /// the first not repeated at the end.
    ///
    /// # Errors
    /// With fewer than three corners, or points that are not finite numbers.
    // CUSTOM MESH OPERATION: planar-mesh
    pub fn planar_from_polyline(points: &[Point]) -> Result<Self, MeshError> {
        match rectangle_grid(points) {
            Some((vertices, faces)) => Mesh::new(vertices, faces.as_slice()),
            None => Mesh::from_polyline(points),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    fn rect(w: f64, h: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]]
    }

    fn quads(m: &Mesh) -> usize {
        m.faces().filter(|f| f.len() == 4).count()
    }

    #[test]
    fn a_square_is_four_cells_a_side_as_in_rhino() {
        let m = Mesh::planar_from_polyline(&rect(8.0, 8.0)).unwrap();
        assert_eq!(m.vertices().len(), 25);
        assert_eq!(quads(&m), 16);
        assert_eq!(m.faces().count(), 16);
    }

    #[test]
    fn a_rectangle_is_four_cells_a_side_as_in_rhino() {
        // Rhino 8 (13 December 2026): 3 × 2 gives four cells along each side, 0.75 x 0.5.
        let m = Mesh::planar_from_polyline(&rect(3.0, 2.0)).unwrap();
        assert_eq!(m.vertices().len(), 25);
        assert_eq!(quads(&m), 16);
    }

    #[test]
    fn a_short_strip_is_four_cells_a_side_as_in_rhino() {
        // Rhino 8: 1 x 2, 1 x 3, 1 x 4, 1 x 6 and 1 x 8 all give 4 x 4.
        for w in [2.0, 3.0, 4.0, 6.0, 8.0] {
            let m = Mesh::planar_from_polyline(&rect(w, 1.0)).unwrap();
            assert_eq!(quads(&m), 16, "1 x {w}");
        }
    }

    #[test]
    fn a_long_strip_is_four_by_four_too_a_known_difference() {
        // Rhino 8 gives 5 x 4 cells on 1 x 10, 7 x 3 on 1 x 20 and 8 x 2 on 1 x 40 (raw in
        // item24-planarmesh-strips-raw.txt); this gives 4 x 4 on each. Listed in the PR.
        let m = Mesh::planar_from_polyline(&rect(10.0, 1.0)).unwrap();
        assert_eq!(quads(&m), 16);
    }

    #[test]
    fn a_non_rectangle_is_filled_with_triangles() {
        let l = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 2.0, 0.0],
            [2.0, 2.0, 0.0],
            [2.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ];
        let m = Mesh::planar_from_polyline(&l).unwrap();
        assert_eq!(quads(&m), 0);
        assert!(m.faces().all(|f| f.len() == 3));
    }

    #[test]
    fn the_grid_keeps_the_outline_and_its_face_direction() {
        let m = Mesh::planar_from_polyline(&rect(4.0, 4.0)).unwrap();
        // The first face runs anticlockwise seen from above, as the outline does.
        let f = m.faces().next().unwrap();
        let p = |i: u32| m.vertices()[i as usize];
        let cross_z = (p(f[1])[0] - p(f[0])[0]) * (p(f[2])[1] - p(f[0])[1])
            - (p(f[1])[1] - p(f[0])[1]) * (p(f[2])[0] - p(f[0])[0]);
        assert!(cross_z > 0.0);
        // Its corners are the outline's extent.
        let xs = m.vertices().iter().map(|v| v[0]);
        assert_eq!(xs.clone().fold(f64::MAX, f64::min), 0.0);
        assert_eq!(xs.fold(f64::MIN, f64::max), 4.0);
    }
}
