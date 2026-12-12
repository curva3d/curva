//! The faces ExtractMeshFacesByDraftAngle picks: those whose draft angle, relative to a pull
//! direction, lies within a range (inclusive). A face's draft angle is 90° minus the angle between
//! its normal and the pull direction, so a wall parallel to the pull has draft 0°, a face
//! turned to face the pull has 90°, and one facing away has −90°.
//!
//! Rhino 8's option names, defaults, prompt wording and the sign convention are not measured
//! headlessly (**to confirm on screen**). This is the test only; the command is not wired.

use crate::{Mesh, Point};

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Mesh {
    /// Each face's draft angle in degrees, relative to `pull` (any length, not zero): 90° minus
    /// the angle between the face's normal and `pull`. A degenerate face has draft 0°.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-draft-angle
    pub fn face_draft_angles(&self, pull: Point) -> Vec<f64> {
        let points = self.vertices();
        let len = dot(pull, pull).sqrt();
        self.faces()
            .map(|face| {
                // Newell's normal: the sum of the cross products of consecutive corners.
                let mut n = [0.0; 3];
                for k in 0..face.len() {
                    let a = points[face[k] as usize];
                    let b = points[face[(k + 1) % face.len()] as usize];
                    let c = cross(a, b);
                    for i in 0..3 {
                        n[i] += c[i];
                    }
                }
                let n_len = dot(n, n).sqrt();
                if n_len == 0.0 || len == 0.0 {
                    return 0.0;
                }
                let cos = (dot(n, pull) / (n_len * len)).clamp(-1.0, 1.0);
                90.0 - cos.acos().to_degrees()
            })
            .collect()
    }

    /// The indices of the faces whose draft angle relative to `pull` is at least `min` and at
    /// most `max` degrees, in order.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-draft-angle
    pub fn faces_with_draft_angle_between(&self, pull: Point, min: f64, max: f64) -> Vec<usize> {
        self.face_draft_angles(pull)
            .into_iter()
            .enumerate()
            .filter(|&(_, draft)| draft >= min && draft <= max)
            .map(|(k, _)| k)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Frame, Mesh};

    #[test]
    fn a_box_has_top_bottom_and_wall_drafts_for_a_vertical_pull() {
        // Pulled along +Z: the top faces the pull (90°), the bottom faces away (−90°), the four
        // walls are parallel to it (0°).
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        let mut drafts = boxed.face_draft_angles([0.0, 0.0, 1.0]);
        drafts.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(drafts.len(), 6);
        assert!((drafts[0] + 90.0).abs() < 1e-9, "{drafts:?}");
        assert!((drafts[5] - 90.0).abs() < 1e-9, "{drafts:?}");
        for wall in &drafts[1..5] {
            assert!(wall.abs() < 1e-9, "{drafts:?}");
        }
    }

    #[test]
    fn the_walls_are_picked_by_a_range_around_zero() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        let walls = boxed.faces_with_draft_angle_between([0.0, 0.0, 1.0], -1.0, 1.0);
        assert_eq!(walls.len(), 4);
        let top = boxed.faces_with_draft_angle_between([0.0, 0.0, 1.0], 89.0, 91.0);
        assert_eq!(top.len(), 1);
    }

    #[test]
    fn a_pull_scaled_up_gives_the_same_drafts() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        let unit = boxed.face_draft_angles([0.0, 0.0, 1.0]);
        let long = boxed.face_draft_angles([0.0, 0.0, 7.0]);
        for (a, b) in unit.iter().zip(&long) {
            assert!((a - b).abs() < 1e-9);
        }
    }
}
