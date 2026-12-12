//! CollapseMeshFacesByEdgeLength: each face with a short enough edge, or a long enough one, is
//! collapsed, visiting the faces from the last to the first, as CollapseMeshFacesByArea does (see
//! mesh_collapse_faces_by_area.rs in the same stream).
//!
//! Measured in Rhino 8 on 12 December 2026, headless, through the RhinoCommon method
//! `Mesh.CollapseFacesByEdgeLength(bGreaterThan, edgeLength)`. The command's own prompt and defaults are
//! **to confirm on screen**.
//!
//! - **Less than:** a face collapses when its shortest edge is at most `edgeLength`. A triangle with
//!   sides 1, 1 and 1.5 collapsed at 1.0 and at 1.2; one with sides 3, 4 and 5 collapsed at 3.0.
//! - **Greater than:** a face collapses when its longest edge is at least `edgeLength`. A 3-4-5 triangle
//!   collapsed at 5.0 (equal) and a 1-1-1.5 triangle at 1.2.
//! - **Zero or negative:** in less mode nothing collapses. In greater mode 0 collapses every face.
//! - **Lone faces:** a face that shares no point with another is removed with its points, as in
//!   CollapseMeshFacesByArea: a 1-1-1.5 triangle at 1.2 beside a 3-4-5 triangle leaves the 3-4-5 with 3
//!   points.
//! - **Every face qualifying:** when the faces share no points (lone triangles), Rhino leaves an empty
//!   mesh and returns -2 with "Output mesh is invalid." (measured on one and on two 1-1-1.5 triangles at
//!   1.2). Curva returns no mesh (`None`). A connected mesh keeps a face: on the strip at less 1.2, where
//!   every face qualifies, Rhino returned 4 and left one face and 3 points, as Curva does. The remaining
//!   triangle differs: Rhino leaves (0,0), (3,0), (1,1); Curva leaves (0,0), (1,1), (0,1).
//! - **The count:** Rhino's return is not the number of faces removed, and the two do not always agree.
//!   Strip at greater 2.5: Rhino 3, Curva 3. Strip at less 1.2: Rhino 4, Curva 5. For an emptied mesh
//!   Rhino returns -2, which is not a count. Curva returns the faces that went.
//! - **Connected faces:** a face is merged into its last corner, from the last face to the first, as in
//!   the area command. On the strip at greater 2.5 this matches Rhino: the two 4.12-long faces go, and
//!   the face that then repeats a point goes too, leaving 3 faces and 5 points on the same points as
//!   Rhino. The merge rule is not Rhino's in general: the area module records a four-triangle fan that
//!   it does not match.
//! - **Not measured:** quads (Rhino's edge test on them is unknown here).

use crate::mesh::NewCorner;
use crate::{Mesh, Point};

impl Mesh {
    /// The mesh with each face collapsed whose shortest edge is at most `edge_length` (or, when
    /// `greater_than`, whose longest edge is at least it), visiting the faces from the last to the first,
    /// and the number of faces that went. `None` when no mesh is left: every face qualified and no two
    /// faces share a point. See the module notes.
    #[must_use]
    // CUSTOM MESH OPERATION: collapse-mesh-faces-by-edge-length
    pub fn with_faces_collapsed_by_edge_length(
        &self,
        greater_than: bool,
        edge_length: f64,
    ) -> (Option<Self>, usize) {
        // Rhino empties a mesh whose faces share no points when they all qualify. A connected mesh
        // keeps a face, as Rhino leaves one on the strip.
        let lone_only = shares_no_points(self);
        let mut mesh = self.clone();
        let mut collapsed = 0;
        for face in (0..self.face_count()).rev() {
            // Faces that went with an earlier merge leave their places empty: a place past the last face
            // has nothing to visit.
            if face >= mesh.face_count() || !qualifies(&mesh, face, greater_than, edge_length) {
                continue;
            }
            if mesh.face_count() == 1 {
                if lone_only {
                    // The last face goes with the others, and no mesh is left.
                    return (None, collapsed + 1);
                }
                continue;
            }
            let (next, gone) = merged_into_last_corner(&mesh, face);
            // A merge that would take every face is not made: the connected mesh keeps one.
            if next.face_count() == 0 {
                continue;
            }
            mesh = next;
            collapsed += gone;
        }
        (Some(mesh), collapsed)
    }
}

