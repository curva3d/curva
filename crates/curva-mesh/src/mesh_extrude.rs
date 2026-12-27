//! ExtrudeMesh, for a translation: the selected faces are copied and moved by an offset, and each boundary
//! edge of the selection becomes a wall quad that joins the edge to its moved copy.
//!
//! Measured in Rhino 8 on 12 December 2026, headless, through `MeshExtruder` (its `Transform` set to a
//! translation, `KeepOriginalFaces` on or off, then `ExtrudedMesh`). The command's direction modes,
//! EdgeLoop and SetBasePoint options and its prompts are **to confirm on screen**.
//!
//! - **Copies:** the selected faces, moved. Faces of the copy that share a corner still share it (a plate's
//!   top has four vertices).
//! - **Walls:** one quad per directed boundary edge of the selection, in the face's direction: the edge,
//!   then the same edge moved. Each wall has four vertices of its own, so walls are not welded to the copy
//!   or the originals. An edge that two selected faces share is not a boundary.
//! - **Originals:** kept whole with `keep`; otherwise only the unselected faces stay. Vertices that no kept
//!   face uses are dropped.
//! - **Closed selection:** no walls (a tetrahedron with every face selected).
//! - **Not implemented:** `OrientClosedFrontOut`, which Rhino measured once: it reversed a plate's
//!   bottom faces. Other transforms than a translation. Whether the command welds its output after
//!   `MeshExtruder` (not measured). Selections whose faces are oriented against each other.

use crate::{Mesh, MeshError, Point};
use std::collections::HashSet;

/// Why a mesh cannot be extruded from a selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtrudeError {
    /// A selected face number is not a face of the mesh.
    NotAFace(usize),
    /// The extruded faces do not make a valid mesh. Not expected for a valid input.
    Mesh(MeshError),
}

/// The points and faces of an extruded mesh, built up in order.
#[derive(Default)]
struct Parts {
    points: Vec<Point>,
    faces: Vec<Vec<u32>>,
}

impl Mesh {
    /// The selected faces moved by `offset`, joined to their boundary by walls. `keep` also keeps the
    /// original mesh; otherwise only the unselected faces stay. See the module notes.
    // CUSTOM MESH OPERATION: extrude-mesh-faces
    pub fn extruded_faces(
        &self,
        faces: &[usize],
        offset: Point,
        keep: bool,
    ) -> Result<Mesh, ExtrudeError> {
        let mut selected = vec![false; self.face_count()];
        for &f in faces {
            *selected.get_mut(f).ok_or(ExtrudeError::NotAFace(f))? = true;
        }
        let mut parts = Parts::default();
        let mut slots = vec![None; self.vertex_count()];
        for f in (0..self.face_count()).filter(|&f| selected[f]) {
            self.add_face(f, offset, &mut slots, &mut parts);
        }
        slots.fill(None);
        for f in (0..self.face_count()).filter(|&f| keep || !selected[f]) {
            self.add_face(f, [0.0; 3], &mut slots, &mut parts);
        }
        self.add_walls(&selected, offset, &mut parts);
        Mesh::new(parts.points, &parts.faces).map_err(ExtrudeError::Mesh)
    }

    /// Adds face `f` moved by `shift`. A corner that an earlier face already placed (in `slots`) is reused.
    fn add_face(&self, f: usize, shift: Point, slots: &mut [Option<u32>], parts: &mut Parts) {
        let mut corners = Vec::new();
        for &v in self.face(f) {
            let slot = &mut slots[v as usize];
            let index = match *slot {
                Some(index) => index,
                None => {
                    parts.points.push(add(self.vertices()[v as usize], shift));
                    let index = (parts.points.len() - 1) as u32;
                    *slot = Some(index);
                    index
                }
            };
            corners.push(index);
        }
        parts.faces.push(corners);
    }

