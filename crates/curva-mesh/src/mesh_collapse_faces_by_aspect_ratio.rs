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
//! - **Lone faces:** a face that shares no point with another is removed with its points, as in
//!   CollapseMeshFacesByArea.
//! - **Every face qualifying:** Rhino empties the mesh, so Curva returns no mesh (`None`) and the object is
//!   deleted. The last face goes with the others: CollapseMeshFace refuses it, this command does not.
//! - **The count:** not the face count, and not matched: 2 for two lone faces, 0 when a zero-area face went,
//!   3 for six strip faces. Curva returns the faces collapsed.
//! - **Connected:** on a strip of six triangles, a value of 4.0 leaves 4 faces and 6 points in Rhino; at 2.0
//!   or 1.5 Rhino empties the strip.
//! - **Not measured:** quads and other polygons. They are never collapsed here.

use crate::mesh::NewCorner;
use crate::{Mesh, Point};

impl Mesh {
    /// The mesh with each triangle collapsed whose aspect ratio is at least `aspect_ratio`, tried from the
    /// first face, and the number of faces collapsed directly. `None` when no faces are left, so the object
    /// is deleted, as Rhino does with an empty mesh. See the module notes.
    #[must_use]
    // CUSTOM MESH OPERATION: collapse-mesh-faces-by-aspect-ratio
    pub fn with_faces_collapsed_by_aspect_ratio(&self, aspect_ratio: f64) -> (Option<Self>, usize) {
        let mut mesh = self.clone();
        let mut collapsed = 0;
        let mut face = 0;
        while face < mesh.face_count() {
            let next = if !qualifies(&mesh, face, aspect_ratio) {
                None
            } else if mesh.face_count() == 1 {
                // The last face goes with the others, and no mesh is left.
                return (None, collapsed + 1);
            } else if is_lone(&mesh, face) {
                Some(without_face_and_points(&mesh, face))
            } else {
                mesh.with_face_collapsed(face).ok().map(|(next, _)| next)
            };
            match next {
                // The face that moved into this place is tried next.
                Some(next) => {
                    mesh = next;
                    collapsed += 1;
                }
                None => face += 1,
            }
        }
        (Some(mesh), collapsed)
    }
}

// The helpers below are free functions, not methods, so this module's names cannot clash with the
// methods of other collapse modules on `Mesh`. `is_lone` and `without_face_and_points` repeat those in
// mesh_collapse_faces_by_area.rs and mesh_collapse_faces_by_edge_length.rs; one copy should move to a
// shared place once the three have landed.

/// Whether face `face` is a triangle whose aspect ratio is at least `aspect_ratio`.
fn qualifies(mesh: &Mesh, face: usize, aspect_ratio: f64) -> bool {
    triangle_aspect(mesh, face).is_some_and(|ratio| ratio >= aspect_ratio)
}

/// The aspect ratio of triangle `face`: its longest edge over its shortest altitude, `L² / |cross|`.
/// Infinite for a zero-area triangle; `None` for a face that is not a triangle.
fn triangle_aspect(mesh: &Mesh, face: usize) -> Option<f64> {
    let &[a, b, c] = mesh.face(face) else {
        return None;
    };
    let points = mesh.vertices();
    let (p, q, r) = (points[a as usize], points[b as usize], points[c as usize]);
    let (pq, pr, qr) = (sub(q, p), sub(r, p), sub(r, q));
    let longest_sq = [pq, pr, qr]
        .into_iter()
        .map(|edge| dot(edge, edge))
        .fold(0.0, f64::max);
    let normal = cross(pq, pr);
    let twice_area = dot(normal, normal).sqrt();
    Some(if twice_area > 0.0 {
        longest_sq / twice_area
    } else {
        f64::INFINITY
    })
}

/// Whether no other face uses a point of face `face`.
fn is_lone(mesh: &Mesh, face: usize) -> bool {
    let corners = mesh.face(face);
    mesh.faces()
        .enumerate()
        .all(|(g, other)| g == face || other.iter().all(|v| !corners.contains(v)))
}

/// The mesh without face `face`, and without the points only it used.
fn without_face_and_points(mesh: &Mesh, face: usize) -> Mesh {
    let gone = mesh.face(face).to_vec();
    let kept: Vec<u32> = (0..mesh.vertex_count() as u32)
        .filter(|v| !gone.contains(v))
        .collect();
    // `rebuilt` takes each corner's vertex as its number in the new mesh, so map old to new.
    let mut new_of = vec![0u32; mesh.vertex_count()];
    for (new, &old) in kept.iter().enumerate() {
        new_of[old as usize] = new as u32;
    }
    let faces: Vec<Vec<NewCorner>> = (0..mesh.face_count())
        .filter(|&g| g != face)
        .map(|g| {
            mesh.face_range(g)
                .map(|c| NewCorner {
                    vertex: new_of[mesh.corners()[c] as usize],
                    from: c,
                    flip: false,
                })
                .collect()
        })
        .collect();
    mesh.rebuilt(&kept, &faces)
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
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
}
