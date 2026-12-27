//! The faces ExtractMeshFacesByAspectRatio picks, as Rhino 8 takes them: those whose aspect ratio
//! is at least a threshold, the threshold included.
//!
//! Rhino's ratio (measured 14 December 2026, matching its `GetFaceAspectRatio` on 900 random
//! quads): for a triangle, the longest edge squared over twice the area; a quad is cut along its
//! shorter diagonal and takes the larger of the two triangles. A triangle with no area counts as
//! zero. So a square is 2, not 1, and a 1 × 5 rectangle 5.2.

use crate::{Mesh, Point};

impl Mesh {
    /// Each face's aspect ratio as Rhino 8 computes it, in the order of the faces.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-aspect-ratio
    pub fn rhino_face_aspect_ratios(&self) -> Vec<f64> {
        (0..self.face_count())
            .map(|face| self.rhino_face_aspect_ratio(face))
            .collect()
    }

    /// The aspect ratio of face `face` as Rhino 8 computes it.
    pub(crate) fn rhino_face_aspect_ratio(&self, face: usize) -> f64 {
        let (points, face) = (self.vertices(), self.face(face));
        let corners: Vec<Point> = face.iter().map(|&v| points[v as usize]).collect();
        rhino_points_aspect_ratio(&corners)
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
}

/// The aspect ratio of a face of three or four corner points, as Rhino 8 computes it.
pub(crate) fn rhino_points_aspect_ratio(corners: &[Point]) -> f64 {
    let p = |k: usize| corners[k];
    if corners.len() == 3 {
        triangle_ratio(p(0), p(1), p(2))
    } else if squared(p(0), p(2)) <= squared(p(1), p(3)) {
        triangle_ratio(p(0), p(1), p(2)).max(triangle_ratio(p(0), p(2), p(3)))
    } else {
        triangle_ratio(p(0), p(1), p(3)).max(triangle_ratio(p(1), p(2), p(3)))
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
