//! The faces ExtractMeshFacesByAspectRatio picks, as Rhino 8 takes them: those whose aspect ratio
//! is at least a threshold, the threshold included.
//!
//! Rhino's ratio (measured 14 December 2026, matching its `GetFaceAspectRatio` on 900 random
//! quads): for a triangle, the longest edge squared over twice the area; a quad is cut along its
//! shorter diagonal and takes the larger of the two triangles. A triangle with no area counts as
//! zero. So a square is 2, not 1, and a 1 × 5 rectangle 5.2.
//!
//! The command uses [`Mesh::faces_with_rhino_aspect_ratio_at_least`]. `face_aspect_ratios` and
//! `faces_with_aspect_ratio_at_least` (longest edge over shortest) were written before this was
//! measured, do not match Rhino, and nothing calls them. Removing them and their tests waits for
//! the owner's yes, as for any test on main.

use crate::Mesh;

impl Mesh {
    /// Each face's aspect ratio as Rhino 8 computes it, in the order of the faces.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-aspect-ratio
    pub fn rhino_face_aspect_ratios(&self) -> Vec<f64> {
        let points = self.vertices();
        self.faces()
            .map(|face| {
                let p = |k: usize| points[face[k] as usize];
                if face.len() == 3 {
                    triangle_ratio(p(0), p(1), p(2))
                } else if squared(p(0), p(2)) <= squared(p(1), p(3)) {
                    triangle_ratio(p(0), p(1), p(2)).max(triangle_ratio(p(0), p(2), p(3)))
                } else {
                    triangle_ratio(p(0), p(1), p(3)).max(triangle_ratio(p(1), p(2), p(3)))
                }
            })
            .collect()
    }

    /// The indices of the faces whose Rhino aspect ratio is at least `min`, in order.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-aspect-ratio
    pub fn faces_with_rhino_aspect_ratio_at_least(&self, min: f64) -> Vec<usize> {
        self.rhino_face_aspect_ratios()
            .into_iter()
            .enumerate()
            .filter(|&(_, ratio)| ratio >= min)
            .map(|(k, _)| k)
            .collect()
    }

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

/// The distance from `a` to `b`, squared.
fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (b[i] - a[i]) * (b[i] - a[i])).sum()
}

/// A triangle's longest edge squared over twice its area, or zero when it has no area.
fn triangle_ratio(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let u: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
    let cross = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let twice_area = cross.iter().map(|x| x * x).sum::<f64>().sqrt();
    if twice_area > 0.0 {
        squared(a, b).max(squared(b, c)).max(squared(c, a)) / twice_area
    } else {
        0.0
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

    /// One face with these corners, as Rhino measures it.
    fn ratio(corners: &[[f64; 3]]) -> f64 {
        let face: Vec<u32> = (0..corners.len() as u32).collect();
        Mesh::new(corners.to_vec(), &[face])
            .unwrap()
            .rhino_face_aspect_ratios()[0]
    }

    #[test]
    fn rhinos_ratio_matches_what_rhino_8_gave() {
        let measured: [(&[[f64; 2]], f64); 8] = [
            (&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], 2.0),
            (&[[0.0, 0.0], [5.0, 0.0], [5.0, 1.0], [0.0, 1.0]], 5.2),
            (&[[0.0, 0.0], [10.0, 0.0], [6.0, 3.0], [4.0, 3.0]], 7.5),
            (&[[0.0, 0.0], [10.0, 0.0], [5.0, 0.5]], 20.0),
            (&[[0.0, 0.0], [10.0, 0.0], [19.9, 1.0], [9.9, 1.0]], 10.0),
            (&[[0.0, 0.0], [10.0, 0.0], [0.0, 1.0]], 10.1),
            (
                &[[0.0, 0.0], [4.0, -1.0], [10.0, 0.0], [4.0, 1.0]],
                37.0 / 12.0,
            ),
            (
                &[[0.0, 0.0], [7.0, 1.0], [5.0, 4.0], [1.0, 2.0]],
                50.0 / 13.0,
            ),
        ];
        for (corners, rhino) in measured {
            let flat: Vec<[f64; 3]> = corners.iter().map(|p| [p[0], p[1], 0.0]).collect();
            let ours = ratio(&flat);
            assert!(
                (ours - rhino).abs() < 1e-9,
                "{corners:?}: {ours}, not {rhino}"
            );
        }
        let warped = [
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 1.0, 3.0],
            [0.0, 1.0, 0.0],
        ];
        assert!((ratio(&warped) - 4.25).abs() < 1e-9, "{}", ratio(&warped));
    }

    #[test]
    fn a_triangle_with_no_area_counts_as_zero() {
        let line = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        assert!(ratio(&line).abs() < 1e-12);
    }
}
