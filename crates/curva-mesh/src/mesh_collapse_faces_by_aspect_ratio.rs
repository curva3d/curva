//! CollapseMeshFacesByAspectRatio: each triangle whose aspect ratio is at least the value is collapsed,
//! one after another, as CollapseMeshFacesByArea collapses faces by area (see
//! mesh_collapse_faces_by_area.rs in the same stream).
//!
//! Measured in Rhino 8 on 12 December 2026, headless, through the RhinoCommon method
//! `Mesh.CollapseFacesByByAspectRatio(aspectRatio)` (the double "By" is in the name). The command's own
//! prompt and default were read on screen on 14 December 2026 (a window "Collapse mesh faces by aspect ratio", starting at 3 to 1).
//!
//! - **Aspect ratio:** the longest edge over the shortest altitude, which for a triangle is `L² / |cross|`
//!   (`L` the longest edge, `|cross|` the length of the cross product of two edges). The longest edge over
//!   the shortest edge is ruled out: a 2-3-4 triangle (ratio 2.75 here, 2.0 that way) collapsed at 2.5 and
//!   stayed at 2.9. Forms built on the inradius or circumradius were ruled out by the same runs.
//! - **Inclusive:** a triangle collapses when its ratio is at least the value. The triangle with corners
//!   (0, 0), (4, 0), (2, 2) has ratio exactly 2.0: it collapsed at 2.0 and stayed at 2.1.
//! - **Zero area:** a collinear triangle collapsed at 1e6, so its ratio is infinite here.
//! - **Zero or negative:** every triangle collapses, and the mesh comes out empty ("Output mesh is invalid.").
//! - **How a face goes:** see `mesh_collapse_common.rs`, as for CollapseMeshFacesByArea.
//! - **Every face qualifying:** Rhino empties the mesh, so Curva returns no mesh (`None`) and the object
//!   is deleted.
//! - **Quads:** the ratio is `Mesh::rhino_face_aspect_ratios`' (curva3d/curva#1277): the quad is cut
//!   along its shorter diagonal and the larger ratio of the two triangles taken. A square is 2.
//! - **Order and count:** as CollapseMeshFacesByArea: chosen once, taken in order, counting the faces
//!   that went.
//! - Polygons of more than four corners are left alone.

use crate::mesh_collapse_common::with_faces_closed;
use crate::mesh_faces_by_aspect_ratio::rhino_points_aspect_ratio;
use crate::{Mesh, Point};

impl Mesh {
    /// The mesh with each triangle and quad collapsed whose aspect ratio is at least `aspect_ratio`,
    /// chosen once, and the number of faces that went. `None` when no faces are left, so
    /// the object is deleted, as Rhino does with an empty mesh. See the module notes.
    #[must_use]
    // CUSTOM MESH OPERATION: collapse-mesh-faces-by-aspect-ratio
    pub fn with_faces_collapsed_by_aspect_ratio(&self, aspect_ratio: f64) -> (Option<Self>, usize) {
        with_faces_closed(self, |points| {
            points.len() <= 4 && ratio(points) >= aspect_ratio
        })
    }
}

