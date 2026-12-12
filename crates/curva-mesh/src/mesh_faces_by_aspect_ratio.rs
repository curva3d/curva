//! The faces ExtractMeshFacesByAspectRatio picks: those whose aspect ratio is at most a threshold.
//! A face's aspect ratio is its longest edge over its shortest, measured along its corners, the
//! last to the first. A face with a zero-length edge has no finite ratio and is never picked.
//!
//! Rhino 8's option names, defaults, prompt wording and the threshold it uses are not measured
//! yet (**to confirm on screen**). This is the test only; the command is not wired.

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

    /// The indices of the faces whose aspect ratio is at most `max`, in order.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-aspect-ratio
    pub fn faces_with_aspect_ratio_at_most(&self, max: f64) -> Vec<usize> {
        self.face_aspect_ratios()
            .into_iter()
            .enumerate()
            .filter(|&(_, ratio)| ratio <= max)
            .map(|(k, _)| k)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::Mesh;

    /// Face 0: an equilateral triangle of side 1. Face 1: a sliver, 10 long and 0.1 high.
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
    fn a_threshold_of_two_keeps_the_triangle_and_drops_the_sliver() {
        let mesh = triangle_and_sliver();
        assert_eq!(mesh.faces_with_aspect_ratio_at_most(2.0), vec![0]);
    }

    #[test]
    fn a_zero_length_edge_has_no_finite_ratio() {
        let points = vec![[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let degenerate = Mesh::new(points, &[vec![0, 1, 2]]).unwrap();
        assert!(degenerate.face_aspect_ratios()[0].is_infinite());
        assert!(degenerate.faces_with_aspect_ratio_at_most(1e9).is_empty());
    }
}
