//! The plain geometry of a corner between walls of different base or height (#1228): the heights
//! two walls share, the corner points of their outlines, and the cutters that trim a lengthened
//! wall. Millimetres throughout.

use curva_kernel::{Body, Curve, KernelError, Point};

/// A height range, from its bottom to its top.
pub(crate) type Span = (f64, f64);

/// A plan point.
pub(crate) type Plan = [f64; 2];

/// Lengths shorter than this are none.
pub(crate) const EPS: f64 = 1e-6;

/// Where two walls stand: the range they share, and the ranges where the first stands alone.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stand {
    /// The shared range, when the walls overlap in height.
    pub(crate) shared: Option<Span>,
    /// The ranges where the first wall stands without the second.
    pub(crate) alone: Vec<Span>,
}

/// The heights where the walls `a` and `b`, each given as its `(base, top)`, stand.
pub(crate) fn stand(a: Span, b: Span) -> Stand {
    let lo = a.0.max(b.0);
    let hi = a.1.min(b.1);
    if hi - lo <= EPS {
        return Stand {
            shared: None,
            alone: vec![a],
        };
    }
    let mut alone = Vec::new();
    if lo - a.0 > EPS {
        alone.push((a.0, lo));
    }
    if a.1 - hi > EPS {
        alone.push((hi, a.1));
    }
    Stand {
        shared: Some((lo, hi)),
        alone,
    }
}

/// The unit vector from `a` towards `b`.
pub(crate) fn towards(a: Plan, b: Plan) -> Plan {
    let v = [b[0] - a[0], b[1] - a[1]];
    let len = v[0].hypot(v[1]).max(EPS);
    [v[0] / len, v[1] / len]
}

/// The distance between two points.
pub(crate) fn dist(p: Plan, q: Plan) -> f64 {
    (p[0] - q[0]).hypot(p[1] - q[1])
}

/// `p` moved `by` along the unit vector `u`.
pub(crate) fn along(p: Plan, u: Plan, by: f64) -> Plan {
    [p[0] + u[0] * by, p[1] + u[1] * by]
}

/// Where the line through `p` with direction `d` meets the line through `q` with direction `e`;
/// `None` for parallel lines.
fn line_meet(p: Plan, d: Plan, q: Plan, e: Plan) -> Option<Plan> {
    let cross = d[0] * e[1] - d[1] * e[0];
    if cross.abs() < 1e-12 {
        return None;
    }
    let qp = [q[0] - p[0], q[1] - p[1]];
    let t = (qp[0] * e[1] - qp[1] * e[0]) / cross;
    Some(along(p, d, t))
}

/// The inner and outer corner of a joint where two walls, centred on lines from `joint` to
/// `a_far` (`a_thick` thick) and to `b_far` (`b_thick`), meet. The inner corner is on the inside
/// of both walls, the outer one outside both. `None` for walls in line.
pub(crate) fn inner_outer(
    joint: Plan,
    a_far: Plan,
    a_thick: f64,
    b_far: Plan,
    b_thick: f64,
) -> Option<(Plan, Plan)> {
    let a = towards(joint, a_far);
    let b = towards(joint, b_far);
    // Each wall's normal, pointing to the side the other wall runs on.
    let normal = |u: Plan, other: Plan| {
        let n = [-u[1], u[0]];
        let sign = (n[0] * other[0] + n[1] * other[1]).signum();
        [n[0] * sign, n[1] * sign]
    };
    let (na, nb) = (normal(a, b), normal(b, a));
    let corner = |side: f64| {
        line_meet(
            along(joint, na, side * a_thick / 2.0),
            a,
            along(joint, nb, side * b_thick / 2.0),
            b,
        )
    };
    Some((corner(1.0)?, corner(-1.0)?))
}

/// The side of the line through `a` and `b` that `p` lies on, as a signed area (positive left).
fn signed(a: Plan, b: Plan, p: Plan) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// The square of side `size` centred on `centre`, cut to the half-plane of the line through `a`
/// and `b` on the side where `side` lies. Empty when `side` is on the line.
pub(crate) fn half_square(a: Plan, b: Plan, side: Plan, centre: Plan, size: f64) -> Vec<Plan> {
    let h = size / 2.0;
    let square = [
        [centre[0] - h, centre[1] - h],
        [centre[0] + h, centre[1] - h],
        [centre[0] + h, centre[1] + h],
        [centre[0] - h, centre[1] + h],
    ];
    let sign = signed(a, b, side);
    if sign.abs() < EPS {
        return Vec::new();
    }
    let keep = |p: Plan| signed(a, b, p) * sign >= 0.0;
    let mut out = Vec::new();
    for (i, &p) in square.iter().enumerate() {
        let q = square[(i + 1) % square.len()];
        let kept = keep(p);
        if kept {
            out.push(p);
        }
        if kept != keep(q) {
            let (sp, sq) = (signed(a, b, p), signed(a, b, q));
            let t = sp / (sp - sq);
            out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
        }
    }
    out
}