/// The aspect ratio of face `face`; a face with no area is infinitely long, as Rhino collapses one
/// at any value.
fn ratio(points: &[Point]) -> f64 {
    let ratio = rhino_points_aspect_ratio(points);
    if ratio > 0.0 { ratio } else { f64::INFINITY }
}

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    /// A triangle with sides `a` (point 0 to 1), `b` (point 0 to 2) and `c` (point 1 to 2), placed
    /// `off` along x.
    fn sides_points(a: f64, b: f64, c: f64, off: f64) -> [Point; 3] {
        let x = (a * a + b * b - c * c) / (2.0 * a);
        let y = (b * b - x * x).sqrt();
        [[off, 0.0, 0.0], [off + a, 0.0, 0.0], [off + x, y, 0.0]]
    }

    /// Triangles with the given sides, each 100 apart along x, so no two share a point.
    fn triangles(sides: &[(f64, f64, f64)]) -> Mesh {
        let mut points: Vec<Point> = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for (k, &(a, b, c)) in sides.iter().enumerate() {
            let i = points.len() as u32;
            points.extend(sides_points(a, b, c, 100.0 * k as f64));
            faces.push(vec![i, i + 1, i + 2]);
        }
        Mesh::new(points, &faces[..]).unwrap()
    }

    /// Sides 1, 1 and 1: an equilateral, aspect ratio about 1.15.
    const E: (f64, f64, f64) = (1.0, 1.0, 1.0);
    /// Sides 2, 3 and 4: aspect ratio about 2.75.
    const D: (f64, f64, f64) = (2.0, 3.0, 4.0);
    /// Sides 3, 4 and 5: aspect ratio 5 / 2.4, about 2.08.
    const C: (f64, f64, f64) = (3.0, 4.0, 5.0);

    /// The longest edge of face `face`.
    fn longest_edge(mesh: &Mesh, face: usize) -> f64 {
        let corners = mesh.face(face);
        let p = mesh.vertices();
        (0..3)
            .map(|k| {
                let (a, b) = (p[corners[k] as usize], p[corners[(k + 1) % 3] as usize]);
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
            })
            .fold(0.0, f64::max)
    }

    /// The mesh left, and the count, for a case where a mesh must be left.
    fn left((mesh, n): (Option<Mesh>, usize)) -> (Mesh, usize) {
        (mesh.expect("a mesh is left"), n)
    }

    #[test]
    fn a_triangle_at_or_above_the_value_collapses_with_its_points() {
        // Rhino 8, at 2.5 on [D, E]: D (ratio 2.75) went; E stayed; 1 face and 3 points left.
        let (mesh, n) = left(triangles(&[D, E]).with_faces_collapsed_by_aspect_ratio(2.5));
        assert_eq!(n, 1);
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (1, 3));
        assert!((longest_edge(&mesh, 0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_triangle_below_the_value_stays() {
        // Rhino 8, at 2.9 and 3.0 on [D, E]: D (ratio 2.75) stayed.
        for value in [2.9, 3.0] {
            let (mesh, n) = left(triangles(&[D, E]).with_faces_collapsed_by_aspect_ratio(value));
            assert_eq!(n, 0);
            assert_eq!(mesh.face_count(), 2);
        }
    }

    #[test]
    fn the_value_is_inclusive() {
        // Rhino 8: the triangle with corners (0, 0), (4, 0), (2, 2) has ratio exactly 2.0. It collapsed at
        // 2.0 and stayed at 2.1; the equilateral beside it stayed at both.
        let base = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [2.0, 2.0, 0.0]];
        let mut points: Vec<Point> = base.to_vec();
        points.extend(sides_points(1.0, 1.0, 1.0, 100.0));
        let faces: Vec<Vec<u32>> = vec![vec![0, 1, 2], vec![3, 4, 5]];
        let mesh = || Mesh::new(points.clone(), &faces[..]).unwrap();
        let (at_two, n) = left(mesh().with_faces_collapsed_by_aspect_ratio(2.0));
        assert_eq!((n, at_two.face_count()), (1, 1));
        let (at_two_point_one, n) = left(mesh().with_faces_collapsed_by_aspect_ratio(2.1));
        assert_eq!((n, at_two_point_one.face_count()), (0, 2));
    }

    #[test]
    fn a_zero_area_triangle_is_infinitely_long() {
        // Rhino 8, at 1e6 on a collinear triangle and an equilateral: the collinear one went.
        let collinear = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        let mut points: Vec<Point> = collinear.to_vec();
        points.extend(sides_points(1.0, 1.0, 1.0, 100.0));
        let faces: Vec<Vec<u32>> = vec![vec![0, 1, 2], vec![3, 4, 5]];
        let mesh = Mesh::new(points, &faces[..]).unwrap();
        let (mesh, n) = left(mesh.with_faces_collapsed_by_aspect_ratio(1.0e6));
        assert_eq!(n, 1);
        assert_eq!(mesh.face_count(), 1);
        assert!((longest_edge(&mesh, 0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn zero_or_negative_collapses_every_triangle_and_leaves_no_mesh() {
        // Rhino 8, at 0 and -1 on [E, C]: both went and the mesh came out empty (returned 2 each).
        for value in [0.0, -1.0] {
            let (mesh, n) = triangles(&[E, C]).with_faces_collapsed_by_aspect_ratio(value);
            assert_eq!(n, 2);
            assert!(
                mesh.is_none(),
                "an empty result is no mesh, so the object is deleted"
            );
        }
    }

    #[test]
    fn two_lone_faces_that_both_qualify_leave_no_mesh() {
        // Rhino 8: a value every face passes empties the mesh, and two lone faces gave a count of 2.
        let (mesh, n) = triangles(&[E, E]).with_faces_collapsed_by_aspect_ratio(1.0);
        assert_eq!(n, 2);
        assert!(mesh.is_none());
    }

    #[test]
    fn a_strip_where_every_face_qualifies_leaves_no_mesh() {
        // Rhino 8: at 2.0 and 1.5 Rhino empties the six-triangle strip.
        for value in [2.0, 1.5] {
            let (mesh, _) = strip().with_faces_collapsed_by_aspect_ratio(value);
            assert!(mesh.is_none(), "at {value}");
        }
    }

    /// Six triangles in a strip, as in mesh_collapse_faces_by_edge_length.rs.
    fn strip() -> Mesh {
        let points: Vec<Point> = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [7.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [3.0, 1.0, 0.0],
            [7.0, 1.0, 0.0],
        ];
        let faces: Vec<Vec<u32>> = vec![
            vec![0, 1, 5],
            vec![0, 5, 4],
            vec![1, 2, 6],
            vec![1, 6, 5],
            vec![2, 3, 7],
            vec![2, 7, 6],
        ];
        Mesh::new(points, &faces[..]).unwrap()
    }

    #[test]
    fn connected_faces_on_the_strip_at_four() {
        // Rhino 8, at 4.0 on the strip: the two 4.25 faces went; 4 faces and 6 points left.
        let (mesh, _) = left(strip().with_faces_collapsed_by_aspect_ratio(4.0));
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (4, 6));
    }

    /// Quads on a grid of the given lines.
    fn grid(xs: &[f64], ys: &[f64]) -> Mesh {
        let points: Vec<Point> = ys
            .iter()
            .flat_map(|&y| xs.iter().map(move |&x| [x, y, 0.0]))
            .collect();
        let n = xs.len() as u32;
        let faces: Vec<Vec<u32>> = (0..ys.len() as u32 - 1)
            .flat_map(|j| (0..n - 1).map(move |i| j * n + i))
            .map(|a| vec![a, a + 1, a + n + 1, a + n])
            .collect();
        Mesh::new(points, &faces[..]).unwrap()
    }

    #[test]
    fn a_thin_quad_collapses_as_rhinos() {
        // Rhino 8 (curva3d/curva#1277): three quads 2, 10 and 2 wide at 3 leave a triangle and a quad;
        // at 11 nothing changes.
        let strip = grid(&[0.0, 2.0, 12.0, 14.0], &[0.0, 1.0]);
        let (mesh, n) = left(strip.with_faces_collapsed_by_aspect_ratio(3.0));
        let mut sides: Vec<usize> = mesh.faces().map(<[u32]>::len).collect();
        sides.sort_unstable();
        assert_eq!((n, sides), (1, vec![3, 4]));
        assert_eq!(strip.with_faces_collapsed_by_aspect_ratio(11.0).1, 0);
    }
}
