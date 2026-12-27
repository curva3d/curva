//! The slope of a built roof under a plan point: the plane a square opening is cut square to. The
//! slope is read from the roof's own built faces, so it is the roof as it stands, whatever its form.

use curva_kernel::{Body, Point};

/// The upward slope under the plan point `at` of the built roof `bodies`: the outward (upward)
/// normal of the top face there, and the point of that face directly above `at`. The highest such
/// face wins. `None` when no roof surface lies over `at`.
#[must_use]
pub fn slope_under(bodies: &[Body], at: Point) -> Option<(Point, Point)> {
    let mut best: Option<(f64, Point, Point)> = None;
    for body in bodies {
        let Ok(faces) = body.counts().map(|counts| counts[0]) else {
            continue;
        };
        let Ok((_, top)) = body.bounds() else {
            continue;
        };
        let high = [at[0], at[1], top[2] + 1.0];
        for face in 0..faces {
            let Ok(foot) = body.face_closest_point(face, high) else {
                continue;
            };
            let Ok(normal) = body.face_normal_near(face, foot) else {
                continue;
            };
            if normal[2] <= 0.0 {
                continue;
            }
            // Along the face's plane, the height above `at` is the foot's, tilted by the normal.
            let z = foot[2]
                - (normal[0] * (at[0] - foot[0]) + normal[1] * (at[1] - foot[1])) / normal[2];
            let probe = [at[0], at[1], z];
            let on = body
                .on_surface(&[probe])
                .is_ok_and(|hits| hits.first() == Some(&true));
            if on && best.is_none_or(|(height, _, _)| z > height) {
                best = Some((z, normal, probe));
            }
        }
    }
    best.map(|(_, normal, probe)| (normal, probe))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roofs;

    /// A shed roof of 8000 by 6000 mm at `slope` degrees, built as the roof command builds it.
    fn shed(slope: f64) -> Vec<Body> {
        let outline = vec![
            [0.0, 0.0, 0.0],
            [8000.0, 0.0, 0.0],
            [8000.0, 6000.0, 0.0],
            [0.0, 6000.0, 0.0],
        ];
        let values = roofs::values("shed", slope);
        roofs::solids(&outline, &[], &values, 1.0).expect("a shed roof builds")
    }

    #[test]
    fn a_30_degree_shed_slope_has_a_normal_of_30_degrees_from_the_vertical() {
        let bodies = shed(30.0);
        let (normal, point) =
            slope_under(&bodies, [4000.0, 3000.0, 0.0]).expect("a slope over the middle");
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        assert!((length - 1.0).abs() < 1e-6, "unit normal, length {length}");
        assert!(
            (normal[2] - 30f64.to_radians().cos()).abs() < 1e-3,
            "normal {normal:?}"
        );
        assert!((point[0] - 4000.0).abs() < 1e-6 && (point[1] - 3000.0).abs() < 1e-6);
    }

    #[test]
    fn nothing_over_a_point_outside_the_roof() {
        let bodies = shed(30.0);
        assert!(slope_under(&bodies, [20000.0, 3000.0, 0.0]).is_none());
    }
}
