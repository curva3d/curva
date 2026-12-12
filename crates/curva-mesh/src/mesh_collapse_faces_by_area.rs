//! CollapseMeshFacesByArea: each face whose area lies in a band is collapsed, visiting the faces from
//! the last to the first, as Rhino 8 does.
//!
//! Measured in Rhino 8 on 12 December 2026, headless, through `Mesh.CollapseFacesByArea(lessThanArea,
//! greaterThanArea)`, which the command's two values feed. The prompt wording is **to confirm on
//! screen**.
//!
//! - **Upper bound, inclusive:** a face is collapsed when its area is at most `lessThanArea`. Faces of
//!   exactly 0.125, 0.5 and 1.0 went at those values.
//! - **Lower bound, strict:** with `greaterThanArea` 0.125 a face of exactly 0.125 stayed. Rhino is not
//!   consistent at that edge: with `greaterThanArea` 0.0625 a face of exactly 0.0625 was collapsed.
//!   Curva keeps the bound strict; that case differs from Rhino and is flagged for the owner.
//! - **No floor at 0:** `greaterThanArea` 0 leaves the lower side open. A band that is empty (a lower
//!   value above the upper one) collapses nothing, and so does a `lessThanArea` of zero or less.
//! - **Lone faces:** a face that shares no point with another face is removed with its points, as
//!   Rhino removes it (measured on lone triangles: 15 points down to 9 for two faces).
//! - **Connected faces:** a face in the band is merged into its last corner: its other corners join
//!   that point, and any face that then repeats a point goes too, counted with the merged face. On a
//!   strip of six triangles (areas 0.5, 0.5, 1, 1, 2, 2) with `lessThanArea` 0.6, Rhino collapsed both
//!   0.5 faces and left areas 1.0, 1.5, 2.0 and 2.0 on the points this rule leaves. The rule is not
//!   Rhino's in general: on a four-triangle fan (centre (0.2, 0.5), the unit square's corners) Rhino
//!   with `lessThanArea` 0.2 left two faces split on the diagonal from (0, 0) to (1, 1), and this rule
//!   leaves one face. Flagged for the owner.
//! - **Every face qualifying:** when the band takes the last face, Rhino leaves an empty mesh and prints
//!   "Output mesh is invalid.". On the six-triangle strip with `lessThanArea` 1e9 it returned 5 and left
//!   no faces. Curva returns no mesh (`None`); a lone last face is counted, a connected one is not.

use crate::mesh::NewCorner;
use crate::triangulate::newell_normal;
use crate::{Mesh, Point};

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

impl Mesh {
    /// The mesh with each face whose area is above `greater_than` and at most `less_than` collapsed,
    /// visiting the faces from the last to the first, and the number of faces that went. `None` when no
    /// mesh is left: the band takes the last face. See the module notes.
    #[must_use]
    // CUSTOM MESH OPERATION: collapse-mesh-faces-by-area
    pub fn with_faces_collapsed_by_area(
        &self,
        less_than: f64,
        greater_than: f64,
    ) -> (Option<Self>, usize) {
        // Rhino empties the mesh when the band takes its last face, whether or not the faces share points.
        let lone_only = shares_no_points(self);
        let mut mesh = self.clone();
        let mut collapsed = 0;
        for face in (0..self.face_count()).rev() {
            // Faces that went with an earlier merge leave their places empty: a place past the last face
            // has nothing to visit.
            if face >= mesh.face_count() {
                continue;
            }
            let area = mesh.face_area(face);
            if !(area > greater_than && area <= less_than) {
                continue;
            }
            if mesh.face_count() == 1 {
                // A lone face is counted with the others; a connected one is not.
                return (None, collapsed + usize::from(lone_only));
            }
            let (next, gone) = merged_into_last_corner(&mesh, face);
            if next.face_count() == 0 {
                // The merge took every face with it; the last one is not counted.
                return (None, collapsed + gone - 1);
            }
            mesh = next;
            collapsed += gone;
        }
        (Some(mesh), collapsed)
    }

