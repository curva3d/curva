//! The faces ExtractNonManifoldMeshEdges takes out: every face that uses an edge three or more
//! faces share (the edges no real solid has). Measured in Rhino 8 (12 Dec 2026): on a mesh with
//! three faces on one edge, a fourth face sharing only a welded edge with one of them, and two
//! unwelded quads, the command reported "Extracted 3 faces" and gave a new mesh of exactly the
//! three. The adjacent face and the unwelded quads stayed in the source. No lines were made.
//!
//! Option names and prompt wording are not measured headlessly (**to confirm on screen**). The
//! command is not wired.

use crate::Mesh;
use std::collections::BTreeSet;

impl Mesh {
    /// The indices of the faces that use a non-manifold edge, in order. An edge is non-manifold
    /// when three or more faces share it by the same point numbers (`non_manifold_edges`).
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-extract-non-manifold
    pub fn non_manifold_edge_faces(&self) -> Vec<usize> {
        let edges: BTreeSet<[u32; 2]> = self.non_manifold_edges().into_iter().collect();
        let mut out = Vec::new();
        for (k, face) in self.faces().enumerate() {
            let uses = (0..face.len()).any(|i| {
                let (a, b) = (face[i], face[(i + 1) % face.len()]);
                edges.contains(&[a.min(b), a.max(b)])
            });
            if uses {
                out.push(k);
            }
        }
        out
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
}