/// A prism of the plan polygon `poly` from height `z0` to `z1`, as a kernel body.
///
/// # Errors
///
/// When the polygon has fewer than three points or the kernel cannot make the solid.
pub(crate) fn prism(poly: &[Plan], z0: f64, z1: f64) -> Result<Body, KernelError> {
    let mut points: Vec<Point> = Vec::with_capacity(poly.len());
    for p in poly {
        if points.last().is_none_or(|l| dist([l[0], l[1]], *p) > 1e-9) {
            points.push([p[0], p[1], z0]);
        }
    }
    while points.len() > 1
        && points
            .last()
            .is_some_and(|l| dist([l[0], l[1]], [points[0][0], points[0][1]]) < 1e-9)
    {
        points.pop();
    }
    if points.len() < 3 {
        return Err(KernelError("a cutter needs a polygon".to_owned()));
    }
    let curve = Curve::polyline(points, true)?;
    Body::extruded(&[curve], [0.0, 0.0, 1.0], z1 - z0, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Plan, b: Plan) -> bool {
        dist(a, b) < 1e-6
    }

    #[test]
    fn a_wall_beside_a_raised_one_stands_alone_below_it() {
        let s = stand((0.0, 2700.0), (500.0, 2700.0));
        assert_eq!(s.shared, Some((500.0, 2700.0)));
        assert_eq!(s.alone, vec![(0.0, 500.0)]);
        assert!(stand((500.0, 2700.0), (0.0, 2700.0)).alone.is_empty());
    }

    #[test]
    fn a_taller_wall_can_stand_alone_at_both_ends() {
        let s = stand((0.0, 3200.0), (500.0, 2700.0));
        assert_eq!(s.alone, vec![(0.0, 500.0), (2700.0, 3200.0)]);
    }

    #[test]
    fn walls_with_no_shared_height_have_no_shared_part() {
        let s = stand((0.0, 1000.0), (1000.0, 2000.0));
        assert_eq!(s.shared, None);
        assert_eq!(s.alone, vec![(0.0, 1000.0)]);
    }

    #[test]
    fn a_right_corner_of_unequal_walls_has_its_points_on_both_faces() {
        let (inner, outer) = inner_outer([4000.0, 0.0], [0.0, 0.0], 230.0, [4000.0, 2000.0], 100.0)
            .expect("corners");
        assert!(close(inner, [3950.0, 115.0]), "{inner:?}");
        assert!(close(outer, [4050.0, -115.0]), "{outer:?}");
        assert!(inner_outer([0.0, 0.0], [1.0, 0.0], 1.0, [-1.0, 0.0], 1.0).is_none());
    }

    #[test]
    fn a_half_square_cut_through_its_centre_has_half_its_area() {
        let half = half_square(
            [3885.0, 115.0],
            [4115.0, -115.0],
            [4115.0, 115.0],
            [4000.0, 0.0],
            1000.0,
        );
        let n = half.len();
        let area = (0..n)
            .map(|i| {
                let (p, q) = (half[i], half[(i + 1) % n]);
                p[0] * q[1] - q[0] * p[1]
            })
            .sum::<f64>()
            .abs()
            / 2.0;
        assert!((area - 500_000.0).abs() < 1e-6, "area {area}");
    }

    #[test]
    fn a_prism_has_the_volume_of_its_triangle_times_its_height() {
        let tri = [[3885.0, 115.0], [4115.0, 115.0], [4115.0, -115.0]];
        let v = prism(&tri, 500.0, 2700.0)
            .expect("prism")
            .volume()
            .expect("volume");
        assert!((v - 0.5 * 230.0 * 230.0 * 2200.0).abs() < 1e3, "{v}");
        assert!(prism(&[[0.0, 0.0], [1.0, 0.0]], 0.0, 10.0).is_err());
    }
}
