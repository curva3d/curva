//! The offsets of a curtain wall's top when its faces lean, at the corners of its path.
//!
//! Each segment's face tilts about its base line, so at height `h` it has moved `d = h * tan(lean)`
//! along its outward normal. At a corner with unit normals `n1` and `n2` the corner point moves by
//! `d * (n1 + n2) / (1 + n1·n2)`: the ordinary mitre offset, so the corner edge is a straight line
//! from the base corner. Two cases cannot be solved, and are refused with None: a turn so sharp that
//! the normals nearly oppose each other, and a segment whose top would shrink to nothing or turn
//! round, which happens when the lean goes inwards.

/// `1 + n1·n2` below this is a turn sharper than about 155 degrees, which has no clean mitre.
pub(crate) const MIN_JOINT: f64 = 0.1;

/// The shortest a top edge may be, in mm, and still keep its way along its segment.
pub(crate) const MIN_TOP: f64 = 1.0;

/// Below this length a segment has no direction, in mm.
const EPS: f64 = 1e-9;

type Plan = [f64; 2];

fn dot(a: Plan, b: Plan) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// The mitre offset of one corner, for a lean `d` mm. None for a turn too sharp to solve.
pub(crate) fn corner_offset(n1: Plan, n2: Plan, d: f64) -> Option<Plan> {
    let joint = 1.0 + dot(n1, n2);
    (joint >= MIN_JOINT).then(|| {
        let scale = d / joint;
        [scale * (n1[0] + n2[0]), scale * (n1[1] + n2[1])]
    })
}

/// The offset of every point of a path, for a lean `d` mm, with each segment's face on its right.
/// The ends take their segment's normal; the corners take their mitre. None when a corner cannot be
/// solved, a segment has no length, or a top edge would shrink to nothing or turn round.
pub(crate) fn offsets(path: &[Plan], d: f64) -> Option<Vec<Plan>> {
    if path.len() < 2 {
        return None;
    }
    let mut units = Vec::with_capacity(path.len() - 1);
    let mut normals = Vec::with_capacity(path.len() - 1);
    for w in path.windows(2) {
        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let length = dx.hypot(dy);
        if length <= EPS {
            return None;
        }
        let u = [dx / length, dy / length];
        units.push(u);
        normals.push([u[1], -u[0]]);
    }
    let segments = normals.len();
    let mut off = Vec::with_capacity(path.len());
    off.push([d * normals[0][0], d * normals[0][1]]);
    for i in 1..segments {
        off.push(corner_offset(normals[i - 1], normals[i], d)?);
    }
    off.push([d * normals[segments - 1][0], d * normals[segments - 1][1]]);
    for i in 0..segments {
        let (a, b) = (path[i], path[i + 1]);
        let (oa, ob) = (off[i], off[i + 1]);
        let top = [b[0] + ob[0] - a[0] - oa[0], b[1] + ob[1] - a[1] - oa[1]];
        if dot(top, units[i]) < MIN_TOP {
            return None;
        }
    }
    Some(off)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Plan, b: Plan) -> bool {
        (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
    }

    #[test]
    fn no_lean_moves_nothing() {
        let path = [[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0]];
        let off = offsets(&path, 0.0).expect("no lean always solves");
        assert!(off.iter().all(|o| close(*o, [0.0, 0.0])));
    }

    #[test]
    fn a_straight_joint_moves_both_ends_by_the_same_normal() {
        let path = [[0.0, 0.0], [1000.0, 0.0], [2000.0, 0.0]];
        let off = offsets(&path, 100.0).expect("a straight wall solves");
        assert!(close(off[1], [0.0, -100.0]), "{:?}", off[1]);
    }

    #[test]
    fn a_right_angle_leaning_out_is_the_mitre() {
        let path = [[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0]];
        let off = offsets(&path, 100.0).expect("a right angle solves");
        assert!(close(off[0], [0.0, -100.0]));
        assert!(close(off[1], [100.0, -100.0]), "{:?}", off[1]);
        assert!(close(off[2], [100.0, 0.0]));
    }

    #[test]
    fn a_right_angle_leaning_in_is_the_mitre_reversed() {
        let path = [[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0]];
        let off = offsets(&path, -100.0).expect("leaning in solves while the segments hold");
        assert!(close(off[1], [-100.0, 100.0]), "{:?}", off[1]);
    }

    #[test]
    fn a_45_degree_turn_moves_its_corner_by_d_over_cos_22_5() {
        let c = std::f64::consts::FRAC_1_SQRT_2;
        let path = [[0.0, 0.0], [1000.0, 0.0], [1000.0 + 1000.0 * c, 1000.0 * c]];
        let off = offsets(&path, 100.0).expect("a 45 degree turn solves");
        let mag = off[1][0].hypot(off[1][1]);
        assert!(
            (mag - 100.0 / (22.5f64).to_radians().cos()).abs() < 0.01,
            "{mag}"
        );
    }

    #[test]
    fn a_135_degree_turn_moves_its_corner_by_d_over_cos_67_5() {
        let c = std::f64::consts::FRAC_1_SQRT_2;
        let path = [[0.0, 0.0], [1000.0, 0.0], [1000.0 - 1000.0 * c, 1000.0 * c]];
        let off = offsets(&path, 100.0).expect("a 135 degree turn solves");
        let mag = off[1][0].hypot(off[1][1]);
        assert!(
            (mag - 100.0 / (67.5f64).to_radians().cos()).abs() < 0.01,
            "{mag}"
        );
    }

    #[test]
    fn a_sharp_turn_is_refused() {
        let (s, c) = (10.0f64.to_radians().sin(), 10.0f64.to_radians().cos());
        // A turn of 170 degrees: the walk comes back almost on itself.
        let path = [[0.0, 0.0], [1000.0, 0.0], [1000.0 - 1000.0 * c, 1000.0 * s]];
        assert!(offsets(&path, 100.0).is_none());
    }

    #[test]
    fn a_short_segment_leaning_in_is_refused() {
        // A 10 mm tab: leaning in by 100 mm turns its top round.
        let path = [[0.0, 0.0], [1000.0, 0.0], [1000.0, 10.0], [0.0, 10.0]];
        assert!(offsets(&path, -100.0).is_none());
        assert!(offsets(&path, 100.0).is_some());
    }
}