// The helpers below are free functions, not methods, so this module's names cannot clash with the
// methods of other collapse modules on `Mesh`. `shares_no_points` and `merged_into_last_corner` repeat
// those in mesh_collapse_faces_by_area.rs; one copy should move to a shared place once both have landed.

/// Whether no vertex is used by more than one face, so every face is lone.
fn shares_no_points(mesh: &Mesh) -> bool {
    let mut owner = vec![usize::MAX; mesh.vertex_count()];
    for (face, corners) in mesh.faces().enumerate() {
        for &v in corners {
            let seen = &mut owner[v as usize];
            if *seen != usize::MAX && *seen != face {
                return false;
            }
            *seen = face;
        }
    }
    true
}

/// Whether face `face` passes the edge test: its shortest edge is at most `edge_length`, or, when
/// `greater_than`, its longest edge is at least it.
fn qualifies(mesh: &Mesh, face: usize, greater_than: bool, edge_length: f64) -> bool {
    let (shortest, longest) = edge_lengths(mesh, face);
    if greater_than {
        longest >= edge_length
    } else {
        shortest <= edge_length
    }
}

/// The shortest and longest edge of face `face`.
fn edge_lengths(mesh: &Mesh, face: usize) -> (f64, f64) {
    let corners = mesh.face(face);
    let at = |k: usize| mesh.vertices()[corners[k % corners.len()] as usize];
    (0..corners.len())
        .map(|k| distance(at(k), at(k + 1)))
        .fold((f64::INFINITY, 0.0), |(lo, hi), d| (lo.min(d), hi.max(d)))
}

/// The mesh with face `face` merged into its last corner: each other corner joins that point, and every
/// face that then repeats a point goes too. Returns the mesh and the number of faces that went, the
/// merged face among them. Points that no face uses any more go with them.
fn merged_into_last_corner(mesh: &Mesh, face: usize) -> (Mesh, usize) {
    let corners = mesh.face(face);
    let target = corners[corners.len() - 1];
    let place: Vec<u32> = (0..mesh.vertex_count() as u32)
        .map(|v| if corners.contains(&v) { target } else { v })
        .collect();
    let mut gone = 0;
    let mut kept_faces: Vec<usize> = Vec::new();
    let mut used = vec![false; mesh.vertex_count()];
    for g in 0..mesh.face_count() {
        let mapped: Vec<u32> = mesh.face(g).iter().map(|&v| place[v as usize]).collect();
        if (1..mapped.len()).any(|i| mapped[..i].contains(&mapped[i])) {
            gone += 1;
        } else {
            for &v in &mapped {
                used[v as usize] = true;
            }
            kept_faces.push(g);
        }
    }
    let kept: Vec<u32> = (0..mesh.vertex_count() as u32)
        .filter(|&v| used[v as usize])
        .collect();
    // `rebuilt` takes each corner's vertex as its number in the new mesh, so map old to new.
    let mut new_of = vec![0u32; mesh.vertex_count()];
    for (new, &old) in kept.iter().enumerate() {
        new_of[old as usize] = new as u32;
    }
    let faces: Vec<Vec<NewCorner>> = kept_faces
        .iter()
        .map(|&g| {
            mesh.face_range(g)
                .map(|c| NewCorner {
                    vertex: new_of[place[mesh.corners()[c] as usize] as usize],
                    from: c,
                    flip: false,
                })
                .collect()
        })
        .collect();
    (mesh.rebuilt(&kept, &faces), gone)
}