    /// One wall quad per directed boundary edge of the selection: the edge, then the edge moved by `offset`.
    /// An edge is interior when a selected face runs the other way along it.
    fn add_walls(&self, selected: &[bool], offset: Point, parts: &mut Parts) {
        let picked: Vec<&[u32]> = (0..self.face_count())
            .filter(|&f| selected[f])
            .map(|f| self.face(f))
            .collect();
        let inside: HashSet<(u32, u32)> = picked
            .iter()
            .flat_map(|&corners| directed_edges(corners))
            .collect();
        for &corners in &picked {
            for (u, v) in directed_edges(corners) {
                if inside.contains(&(v, u)) {
                    continue;
                }
                let (a, b) = (self.vertices()[u as usize], self.vertices()[v as usize]);
                let first = parts.points.len() as u32;
                parts.points.extend([a, b, add(b, offset), add(a, offset)]);
                parts
                    .faces
                    .push(vec![first, first + 1, first + 2, first + 3]);
            }
        }
    }
}

/// The directed edges of a face's boundary, each from a corner to the next.
fn directed_edges(corners: &[u32]) -> impl Iterator<Item = (u32, u32)> + '_ {
    corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(&u, &v)| (u, v))
}

fn add(p: Point, d: Point) -> Point {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

#[cfg(test)]
mod tests {
    use super::ExtrudeError;
    use crate::{Mesh, Point};

    const UP: Point = [0.0, 0.0, 2.0];

    /// Two triangles making a 4 by 4 square in the XY plane.
    fn plate() -> Mesh {
        Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 4.0, 0.0],
                [0.0, 4.0, 0.0],
            ],
            &[vec![0, 1, 2], vec![0, 2, 3]],
        )
        .unwrap()
    }

    /// A tetrahedron with corner (0, 0, 0) and the three others on the axes.
    fn tetra() -> Mesh {
        Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [0.0, 4.0, 0.0],
                [0.0, 0.0, 4.0],
            ],
            &[vec![0, 2, 1], vec![0, 1, 3], vec![1, 2, 3], vec![2, 0, 3]],
        )
        .unwrap()
    }

    /// Each face as the points of its corners.
    fn faces_as_points(mesh: &Mesh) -> Vec<Vec<Point>> {
        mesh.faces()
            .map(|f| f.iter().map(|&v| mesh.vertices()[v as usize]).collect())
            .collect()
    }

    #[test]
    fn a_plate_with_its_faces_kept_gets_four_walls() {
        // Rhino 8: 8 faces and 24 vertices; the walls are the four quads of the square's edges.
        let mesh = plate().extruded_faces(&[0, 1], UP, true).unwrap();
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (8, 24));
        assert_eq!(mesh.faces().filter(|f| f.len() == 4).count(), 4);
    }

    #[test]
    fn a_plate_with_its_faces_dropped_keeps_the_top_and_walls() {
        // Rhino 8: 6 faces and 20 vertices.
        let mesh = plate().extruded_faces(&[0, 1], UP, false).unwrap();
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (6, 20));
    }

    #[test]
    fn one_face_walls_its_shared_diagonal_too() {
        // Rhino 8: 6 faces and 19 vertices with the originals kept. The wall on the diagonal runs along
        // the face's own direction, from (4, 4, 0) to (0, 0, 0), and rises to (4, 4, 2).
        let mesh = plate().extruded_faces(&[0], UP, true).unwrap();
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (6, 19));
        let wall = vec![
            [4.0, 4.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 2.0],
            [4.0, 4.0, 2.0],
        ];
        assert!(faces_as_points(&mesh).contains(&wall));
    }

    #[test]
    fn one_face_with_its_original_dropped_has_five_faces() {
        // Rhino 8: 5 faces and 18 vertices: the moved face, the other original face and three walls.
        let mesh = plate().extruded_faces(&[0], UP, false).unwrap();
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (5, 18));
    }

    #[test]
    fn a_closed_selection_has_no_walls() {
        // Rhino 8: every face of a tetrahedron selected gives 8 faces and 8 vertices with the originals kept,
        // and 4 and 4 without them.
        let kept = tetra().extruded_faces(&[0, 1, 2, 3], UP, true).unwrap();
        assert_eq!((kept.face_count(), kept.vertex_count()), (8, 8));
        let moved = tetra().extruded_faces(&[0, 1, 2, 3], UP, false).unwrap();
        assert_eq!((moved.face_count(), moved.vertex_count()), (4, 4));
    }

    #[test]
    fn a_face_that_is_not_in_the_mesh_is_refused() {
        assert!(matches!(
            plate().extruded_faces(&[2], UP, true),
            Err(ExtrudeError::NotAFace(2))
        ));
    }
}
