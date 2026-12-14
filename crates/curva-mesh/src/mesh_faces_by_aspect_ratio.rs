//! The faces ExtractMeshFacesByAspectRatio picks, as Rhino 8 takes them: those whose aspect ratio
//! is at least a threshold, the threshold included. A face's aspect ratio is its longest edge over
//! its shortest, measured along its corners, the last to the first. A face with a zero-length
//! edge has no finite ratio and is never taken.
//!
//! Measured in Rhino 8 with AspectRatio 4 on rectangles of aspect 1, 3, 4, 5 and 10: the aspect 4,
//! 5 and 10 rectangles were taken, and the aspect 1 and 3 ones were left. A 1 × 4 rectangle with
//! every face in range was left unchanged. The aspect ratio of faces that are not rectangles, and
//! the prompt wording and option defaults, are not measured yet (**to confirm on screen**). These
//! are the tests only; the command is not wired.

use crate::Mesh;

impl Mesh {
    /// Each face's aspect ratio, in the order of the faces: longest edge over shortest, or
    /// infinity when a face has a zero-length edge.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-aspect-ratio
    pub fn face_aspect_ratios(&self) -> Vec<f64> {
        let points = self.vertices();
        self.faces()
            .map(|face| {
                let lengths: Vec<f64> = (0..face.len())
                    .map(|k| {
                        let a = points[face[k] as usize];
                        let b = points[face[(k + 1) % face.len()] as usize];
                        let d: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
                        d.iter().map(|x| x * x).sum::<f64>().sqrt()
                    })
                    .collect();
                let longest = lengths.iter().copied().fold(0.0, f64::max);
                let shortest = lengths.iter().copied().fold(f64::INFINITY, f64::min);
                if shortest > 0.0 {
                    longest / shortest
                } else {
                    f64::INFINITY
                }
            })
            .collect()
    }

    /// The indices of the faces whose aspect ratio is at least `min`, in order. The threshold
    /// itself is included. A face with no finite ratio is never taken.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-aspect-ratio
    pub fn faces_with_aspect_ratio_at_least(&self, min: f64) -> Vec<usize> {
        self.face_aspect_ratios()
            .into_iter()
            .enumerate()
            .filter(|&(_, ratio)| ratio.is_finite() && ratio >= min)
            .map(|(k, _)| k)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::Mesh;

    /// Face 0: an equilateral triangle of side 1. Face 1: a sliver, 10 long and about 0.5 high at
    /// its narrow end.
    fn triangle_and_sliver() -> Mesh {
        let h = 3f64.sqrt() / 2.0;
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.5, h, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0, 0.0],
            [9.5, 10.1, 0.0],
        ];
        Mesh::new(points, &[vec![0, 1, 2], vec![3, 4, 5]]).unwrap()
    }

    #[test]
    fn an_equilateral_triangle_has_ratio_one() {
        let ratios = triangle_and_sliver().face_aspect_ratios();
        assert!((ratios[0] - 1.0).abs() < 1e-9, "{}", ratios[0]);
        assert!(ratios[1] > 10.0, "{}", ratios[1]);
    }

    #[test]
    fn a_threshold_of_ten_takes_the_sliver_and_leaves_the_triangle() {
        let mesh = triangle_and_sliver();
        assert_eq!(mesh.faces_with_aspect_ratio_at_least(10.0), vec![1]);
    }

    #[test]
    fn a_face_exactly_at_the_threshold_is_taken() {
        // A 4 × 1 rectangle: its longest edge is 4 and its shortest 1, so the ratio is 4.
        let points = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let rectangle = Mesh::new(points, &[vec![0, 1, 2, 3]]).unwrap();
        assert_eq!(rectangle.faces_with_aspect_ratio_at_least(4.0), vec![0]);
        assert!(rectangle.faces_with_aspect_ratio_at_least(4.5).is_empty());
    }

    #[test]
    fn a_zero_length_edge_has_no_finite_ratio_and_is_never_taken() {
        let points = vec![[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let degenerate = Mesh::new(points, &[vec![0, 1, 2]]).unwrap();
        assert!(degenerate.face_aspect_ratios()[0].is_infinite());
        assert!(degenerate.faces_with_aspect_ratio_at_least(0.0).is_empty());
        assert!(degenerate.faces_with_aspect_ratio_at_least(1e9).is_empty());
    }
}
