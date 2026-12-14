//! The faces ExtractMeshFacesByEdgeLength picks, as Rhino 8 takes them: those with an edge at
//! most a limit (SelectFaces Shorter) or at least a limit (SelectFaces Longer), both ends
//! included. A face's edges are its consecutive corners, the last to the first.
//!
//! Measured in Rhino 8 with the edge length 5 and SelectFaces set to Shorter or Longer (both
//! accepted as typed): a face with a 2 edge and a 10 edge was taken as Shorter, so not all of its
//! edges need to pass; a 6 × 6 square was not taken as Shorter; a 1 × 3 rectangle was not taken as
//! Longer; a 5 × 5 square, every edge exactly 5, was taken as both. A two-sided range was not
//! measured.
//!
//! The prompt wording and the option defaults are not measured yet (**to confirm on screen**).
//! These are the tests only; the command is not wired.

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

    /// The indices of the faces with at least one edge at most `max` long, in order (Shorter).
    /// The limit itself is included.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-edge-length
    pub fn faces_with_an_edge_at_most(&self, max: f64) -> Vec<usize> {
        self.face_edge_lengths()
            .into_iter()
            .enumerate()
            .filter(|(_, lengths)| lengths.iter().any(|&l| l <= max))
            .map(|(k, _)| k)
            .collect()
    }

    /// The indices of the faces with at least one edge at least `min` long, in order (Longer).
    /// The limit itself is included.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-edge-length
    pub fn faces_with_an_edge_at_least(&self, min: f64) -> Vec<usize> {
        self.face_edge_lengths()
            .into_iter()
            .enumerate()
            .filter(|(_, lengths)| lengths.iter().any(|&l| l >= min))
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
    fn shorter_takes_a_face_with_any_edge_at_most_the_limit() {
        // Face 0 has edges of 10 and 1; face 1 has four edges of 1. Both have an edge of 1.
        let mesh = rectangle_and_square();
        assert_eq!(mesh.faces_with_an_edge_at_most(1.0), vec![0, 1]);
        assert!(mesh.faces_with_an_edge_at_most(0.5).is_empty());
    }

    #[test]
    fn longer_takes_a_face_with_any_edge_at_least_the_limit() {
        let mesh = rectangle_and_square();
        assert_eq!(mesh.faces_with_an_edge_at_least(10.0), vec![0]);
        assert!(mesh.faces_with_an_edge_at_least(10.5).is_empty());
    }

    #[test]
    fn a_face_whose_edges_all_equal_the_limit_is_taken_both_ways() {
        // A 5 × 5 square: every edge is exactly 5.
        let points = vec![
            [0.0, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            [5.0, 5.0, 0.0],
            [0.0, 5.0, 0.0],
        ];
        let square = Mesh::new(points, &[vec![0, 1, 2, 3]]).unwrap();
        assert_eq!(square.faces_with_an_edge_at_most(5.0), vec![0]);
        assert_eq!(square.faces_with_an_edge_at_least(5.0), vec![0]);
    }
}
