//! CollapseMeshFacesByArea: each face whose area lies in a band is collapsed, one after another.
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
//!   Rhino removes it (measured on lone triangles: 15 points down to 9 for two faces). CollapseMeshFace
//!   refuses such a face, so this module removes it itself.
//! - **Connected faces (not Rhino's result yet):** a face that shares a point with another goes through
//!   CollapseMeshFace. On a strip of six triangles (areas 0.5, 0.5, 1, 1, 2, 2) with `lessThanArea` 0.6,
//!   Rhino collapsed both 0.5 faces and left four faces (areas 1.0, 1.5, 2.0, 2.0). With CollapseMeshFace
//!   the first 0.5 face's collapse leaves three faces, so the band stops after one collapse. Flagged for
//!   the owner; no test pins this case.
//! - **Every face qualifying:** when the faces share no points, Rhino collapses all of them, leaves an
//!   empty mesh and prints "Output mesh is invalid.". Curva returns no mesh (`None`). A connected mesh
//!   keeps its last face, as CollapseMeshFace does. Rhino's result for that case is not measured for
//!   this command: on the edge-length strip Rhino keeps one face, on the aspect-ratio strip it empties.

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
    /// tried from the first face, and the number collapsed. `None` when no mesh is left: every face
    /// qualified and no two faces share a point. See the module notes.
    #[must_use]
    // CUSTOM MESH OPERATION: collapse-mesh-faces-by-area
    pub fn with_faces_collapsed_by_area(
        &self,
        less_than: f64,
        greater_than: f64,
    ) -> (Option<Self>, usize) {
        // Rhino empties a mesh whose faces share no points when they all qualify. A connected mesh
        // keeps its last face, as CollapseMeshFace refuses to collapse it.
        let lone_only = shares_no_points(self);
        let mut mesh = self.clone();
        let mut collapsed = 0;
        let mut face = 0;
        while face < mesh.face_count() {
            let area = mesh.face_area(face);
            let in_band = area > greater_than && area <= less_than;
            let next = if !in_band {
                None
            } else if mesh.face_count() == 1 {
                if lone_only {
                    // The last face goes with the others, and no mesh is left.
                    return (None, collapsed + 1);
                }
                None
            } else if mesh.is_lone(face) {
                Some(mesh.without_face_and_points(face))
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
    fn when_every_face_qualifies_no_mesh_is_left() {
        // Rhino 8 collapsed all five triangles (less 1e9) and left an empty mesh, printing "Output
        // mesh is invalid.": Curva returns no mesh, and all five are counted.
        let (mesh, n) = triangles(&FIVE).with_faces_collapsed_by_area(1e9, 0.0);
        assert_eq!((mesh, n), (None, 5));
    }
}
