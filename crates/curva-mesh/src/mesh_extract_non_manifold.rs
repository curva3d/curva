//! The lines ExtractNonManifoldMeshEdges takes out: one for each edge that three or more faces
//! share (the edges no real solid has). The edges themselves come from `Mesh::non_manifold_edges`;
//! this only turns them into the points of each line.
//!
//! Rhino 8's option names, defaults and prompt wording are not measured headlessly (**to confirm
//! on screen**). The command is not wired.

use crate::{Mesh, Point};

impl Mesh {
    /// The non-manifold edges as the pairs of points at their ends, in the order of
    /// `non_manifold_edges`.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-extract-non-manifold
    pub fn extract_non_manifold_edges(&self) -> Vec<(Point, Point)> {
        let points = self.vertices();
        self.non_manifold_edges()
            .into_iter()
            .map(|[a, b]| (points[a as usize], points[b as usize]))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Frame, Mesh};

    #[test]
    fn three_faces_on_one_edge_give_one_line() {
        // Three triangles all using the edge from (0,0,0) to (10,0,0).
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [5.0, 5.0, 0.0],
            [5.0, -5.0, 0.0],
            [5.0, 0.0, 5.0],
        ];
        let mesh = Mesh::new(points, &[vec![0, 1, 2], vec![1, 0, 3], vec![0, 1, 4]]).unwrap();
        let lines = mesh.extract_non_manifold_edges();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]));
    }

    #[test]
    fn a_closed_box_has_no_non_manifold_lines() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]);
        assert!(boxed.extract_non_manifold_edges().is_empty());
    }
}
