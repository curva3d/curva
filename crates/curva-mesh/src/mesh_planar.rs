//! Rhino 8's PlanarMesh, as far as Curva matches it (#1132 draft; probes 13 December 2026, raw in
//! `C:\curva-scratch\mesh\item24-planarmesh-probes-raw.txt` and `item24-planarmesh-probes2-raw.txt`).
//!
//! A closed planar outline with four corners that form a rectangle is filled with a quad grid: four
//! cells along the shorter side, and along the longer side as many as keep the cells near square.
//! Any other closed outline is filled with triangles by [`Mesh::from_polyline`] (the MeshPolyline
//! fill). The outline's corners are kept exactly, the mesh lies flat in the outline's plane, and
//! there are no gaps.
//!
//! Rhino's counts differ from this rule on some probes (listed in the PR): a 3 × 2 rectangle has
//! four cells along its long side in Rhino, six here; a 1 × 10 strip has five, forty here; the
//! triangle, the regular hexagon and the circle are not filled the same way.

use crate::triangulate::newell_normal;
use crate::{Mesh, MeshError, Point};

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
    // Short side first, long side second.
    let (short, long, ls, ll) = if la <= lb { (a, b, la, lb) } else { (b, a, lb, la) };
    let short_cells = 4_usize;
    let long_cells = (ll / (ls / short_cells as f64)).round().max(1.0) as usize;
    let mut vertices = Vec::with_capacity((short_cells + 1) * (long_cells + 1));
    for i in 0..=short_cells {
        for j in 0..=long_cells {
            let s = i as f64 / short_cells as f64;
            let l = j as f64 / long_cells as f64;
            vertices.push([
                p0[0] + s * short[0] + l * long[0],
                p0[1] + s * short[1] + l * long[1],
                p0[2] + s * short[2] + l * long[2],
            ]);
        }
    }
    let index = |i: usize, j: usize| u32::try_from(i * (long_cells + 1) + j).unwrap_or(u32::MAX);
    // Faces run along the short then the long side: their normal is short x long. Turn them to
    // the outline's own normal.
    let outline_normal = newell_normal(points);
    let face_normal = cross(short, long);
    let flip = dot(outline_normal, face_normal) < 0.0;
    let mut faces = Vec::with_capacity(short_cells * long_cells);
    for i in 0..short_cells {
        for j in 0..long_cells {
            let quad = [index(i, j), index(i + 1, j), index(i + 1, j + 1), index(i, j + 1)];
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
            Some((vertices, faces)) => Mesh::new(vertices, &faces),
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
    fn a_rectangle_has_four_cells_on_the_short_side_and_near_square_cells() {
        // Rhino gives four cells along each side here (cells 0.75 x 0.5); this rule gives six
        // along the long side (a known difference, listed in the PR).
        let m = Mesh::planar_from_polyline(&rect(3.0, 2.0)).unwrap();
        assert_eq!(m.vertices().len(), (4 + 1) * (6 + 1));
        assert_eq!(quads(&m), 24);
    }

    #[test]
    fn a_strip_follows_the_rule_not_rhino_known_difference() {
        // Rhino gives five cells along the 10 side; this rule gives forty (0.25-wide cells).
        let m = Mesh::planar_from_polyline(&rect(10.0, 1.0)).unwrap();
        assert_eq!(quads(&m), 160);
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