    /// The area of face `face`, measured as [`Mesh::area`] measures each face.
    fn face_area(&self, face: usize) -> f64 {
        let points: Vec<Point> = self
            .face(face)
            .iter()
            .map(|&v| self.vertices()[v as usize])
            .collect();
        let n = newell_normal(&points);
        (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
    }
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

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    /// The mesh left, which these tests expect to be there.
    fn left((mesh, n): (Option<Mesh>, usize)) -> (Mesh, usize) {
        (mesh.expect("a mesh is left"), n)
    }

    /// Right triangles with the given legs, each 50 apart along x, so no two share a point.
    fn triangles(legs: &[(f64, f64)]) -> Mesh {
        let mut points: Vec<Point> = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for (i, &(a, b)) in legs.iter().enumerate() {
            let ox = i as f64 * 50.0;
            let k = points.len() as u32;
            points.extend([[ox, 0.0, 0.0], [ox + a, 0.0, 0.0], [ox, b, 0.0]]);
            faces.push(vec![k, k + 1, k + 2]);
        }
        Mesh::new(points, &faces[..]).unwrap()
    }

    /// Six triangles in a strip: areas 0.5, 0.5, 1, 1, 2 and 2.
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

    /// Areas 0.01, 0.1, 1, 10 and 100.
    const FIVE: [(f64, f64); 5] = [(0.2, 0.1), (0.4, 0.5), (2.0, 1.0), (4.0, 5.0), (20.0, 10.0)];

    /// Areas 0.0625, 0.125, 0.5, 1, 10 and 100, all exact in binary.
    const SIX: [(f64, f64); 6] = [
        (0.25, 0.5),
        (0.5, 0.5),
        (1.0, 1.0),
        (2.0, 1.0),
        (4.0, 5.0),
        (20.0, 10.0),
    ];

    /// The face areas of `mesh`, sorted, to nine decimals.
    fn areas(mesh: &Mesh) -> Vec<f64> {
        let mut out: Vec<f64> = (0..mesh.face_count())
            .map(|f| (mesh.face_area(f) * 1e9).round() / 1e9)
            .collect();
        out.sort_by(f64::total_cmp);
        out
    }

    #[test]
    fn faces_at_most_the_less_than_area_collapse_and_larger_ones_stay() {
        // Rhino 8, less 0.125 and greater 0: the faces of 0.0625 and 0.125 collapsed; 2 returned.
        let (mesh, n) = left(triangles(&SIX).with_faces_collapsed_by_area(0.125, 0.0));
        assert_eq!(n, 2);
        assert_eq!(areas(&mesh), vec![0.5, 1.0, 10.0, 100.0]);
    }

    #[test]
    fn lone_faces_go_with_their_points() {
        // Rhino 8, less 0.5 and greater 0 on the five triangles: 2 returned, 3 faces and 9 points left.
        let (mesh, n) = left(triangles(&FIVE).with_faces_collapsed_by_area(0.5, 0.0));
        assert_eq!(n, 2);
        assert_eq!(mesh.face_count(), 3);
        assert_eq!(mesh.vertex_count(), 9);
        assert_eq!(areas(&mesh), vec![1.0, 10.0, 100.0]);
    }

    #[test]
    fn a_face_exactly_at_the_less_than_value_collapses() {
        // Rhino 8, less 1.0 and greater 0 on the five triangles: 3 returned, 2 faces and 6 points left.
        let (mesh, n) = left(triangles(&FIVE).with_faces_collapsed_by_area(1.0, 0.0));
        assert_eq!(n, 3);
        assert_eq!(mesh.face_count(), 2);
        assert_eq!(mesh.vertex_count(), 6);
        assert_eq!(areas(&mesh), vec![10.0, 100.0]);
    }

    #[test]
    fn the_greater_than_value_is_a_strict_floor() {
        // Rhino 8, less 1.0 and greater 0.125: the faces of 0.5 and 1.0 collapsed; 2 returned. The
        // face of exactly 0.125 stayed.
        let (mesh, n) = left(triangles(&SIX).with_faces_collapsed_by_area(1.0, 0.125));
        assert_eq!(n, 2);
        assert_eq!(areas(&mesh), vec![0.0625, 0.125, 10.0, 100.0]);
    }

    #[test]
    fn an_empty_band_collapses_nothing() {
        // Rhino 8, less 0.125 and greater 0.125: nothing collapsed.
        let (mesh, n) = left(triangles(&SIX).with_faces_collapsed_by_area(0.125, 0.125));
        assert_eq!(n, 0);
        assert_eq!(mesh.face_count(), 6);
    }

    #[test]
    fn a_zero_or_negative_upper_bound_collapses_nothing() {
        // Rhino 8, on the five triangles: less 0 with greater 0, and less -1 with greater 0, both
        // collapsed nothing.
        for less in [0.0, -1.0] {
            let (mesh, n) = left(triangles(&FIVE).with_faces_collapsed_by_area(less, 0.0));
            assert_eq!(n, 0);
            assert_eq!(mesh.face_count(), 5);
        }
    }

    #[test]
    fn connected_faces_in_the_band_merge_into_their_last_corner() {
        // Rhino 8, less 0.6 on the strip: both 0.5 faces went; 4 faces and 6 points left, areas 1.0,
        // 1.5, 2.0 and 2.0.
        let (mesh, n) = left(strip().with_faces_collapsed_by_area(0.6, 0.0));
        assert_eq!(n, 2);
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (4, 6));
        assert_eq!(areas(&mesh), vec![1.0, 1.5, 2.0, 2.0]);
    }

    #[test]
    fn a_band_that_takes_every_connected_face_leaves_no_mesh() {
        // Rhino 8, less 1e9 on the strip: returned 5 and left an empty mesh ("Output mesh is invalid.").
        // Curva returns no mesh, with the last face not counted.
        let (mesh, n) = strip().with_faces_collapsed_by_area(1e9, 0.0);
        assert_eq!((mesh, n), (None, 5));
    }

    #[test]
    fn when_every_face_qualifies_no_mesh_is_left() {
        // Rhino 8 collapsed all five triangles (less 1e9) and left an empty mesh, printing "Output
        // mesh is invalid.": Curva returns no mesh, and all five are counted.
        let (mesh, n) = triangles(&FIVE).with_faces_collapsed_by_area(1e9, 0.0);
        assert_eq!((mesh, n), (None, 5));
    }
}