/// The distance between two points.
fn distance(a: Point, b: Point) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    /// The mesh left, which these tests expect to be there.
    fn left((mesh, n): (Option<Mesh>, usize)) -> (Mesh, usize) {
        (mesh.expect("a mesh is left"), n)
    }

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

    /// Sides 1, 1 and 1.5: shortest 1.0, longest 1.5.
    const A: (f64, f64, f64) = (1.0, 1.0, 1.5);
    /// Sides 3, 4 and 5: shortest 3.0, longest 5.0.
    const C: (f64, f64, f64) = (3.0, 4.0, 5.0);

    #[test]
    fn a_lone_face_with_a_short_enough_edge_goes_with_its_points() {
        // Rhino 8, less 1.2 on [A, C]: A collapsed; 1 face and 3 points left.
        let (mesh, n) = left(triangles(&[A, C]).with_faces_collapsed_by_edge_length(false, 1.2));
        assert_eq!(n, 1);
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.vertex_count(), 3);
    }

    #[test]
    fn the_less_than_bound_includes_equal_lengths() {
        // Rhino 8, less 1.0 on [A, A, C]: both A (shortest edge exactly 1.0) went; C stayed; 3 points left.
        let (mesh, _) = left(triangles(&[A, A, C]).with_faces_collapsed_by_edge_length(false, 1.0));
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.vertex_count(), 3);
    }

    #[test]
    fn the_greater_than_bound_includes_equal_lengths() {
        // Rhino 8, greater 5.0 on [C, A]: C (longest edge exactly 5.0) went; A stayed; 3 points left.
        let (mesh, _) = left(triangles(&[C, A]).with_faces_collapsed_by_edge_length(true, 5.0));
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.vertex_count(), 3);
    }

    /// Six triangles in a strip: 1 x 1, 2 x 1 and 4 x 1 squares, each split along a diagonal.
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
    fn connected_faces_on_the_strip_at_the_less_than_length() {
        // Rhino 8, less 1.2 on the strip: 1 face and 3 points left. Rhino's triangle is (0,0), (3,0),
        // (1,1); Curva's is (0,0), (1,1), (0,1), with the same count of faces and points.
        let (mesh, _) = left(strip().with_faces_collapsed_by_edge_length(false, 1.2));
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (1, 3));
        let corners: Vec<Point> = mesh
            .face(0)
            .iter()
            .map(|&v| mesh.vertices()[v as usize])
            .collect();
        assert_eq!(
            corners,
            vec![[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]
        );
    }

    #[test]
    fn connected_faces_on_the_strip_at_the_greater_than_length() {
        // Rhino 8, greater 2.5 on the strip: returned 3, with 3 faces and 5 points left, on the same
        // points as Rhino's. The two 4.12-long faces went, and the face that then repeated a point too.
        let (mesh, n) = left(strip().with_faces_collapsed_by_edge_length(true, 2.5));
        assert_eq!(n, 3);
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (3, 5));
    }

    #[test]
    fn a_mesh_that_would_be_empty_is_no_mesh() {
        // Rhino 8, less 1.2 on [A, A]: both went, leaving an empty mesh ("Output mesh is invalid.").
        // Curva returns no mesh; both faces are counted.
        let (mesh, n) = triangles(&[A, A]).with_faces_collapsed_by_edge_length(false, 1.2);
        assert_eq!((mesh, n), (None, 2));
    }

    #[test]
    fn zero_or_negative_less_than_collapses_nothing() {
        // Rhino 8, on two 3-4-5 triangles: less 0 and less -1 collapsed nothing.
        for less in [0.0, -1.0] {
            let (mesh, n) =
                left(triangles(&[C, C]).with_faces_collapsed_by_edge_length(false, less));
            assert_eq!(n, 0);
            assert_eq!(mesh.face_count(), 2);
        }
    }
}
