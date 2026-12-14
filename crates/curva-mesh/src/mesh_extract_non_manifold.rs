//! The faces ExtractNonManifoldMeshEdges takes out: the faces that use an edge many faces share
//! (the edges no real solid has). Measured in Rhino 8 (12 and 14 December 2026):
//!
//! - On a mesh with three faces on one edge, a fourth face sharing only a welded edge with one of
//!   them, and two unwelded quads, it took exactly the three.
//! - `MinimumFaceCount` (3 as it starts) is the number of faces an edge needs before its faces are
//!   taken: with 4, an edge of three faces gives nothing and an edge of four gives four.
//! - `ExtractHangingFacesOnly` takes only those with a naked edge: of a box with a fin on one edge,
//!   the fin alone.
//!
//! The command leaves a mesh as it is when every one of its faces would be taken.

use crate::Mesh;
use std::collections::BTreeMap;

impl Mesh {
    /// The indices of the faces that use a non-manifold edge, in order. An edge is non-manifold
    /// when three or more faces share it by the same point numbers (`non_manifold_edges`).
    #[must_use]
    pub fn non_manifold_edge_faces(&self) -> Vec<usize> {
        self.crowded_edge_faces(3, false)
    }

    /// The indices, in order, of the faces that use an edge `least` or more faces share by the same
    /// point numbers. With `hanging_only`, only those that also have an edge no other face uses.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-extract-non-manifold
    pub fn crowded_edge_faces(&self, least: usize, hanging_only: bool) -> Vec<usize> {
        let edges_of = |face: &[u32]| -> Vec<[u32; 2]> {
            (0..face.len())
                .map(|i| {
                    let (a, b) = (face[i], face[(i + 1) % face.len()]);
                    [a.min(b), a.max(b)]
                })
                .collect()
        };
        let mut uses: BTreeMap<[u32; 2], usize> = BTreeMap::new();
        for face in self.faces() {
            for edge in edges_of(face) {
                *uses.entry(edge).or_default() += 1;
            }
        }
        let count = |edge: &[u32; 2]| uses.get(edge).copied().unwrap_or(0);
        self.faces()
            .enumerate()
            .filter(|(_, face)| {
                let edges = edges_of(face);
                edges.iter().any(|e| count(e) >= least)
                    && (!hanging_only || edges.iter().any(|e| count(e) == 1))
            })
            .map(|(k, _)| k)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Frame, Mesh};

    #[test]
    fn the_three_faces_on_a_non_manifold_edge_are_the_ones_taken() {
        // The mesh measured in Rhino 8: three triangles on the edge from (0,0,0) to (10,0,0),
        // a fourth sharing only the welded edge (10,0,0)-(5,5,0) with the first, and two
        // unwelded quads (the second quad's copy of the first's edge has other point numbers).
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [5.0, 5.0, 0.0],
            [5.0, -5.0, 0.0],
            [5.0, 0.0, 5.0],
            [15.0, 5.0, 0.0],
            [30.0, 0.0, 0.0],
            [40.0, 0.0, 0.0],
            [40.0, 10.0, 0.0],
            [30.0, 10.0, 0.0],
            [40.0, 10.0, 0.0],
            [30.0, 10.0, 0.0],
            [30.0, 20.0, 0.0],
            [40.0, 20.0, 0.0],
        ];
        let mesh = Mesh::new(
            points,
            &[
                vec![0, 1, 2],
                vec![1, 0, 3],
                vec![0, 1, 4],
                vec![1, 2, 5],
                vec![6, 7, 8, 9],
                vec![10, 11, 12, 13],
            ],
        )
        .unwrap();
        assert_eq!(mesh.non_manifold_edge_faces(), vec![0, 1, 2]);
    }

    #[test]
    fn a_closed_box_has_no_non_manifold_faces() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]);
        assert!(boxed.non_manifold_edge_faces().is_empty());
    }

    #[test]
    fn hanging_faces_are_those_with_a_naked_edge() {
        // A closed box of shared corners with a fin on its top front edge.
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
            [10.0, 0.0, 10.0],
            [10.0, 10.0, 10.0],
            [0.0, 10.0, 10.0],
            [10.0, -8.0, 14.0],
            [0.0, -8.0, 14.0],
        ];
        let faces = [
            vec![0, 3, 2, 1],
            vec![4, 5, 6, 7],
            vec![0, 1, 5, 4],
            vec![1, 2, 6, 5],
            vec![2, 3, 7, 6],
            vec![3, 0, 4, 7],
            vec![4, 5, 8, 9],
        ];
        let mesh = Mesh::new(points, &faces).unwrap();
        assert_eq!(mesh.crowded_edge_faces(3, false), vec![1, 2, 6]);
        assert_eq!(mesh.crowded_edge_faces(3, true), vec![6]);
    }

    #[test]
    fn an_edge_needs_the_least_number_of_faces() {
        // Three triangles on one edge: enough for three, not for four.
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [5.0, 5.0, 0.0],
            [5.0, -5.0, 0.0],
            [5.0, 0.0, 5.0],
        ];
        let mesh = Mesh::new(points, &[vec![0, 1, 2], vec![1, 0, 3], vec![0, 1, 4]]).unwrap();
        assert_eq!(mesh.crowded_edge_faces(3, false), vec![0, 1, 2]);
        assert!(mesh.crowded_edge_faces(4, false).is_empty());
    }
}
