//! The faces ExtractMeshFacesByEdgeLength picks: those with any edge whose length lies within a
//! range, inclusive. A face's edges are its consecutive corners, the last to the first.
//!
//! Rhino 8's option names, defaults, prompt wording and which edges count (any, all, longest or
//! shortest) are not measured yet (**to confirm on screen**). This is the test for "any edge"
//! only; the command is not wired.

use crate::Mesh;

impl Mesh {
    /// Each face's edge lengths, in the order of the faces; each face's edges in corner order.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-edge-length
    pub fn face_edge_lengths(&self) -> Vec<Vec<f64>> {
        let points = self.vertices();
        self.faces()
            .map(|face| {
                (0..face.len())
                    .map(|k| {
                        let a = points[face[k] as usize];
                        let b = points[face[(k + 1) % face.len()] as usize];
                        let d: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
                        d.iter().map(|x| x * x).sum::<f64>().sqrt()
                    })
                    .collect()
            })
            .collect()
    }

    /// The indices of the faces with at least one edge at least `min` and at most `max` long, in
    /// order.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-edge-length
    pub fn faces_with_any_edge_between(&self, min: f64, max: f64) -> Vec<usize> {
        self.face_edge_lengths()
            .into_iter()
            .enumerate()
            .filter(|(_, lengths)| lengths.iter().any(|&l| l >= min && l <= max))
            .map(|(k, _)| k)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::Mesh;

    /// A 10 × 1 rectangle (face 0) and a separate 1 × 1 square (face 1), both as one quad.
    fn rectangle_and_square() -> Mesh {
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [20.0, 0.0, 0.0],
            [21.0, 0.0, 0.0],
            [21.0, 1.0, 0.0],
            [20.0, 1.0, 0.0],
        ];
        Mesh::new(points, &[vec![0, 1, 2, 3], vec![4, 5, 6, 7]]).unwrap()
    }

    #[test]
    fn each_face_has_its_edge_lengths_in_corner_order() {
        let lengths = rectangle_and_square().face_edge_lengths();
        assert_eq!(lengths[0], vec![10.0, 1.0, 10.0, 1.0]);
        assert_eq!(lengths[1], vec![1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn a_long_edge_picks_only_the_face_that_has_it() {
        let mesh = rectangle_and_square();
        assert_eq!(mesh.faces_with_any_edge_between(5.0, 20.0), vec![0]);
    }

    #[test]
    fn a_range_that_takes_in_the_short_edges_picks_both_faces() {
        let mesh = rectangle_and_square();
        assert_eq!(mesh.faces_with_any_edge_between(0.5, 1.5), vec![0, 1]);
    }

    #[test]
    fn a_range_between_the_lengths_picks_nothing() {
        let mesh = rectangle_and_square();
        assert!(mesh.faces_with_any_edge_between(2.0, 9.0).is_empty());
    }
}
