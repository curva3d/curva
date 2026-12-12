//! CollapseMeshFacesByEdgeLength: each face with a short enough edge, or a long enough one, is
//! collapsed, one after another, as CollapseMeshFacesByArea collapses faces by area (see
//! mesh_collapse_faces_by_area.rs in the same stream).
//!
//! Measured in Rhino 8 on 12 December 2026, headless, through `Mesh.CollapseFacesByEdgeLength(bGreaterThan,
//! edgeLength)`, which the command's values feed. The prompt wording is **to confirm on screen**.
//!
//! - **Less than:** a face collapses when its shortest edge is at most `edgeLength`. A triangle with
//!   sides 1, 1 and 1.5 collapsed at 1.0 and at 1.2; one with sides 3, 4 and 5 collapsed at 3.0.
//! - **Greater than:** a face collapses when its longest edge is at least `edgeLength`. A 3-4-5 triangle
//!   collapsed at 5.0 (equal) and a 1-1-1.5 triangle at 1.2.
//! - **Zero or negative:** in less mode nothing collapses. In greater mode 0 collapses every face.
//! - **Lone faces:** a face that shares no point with another is removed with its points, as in
//!   CollapseMeshFacesByArea: a 1-1-1.5 triangle at 1.2 beside a 3-4-5 triangle leaves the 3-4-5 with 3
//!   points.
//! - **Every face qualifying:** Rhino leaves an empty mesh, prints "Output mesh is invalid." and returns
//!   -2. Curva keeps the last face, as CollapseMeshFace does.
//! - **The count:** Rhino's returned number counts edge joins (2 for some lone triangles, 1 for others,
//!   at the same length), not faces. Curva returns the faces collapsed directly.
//! - **Connected faces (not Rhino's result yet):** on a strip of six triangles, `greater than` 2.5 collapses
//!   the two 4.12-long faces. Rhino leaves 3 faces and 5 points; with CollapseMeshFace on the connected pair
//!   Curva leaves 4 faces and 6 points. `less than` 1.2 on the same strip matches Rhino (1 face, 3 points).
//!   Flagged for the owner: it is CollapseMeshFace's connected behaviour, the same path as the area command.
//! - **Not measured:** quads (Rhino's edge test on them is unknown here).

use crate::mesh::NewCorner;
use crate::{Mesh, Point};

