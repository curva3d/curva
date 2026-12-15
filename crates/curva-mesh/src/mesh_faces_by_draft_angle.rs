//! The faces ExtractMeshFacesByDraftAngle takes, as Rhino 8 takes them: those whose angle from the
//! camera lies within a range, both ends included. A face's angle is measured between its normal
//! and the direction from the model toward the camera, which is the reverse of the view direction:
//! in a top view that is +Z, so the top faces are at 0° and the bottom faces at 180°.
//!
//! Measured in Rhino 8 (headless, 14 December 2026), with the options as Rhino prints them
//! (StartAngleFromCameraDir 0, EndAngleFromCameraDir 89, BorderOnly No, MakeCopy No):
//! - five separate quads with normals at 0, 30, 60, 100 and 180 degrees from +Z, top view: 0 to 89
//!   took the faces at 0, 30 and 60; 20 to 70 took 30 and 60; 0 to 150 took the faces up to 100;
//!   90 to 180 took the faces at 100 and 180;
//! - a closed box, top view: 0 to 90 took the top and the four walls (exactly 90°), and 90 to 180
//!   took the walls and the bottom, so both ends are included at exact values;
//! - when every face is in range, nothing is extracted and the mesh stays as it was;
//! - a perspective camera looking straight down from off to one side took the same faces as the top
//!   view; a camera tilted 45 degrees from straight down took, for 0 to 89, the faces at 45, 15, 15
//!   and 55 degrees from the direction toward the camera, and for 0 to 46 the faces at 45, 15 and
//!   15: the reverse of the view direction, not +Z, not the view direction itself, and not each
//!   face's own line of sight;
//! - the 30-degree face of those quads was taken by 0 to 30 and left out of 30 to 60. Its
//!   single-precision vertices put its angle 4.5e-7 degrees above 30, so this kernel takes it in
//!   30 to 60 and leaves it out of 0 to 30. The tolerance is not the cause (see the tests).
//!
//! The command is `ExtractMeshFacesByDraftAngle`, in `curva-commands`; BorderOnly is not built.

use crate::{Mesh, Point};

