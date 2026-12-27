//! Full circles and their cylinders, as OPO gives them (see `convert`): a circle OPO writes as one
//! closed rational curve is built as a true circle, and an extrusion of one is a true cylinder.

use crate::convert::MM;
use crate::mitre::{SAME, dot, len, mm, sub};

/// A vector of unit length in the same direction.
fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = len(a);
    [a[0] / n, a[1] / n, a[2] / n]
}
use curva_kernel::Body;
use opo_engine::NurbsCurve;

/// A full circle that OPO gives as one closed degree-2 rational curve of nine control points: the
/// first, third and so on on the circle, the others on its square, with weights 1 and √½ in turn,
/// and the standard knots. Returned as its centre and radius (metres) and the unit directions of
/// its plane, the second a quarter turn on from the first, in the order the curve runs. `None` for
/// any other curve. Such a loop is built as a true circle, so its extrusion is a true cylinder
/// (one round face), not a spline's many faces.
pub(crate) fn full_circle(c: &NurbsCurve) -> Option<FullCircle> {
    if c.degree != 2 || c.points.len() != 9 || c.weights.len() != 9 {
        return None;
    }
    let root_half = std::f64::consts::FRAC_1_SQRT_2;
    let weights_ok = c.weights.iter().enumerate().all(|(i, w)| {
        let want = if i % 2 == 0 { 1.0 } else { root_half };
        (w - want).abs() <= 1e-12
    });
    if !weights_ok || len(sub(c.points[0], c.points[8])) > SAME {
        return None;
    }
    let standard = [
        0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0,
    ];
    let (first, last) = (c.knots.first()?, c.knots.last()?);
    if c.knots.len() != standard.len()
        || (last - first).abs() <= 1e-12
        || !c
            .knots
            .iter()
            .zip(standard)
            .all(|(k, s)| ((k - first) / (last - first) - s).abs() <= 1e-9)
    {
        return None;
    }
    let p = &c.points;
    let centre = sub(p[0], sub(p[0], p[4]).map(|d| d / 2.0));
    let radius = len(sub(p[0], centre));
    if radius <= SAME {
        return None;
    }
    let x = sub(p[0], centre).map(|d| d / radius);
    // P1 is a corner, x + y: y is what is left of it once x is taken away.
    let y = sub(sub(p[1], centre).map(|d| d / radius), x);
    if (len(y) - 1.0).abs() > 1e-6 || dot(x, y).abs() > 1e-6 {
        return None;
    }
    let neg = |v: [f64; 3]| v.map(|d| -d);
    let expected = [
        x,
        sub(x, neg(y)),
        y,
        sub(y, x),
        neg(x),
        neg(sub(x, neg(y))),
        neg(y),
        sub(x, y),
    ];
    for (i, e) in expected.iter().enumerate() {
        let v = sub(p[i], centre).map(|d| d / radius);
        if len(sub(v, *e)) > 1e-6 {
            return None;
        }
    }
    Some(FullCircle {
        centre,
        radius,
        x,
        y,
    })
}

/// A full circle as OPO gives it: its centre and radius (metres) and the unit directions of its
/// plane, the second a quarter turn on from the first, in the order the curve runs.
#[derive(Clone, Copy)]
pub(crate) struct FullCircle {
    pub(crate) centre: [f64; 3],
    pub(crate) radius: f64,
    pub(crate) x: [f64; 3],
    pub(crate) y: [f64; 3],
}

/// The most cylinders kept, the most recently used last. Older sizes are built again if needed.
const CYLINDER_CACHE: usize = 64;

thread_local! {
    /// The cylinders built so far, by radius and height in metres rounded to a nanometre (their bit
    /// patterns). Each size is built once, at the origin; every equal cylinder after it is a copy.
    static CYLINDERS: std::cell::RefCell<Vec<((u64, u64), Body)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A length rounded to a nanometre: a circle's radius worked out from its spline differs in its
/// last digits from place to place, and equal cylinders must still be found.
pub(crate) fn rounded_metres(v: f64) -> f64 {
    (v * 1e9).round() / 1e9
}

/// A full circle pulled straight out of its plane, as a true cylinder on that circle: the cylinder
/// of that size is built once per thread and copies are placed on each circle, so equal balusters
/// cost one build. Returns the solid and whether it is a copy. `None` when the pull is not along the
/// circle's normal in the circle's turning sense, or the cylinder cannot be made, and the general
/// path is used.
pub(crate) fn cylinder_on(circle: FullCircle, pull: [f64; 3]) -> Option<(Body, bool)> {
    let FullCircle { centre, x, y, .. } = circle;
    let radius = rounded_metres(circle.radius);
    let height = rounded_metres(len(pull));
    if radius <= 0.0 || height <= 0.0 {
        return None;
    }
    // y made exactly across x, so the placement is a turn and a move, with nothing stretched.
    let across = dot(x, y);
    let y = unit(sub(y, [across * x[0], across * x[1], across * x[2]]));
    let normal = [
        x[1] * y[2] - x[2] * y[1],
        x[2] * y[0] - x[0] * y[2],
        x[0] * y[1] - x[1] * y[0],
    ];
    if len(sub(unit(pull), normal)) > 1e-6 {
        return None;
    }
    let key = (radius.to_bits(), height.to_bits());
    let found = CYLINDERS.with(|c| {
        let mut c = c.borrow_mut();
        let at = c.iter().position(|(k, _)| *k == key)?;
        let entry = c.remove(at);
        let solid = entry.1.clone();
        c.push(entry);
        Some(solid)
    });
    let (local, reused) = match found {
        Some(b) => (b, true),
        None => {
            let b = Body::cylinder([0.0; 3], radius * MM, height * MM).ok()?;
            CYLINDERS.with(|c| {
                let mut c = c.borrow_mut();
                if c.len() >= CYLINDER_CACHE {
                    c.remove(0);
                }
                c.push((key, b.clone()));
            });
            (b, false)
        }
    };
    let c = mm(centre);
    let map = [
        [x[0], x[1], x[2], 0.0],
        [y[0], y[1], y[2], 0.0],
        [normal[0], normal[1], normal[2], 0.0],
        [c[0], c[1], c[2], 1.0],
    ];
    local.transformed(map).ok().map(|solid| (solid, reused))
}