impl Mesh {
    /// The mesh with each face collapsed whose shortest edge is at most `edge_length` (or, when
    /// `greater_than`, whose longest edge is at least it), tried from the first face, and the number of
    /// faces collapsed directly. See the module notes.
    #[must_use]
    // CUSTOM MESH OPERATION: collapse-mesh-faces-by-edge-length
    pub fn with_faces_collapsed_by_edge_length(
        &self,
        greater_than: bool,
        edge_length: f64,
    ) -> (Self, usize) {
        let mut mesh = self.clone();
        let mut collapsed = 0;
        let mut face = 0;
        while face < mesh.face_count() {
            let next = if !mesh.qualifies(face, greater_than, edge_length) {
                None
            } else if mesh.is_lone(face) {
                (mesh.face_count() > 1).then(|| mesh.without_face_and_points(face))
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
        (mesh, collapsed)
    }

    /// The shortest and longest edge of face `face`.
    fn face_edge_lengths(&self, face: usize) -> (f64, f64) {
        let corners = self.face(face);
        let at = |k: usize| self.vertices()[corners[k % corners.len()] as usize];
        (0..corners.len())
            .map(|k| distance(at(k), at(k + 1)))
            .fold((f64::INFINITY, 0.0), |(lo, hi), d| (lo.min(d), hi.max(d)))
    }

    /// Whether face `face` passes the edge test.
    fn qualifies(&self, face: usize, greater_than: bool, edge_length: f64) -> bool {
        let (shortest, longest) = self.face_edge_lengths(face);
        if greater_than {
            longest >= edge_length
        } else {
            shortest <= edge_length
        }
    }

    /// Whether no other face uses a point of face `face`.
    fn is_lone(&self, face: usize) -> bool {
        let corners = self.face(face);
        self.faces()
            .enumerate()
            .all(|(g, other)| g == face || other.iter().all(|v| !corners.contains(v)))
    }

    /// The mesh without face `face`, and without the points only it used.
    fn without_face_and_points(&self, face: usize) -> Self {
        let gone = self.face(face).to_vec();
        let kept: Vec<u32> = (0..self.vertex_count() as u32)
            .filter(|v| !gone.contains(v))
            .collect();
        // `rebuilt` takes each corner's vertex as its number in the new mesh, so map old to new.
        let mut new_of = vec![0u32; self.vertex_count()];
        for (new, &old) in kept.iter().enumerate() {
            new_of[old as usize] = new as u32;
        }
        let faces: Vec<Vec<NewCorner>> = (0..self.face_count())
            .filter(|&g| g != face)
            .map(|g| {
                self.face_range(g)
                    .map(|c| NewCorner {
                        vertex: new_of[self.corners()[c] as usize],
                        from: c,
                        flip: false,
                    })
                    .collect()
            })
            .collect();
        self.rebuilt(&kept, &faces)
    }
}

/// The distance between two points.
fn distance(a: Point, b: Point) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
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

    /// Sides 1, 1 and 1.5: shortest 1.0, longest 1.5.
    const A: (f64, f64, f64) = (1.0, 1.0, 1.5);
    /// Sides 3, 4 and 5: shortest 3.0, longest 5.0.
    const C: (f64, f64, f64) = (3.0, 4.0, 5.0);

    #[test]
    fn a_lone_face_with_a_short_enough_edge_goes_with_its_points() {
        // Rhino 8, less 1.2 on [A, C]: A collapsed; 1 face and 3 points left.
        let (mesh, n) = triangles(&[A, C]).with_faces_collapsed_by_edge_length(false, 1.2);
        assert_eq!(n, 1);
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.vertex_count(), 3);
    }

    #[test]
    fn the_less_than_bound_includes_equal_lengths() {
        // Rhino 8, less 1.0 on [A, A, C]: both A (shortest edge exactly 1.0) went; C stayed; 3 points left.
        let (mesh, _) = triangles(&[A, A, C]).with_faces_collapsed_by_edge_length(false, 1.0);
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.vertex_count(), 3);
    }

    #[test]
    fn the_greater_than_bound_includes_equal_lengths() {
        // Rhino 8, greater 5.0 on [C, A]: C (longest edge exactly 5.0) went; A stayed; 3 points left.
        let (mesh, _) = triangles(&[C, A]).with_faces_collapsed_by_edge_length(true, 5.0);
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
        // Rhino 8, less 1.2 on the strip: 1 face and 3 points left. (Greater 2.5 is not matched: Rhino
        // leaves 3 faces and 5 points, Curva 4 and 6; see the module notes.)
        let (mesh, _) = strip().with_faces_collapsed_by_edge_length(false, 1.2);
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (1, 3));
    }

    #[test]
    fn a_mesh_that_would_be_empty_keeps_its_last_face() {
        // Rhino 8, less 1.2 on [A, A]: both went, leaving an empty mesh ("Output mesh is invalid.",
        // returned -2). Curva keeps the last face, as CollapseMeshFace does.
        let (mesh, n) = triangles(&[A, A]).with_faces_collapsed_by_edge_length(false, 1.2);
        assert_eq!(n, 1);
        assert_eq!(mesh.face_count(), 1);
    }

    #[test]
    fn zero_or_negative_less_than_collapses_nothing() {
        // Rhino 8, on two 3-4-5 triangles: less 0 and less -1 collapsed nothing.
        for less in [0.0, -1.0] {
            let (mesh, n) = triangles(&[C, C]).with_faces_collapsed_by_edge_length(false, less);
            assert_eq!(n, 0);
            assert_eq!(mesh.face_count(), 2);
        }
    }
}