/// Angles closer than this many degrees to a limit count as on it, so an exact 0, 90 or 180 is
/// included despite rounding in the angle's arithmetic.
const ANGLE_TOLERANCE_DEGREES: f64 = 1e-9;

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
    /// Each face's angle in degrees, in 0 to 180, between its normal and `toward_camera` (the
    /// direction from the model toward the camera; any length, not zero). A degenerate face has no
    /// normal, so its angle is NaN.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-draft-angle
    pub fn face_angles_from_camera(&self, toward_camera: Point) -> Vec<f64> {
        let points = self.vertices();
        let len = dot(toward_camera, toward_camera).sqrt();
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
                    return f64::NAN;
                }
                let cos = (dot(n, toward_camera) / (n_len * len)).clamp(-1.0, 1.0);
                cos.acos().to_degrees()
            })
            .collect()
    }

    /// The indices, in order, of the faces whose angle from `toward_camera` is at least `min` and
    /// at most `max` degrees, both ends included. A degenerate face is never taken.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-faces-by-draft-angle
    pub fn faces_with_angle_from_camera_between(
        &self,
        toward_camera: Point,
        min: f64,
        max: f64,
    ) -> Vec<usize> {
        self.face_angles_from_camera(toward_camera)
            .into_iter()
            .enumerate()
            .filter(|&(_, angle)| {
                angle >= min - ANGLE_TOLERANCE_DEGREES && angle <= max + ANGLE_TOLERANCE_DEGREES
            })
            .map(|(k, _)| k)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Frame, Mesh};

    const UP: [f64; 3] = [0.0, 0.0, 1.0];
    const DOWN: [f64; 3] = [0.0, 0.0, -1.0];

    /// Five separate quads that share no corners. Face k has area k + 1 and its normal at
    /// `degrees[k]` from +Z, as in the Rhino 8 measurement.
    fn five_faces_at(degrees: [f64; 5]) -> Mesh {
        five_faces_rounded(degrees, |c| c)
    }

    /// The same five quads with every coordinate rounded to single precision, as Rhino stores
    /// mesh vertices.
    fn five_faces_in_single_precision(degrees: [f64; 5]) -> Mesh {
        five_faces_rounded(degrees, |c| f64::from(c as f32))
    }

    fn five_faces_rounded(degrees: [f64; 5], round: fn(f64) -> f64) -> Mesh {
        let mut points = Vec::new();
        let mut faces: Vec<[u32; 4]> = Vec::new();
        for (k, deg) in degrees.iter().enumerate() {
            let t = deg.to_radians();
            let area = k as f64 + 1.0;
            let y0 = 10.0 * k as f64;
            let (ux, uz) = (round(area * t.cos()), round(-area * t.sin()));
            let base = points.len() as u32;
            points.extend([
                [0.0, y0, 0.0],
                [ux, y0, uz],
                [ux, y0 + 1.0, uz],
                [0.0, y0 + 1.0, 0.0],
            ]);
            faces.push([base, base + 1, base + 2, base + 3]);
        }
        Mesh::new(points, faces.as_slice()).unwrap()
    }

    #[test]
    fn a_box_has_its_top_at_0_its_walls_at_90_and_its_bottom_at_180() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        let mut angles = boxed.face_angles_from_camera(UP);
        angles.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(angles.len(), 6);
        assert!(angles[0].abs() < 1e-9, "{angles:?}");
        assert!((angles[5] - 180.0).abs() < 1e-9, "{angles:?}");
        for wall in &angles[1..5] {
            assert!((wall - 90.0).abs() < 1e-9, "{angles:?}");
        }
    }

    #[test]
    fn the_defaults_0_to_89_take_only_the_top_of_a_box() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        let taken = boxed.faces_with_angle_from_camera_between(UP, 0.0, 89.0);
        assert_eq!(taken.len(), 1);
        assert!(boxed.face_angles_from_camera(UP)[taken[0]].abs() < 1e-9);
    }

    #[test]
    fn both_limits_are_included_at_exactly_0_90_and_180() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        // 0 to 90: the top and the four walls at exactly 90.
        assert_eq!(
            boxed
                .faces_with_angle_from_camera_between(UP, 0.0, 90.0)
                .len(),
            5
        );
        // 90 to 180: the four walls and the bottom at exactly 180.
        assert_eq!(
            boxed
                .faces_with_angle_from_camera_between(UP, 90.0, 180.0)
                .len(),
            5
        );
        // 90 to 90: the walls alone.
        assert_eq!(
            boxed
                .faces_with_angle_from_camera_between(UP, 90.0, 90.0)
                .len(),
            4
        );
    }

    #[test]
    fn when_every_face_is_in_range_all_are_returned() {
        // Rhino then extracts nothing and leaves the mesh as it was; the command has to do that.
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        assert_eq!(
            boxed
                .faces_with_angle_from_camera_between(UP, 0.0, 180.0)
                .len(),
            6
        );
    }

    #[test]
    fn the_five_faces_of_the_rhino_test_are_taken_as_rhino_takes_them() {
        let mesh = five_faces_at([0.0, 30.0, 60.0, 100.0, 180.0]);
        // Defaults 0 to 89: the faces at 0, 30 and 60 degrees; 100 and 180 stay.
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(UP, 0.0, 89.0),
            vec![0, 1, 2]
        );
        // 20 to 70: the faces at 30 and 60.
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(UP, 20.0, 70.0),
            vec![1, 2]
        );
        // 0 to 150: the faces up to 100 degrees; the one at 180 stays.
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(UP, 0.0, 150.0),
            vec![0, 1, 2, 3]
        );
        // 90 to 180: the faces at 100 and 180.
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(UP, 90.0, 180.0),
            vec![3, 4]
        );
    }

    #[test]
    fn a_reversed_camera_direction_takes_the_faces_on_the_other_side() {
        // From -Z the faces at 100 and 180 degrees from +Z are at 80 and 0, so 0 to 89 takes them.
        let mesh = five_faces_at([0.0, 30.0, 60.0, 100.0, 180.0]);
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(DOWN, 0.0, 89.0),
            vec![3, 4]
        );
    }

    #[test]
    fn a_tilted_camera_takes_the_faces_at_their_angles_from_its_own_direction() {
        // The camera 45 degrees from straight down: the direction toward it is (1, 0, 1)/sqrt(2),
        // and the five faces are at 45, 15, 15, 55 and 135 degrees from it. 0 to 89 takes the first
        // four; 0 to 46 takes the first three.
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let toward = [s, 0.0, s];
        let mesh = five_faces_at([0.0, 30.0, 60.0, 100.0, 180.0]);
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(toward, 0.0, 89.0),
            vec![0, 1, 2, 3]
        );
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(toward, 0.0, 46.0),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn a_face_exactly_on_a_limit_is_taken_by_both_ranges_that_meet_there() {
        // Exact geometry: the face at 30 degrees sits on the shared limit, and both ends are
        // included, so 0 to 30 and 30 to 60 each take it.
        let mesh = five_faces_at([0.0, 30.0, 60.0, 100.0, 180.0]);
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(UP, 0.0, 30.0),
            vec![0, 1]
        );
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(UP, 30.0, 60.0),
            vec![1, 2]
        );
    }

    #[test]
    fn the_30_degree_face_sits_just_above_30_in_the_vertices_rhino_stores() {
        // Rhino 8 took this face in 0 to 30 and left it out of 30 to 60. Rhino stores single-precision
        // vertices, and from those the face is 4.5e-7 degrees above 30, far outside the 1e-9
        // tolerance, so the tolerance is not the reason. Rhino's own angle arithmetic is the likely
        // difference (not read); this kernel follows the stored vertices, so it does the opposite.
        let mesh = five_faces_in_single_precision([0.0, 30.0, 60.0, 100.0, 180.0]);
        let margin = mesh.face_angles_from_camera(UP)[1] - 30.0;
        assert!(margin > 1e-7 && margin < 1e-6, "{margin}");
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(UP, 0.0, 30.0),
            vec![0]
        );
        assert_eq!(
            mesh.faces_with_angle_from_camera_between(UP, 30.0, 60.0),
            vec![1, 2]
        );
    }

    #[test]
    fn a_camera_direction_scaled_up_gives_the_same_angles() {
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        let unit = boxed.face_angles_from_camera(UP);
        let long = boxed.face_angles_from_camera([0.0, 0.0, 7.0]);
        for (a, b) in unit.iter().zip(&long) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn a_degenerate_face_has_no_angle_and_is_never_taken() {
        // Four corners at one point: the face has no normal.
        let mesh = Mesh::new(vec![[1.0, 1.0, 1.0]; 4], &[[0u32, 1, 2, 3]]).unwrap();
        assert!(mesh.face_angles_from_camera(UP)[0].is_nan());
        assert!(
            mesh.faces_with_angle_from_camera_between(UP, 0.0, 180.0)
                .is_empty()
        );
    }
}
