//! A straight extrusion cut at its two ends by the planes of two cutter extrusions, built as one
//! solid with no boolean. OPO draws a round rail's mitred ends this way (a flat outline pulled along
//! the rail, and a cutter pulled from each end plane). Each outline point is moved along the
//! extrusion onto each plane, and the start face, the end face and the sides are sewn together.
//! Anything that is not that shape gives `None`, and the boolean stays.

use crate::convert::MM;
use curva_kernel::{Body, Curve};
use opo_engine::{Body as OpoBody, Loop};

/// The tolerance for comparing corners, in metres (see `convert`).
const SAME: f64 = 1e-6;

fn mm(p: [f64; 3]) -> [f64; 3] {
    [p[0] * MM, p[1] * MM, p[2] * MM]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn len(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn mean(pts: &[[f64; 3]]) -> [f64; 3] {
    let n = pts.len() as f64;
    std::array::from_fn(|k| pts.iter().map(|p| p[k]).sum::<f64>() / n)
}

/// The vertices of a closed loop of straight edges, in metres; `None` when a curve is not one
/// straight edge, or the edges do not join end to end.
fn polygon_of(l: &Loop) -> Option<Vec<[f64; 3]>> {
    let n = l.0.len();
    if n < 3 {
        return None;
    }
    let mut pts = Vec::with_capacity(n);
    for (i, c) in l.0.iter().enumerate() {
        if c.degree != 1 || c.points.len() != 2 {
            return None;
        }
        let next = l.0[(i + 1) % n].points.first()?;
        if len(sub(c.points[1], *next)) > SAME {
            return None;
        }
        pts.push(c.points[0]);
    }
    Some(pts)
}

/// Newell's normal of a polygon, of the polygon's winding and not unit length.
fn newell(pts: &[[f64; 3]]) -> [f64; 3] {
    let mut n = [0.0; 3];
    for (i, a) in pts.iter().enumerate() {
        let b = pts[(i + 1) % pts.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

/// A plane a cutter cuts with: a point on it, its unit normal, and the side its cutter extends to
/// (`+1` or `-1` along the normal). The part is kept on the other side.
#[derive(Clone, Copy)]
struct CutPlane {
    point: [f64; 3],
    normal: [f64; 3],
    side: f64,
}

/// The plane of a cutter that is a flat outline pulled out of its own plane, with no holes.
fn cut_plane(b: &OpoBody) -> Option<CutPlane> {
    let OpoBody::Extrusion {
        outer,
        holes,
        direction,
    } = b
    else {
        return None;
    };
    if !holes.is_empty() {
        return None;
    }
    let pts = polygon_of(outer)?;
    let n = newell(&pts);
    let size = len(n);
    if size <= SAME {
        return None;
    }
    let normal = n.map(|v| v / size);
    if pts
        .iter()
        .any(|p| dot(sub(*p, pts[0]), normal).abs() > 1e-6)
    {
        return None;
    }
    let along = dot(*direction, normal);
    if along.abs() <= 1e-9 {
        return None;
    }
    Some(CutPlane {
        point: pts[0],
        normal,
        side: along.signum(),
    })
}

/// A planar face through `pts` (metres), its winding turned so that its normal points along `want`.
fn oriented_face(pts: &[[f64; 3]], want: [f64; 3]) -> Option<Body> {
    let mut pts = pts.to_vec();
    if dot(newell(&pts), want) < 0.0 {
        pts.reverse();
    }
    let curve = Curve::polyline(pts.into_iter().map(mm).collect(), true).ok()?;
    Body::planar(&[curve]).ok()
}

/// The solid made from the mitred prism `from` cut by the two cutters in `minus`, as one body in
/// millimetres, or `None` when the parts are not that shape: `from` is one flat straight-edged
/// outline with no holes, pulled along its direction; there are exactly two cutters, each a flat
/// outline pulled out of its plane; each plane crosses every edge of the prism within its length; and
/// the two planes face opposite ways, so one bounds the part from below and the other from above.
#[must_use]
pub fn mitred_prism(from: &OpoBody, minus: &[OpoBody]) -> Option<Body> {
    let OpoBody::Extrusion {
        outer,
        holes,
        direction,
    } = from
    else {
        return None;
    };
    if !holes.is_empty() || minus.len() != 2 {
        return None;
    }
    let pts = polygon_of(outer)?;
    let d = *direction;
    let planes = [cut_plane(&minus[0])?, cut_plane(&minus[1])?];
    // Along the prism t runs from 0 at its foot to 1 at its head. A plane keeps the part where
    // g(t) = side * (point + t d - origin) . normal is at most zero; t where g is zero is the bound.
    let mut bounds = [Vec::new(), Vec::new()];
    let mut rates = [0.0; 2];
    for (k, plane) in planes.iter().enumerate() {
        let rate = plane.side * dot(d, plane.normal);
        if rate.abs() <= 1e-12 {
            return None;
        }
        rates[k] = rate;
        for p in &pts {
            let at = plane.side * dot(sub(*p, plane.point), plane.normal);
            let t = -at / rate;
            if !(t > 0.0 && t < 1.0) {
                return None;
            }
            bounds[k].push(t);
        }
    }
    // The plane whose rate is negative bounds the part from below; the other from above.
    let (low, high) = match (rates[0] < 0.0, rates[1] < 0.0) {
        (true, false) => (0, 1),
        (false, true) => (1, 0),
        _ => return None,
    };
    let mut starts: Vec<[f64; 3]> = Vec::with_capacity(pts.len());
    let mut ends: Vec<[f64; 3]> = Vec::with_capacity(pts.len());
    for (i, p) in pts.iter().enumerate() {
        let (lo, hi) = (bounds[low][i], bounds[high][i]);
        if lo >= hi {
            return None;
        }
        starts.push(std::array::from_fn(|k| p[k] + lo * d[k]));
        ends.push(std::array::from_fn(|k| p[k] + hi * d[k]));
    }
    // Each face is turned to point outward: the start and end faces along the kept side's outward
    // normal of their plane, each side away from the outline's middle.
    let centre = mean(&pts);
    let start_out = planes[low].normal.map(|v| v * planes[low].side);
    let end_out = planes[high].normal.map(|v| v * planes[high].side);
    let mut faces = Vec::with_capacity(pts.len() + 2);
    faces.push(oriented_face(&starts, start_out)?);
    faces.push(oriented_face(&ends, end_out)?);
    let n = pts.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let side = cross(sub(pts[j], pts[i]), d);
        let facing = dot(side, sub(mean(&[pts[i], pts[j]]), centre));
        if facing == 0.0 {
            return None;
        }
        let want = side.map(|v| v * facing.signum());
        faces.push(oriented_face(
            &[starts[i], starts[j], ends[j], ends[i]],
            want,
        )?);
    }
    Body::assembled(&faces).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::{Report, body, body_by_booleans};

    /// A flat square cutter at height `z`, pulled by `pull` along z.
    fn cutter(z: f64, pull: f64) -> OpoBody {
        OpoBody::Extrusion {
            outer: Loop::polygon(&[
                [-5.0, -5.0, z],
                [5.0, -5.0, z],
                [5.0, 5.0, z],
                [-5.0, 5.0, z],
            ]),
            holes: vec![],
            direction: [0.0, 0.0, pull],
        }
    }

    #[test]
    fn a_mitred_prism_is_the_boolean_result_without_one() {
        // A unit square, pulled along a slant of 0.4 across and 2 up: cut at z = 0.5 and z = 1.5.
        let prism = OpoBody::Extrusion {
            outer: Loop::polygon(&[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ]),
            holes: vec![],
            direction: [0.4, 0.0, 2.0],
        };
        let cut = OpoBody::Difference {
            from: Box::new(prism),
            minus: vec![cutter(0.5, -5.0), cutter(1.5, 5.0)],
        };
        let mut fast_report = Report::default();
        let fast = body(&cut, &mut fast_report)
            .expect("builds")
            .expect("not empty");
        let mut slow_report = Report::default();
        let slow = body_by_booleans(&cut, &mut slow_report)
            .expect("builds")
            .expect("not empty");
        assert_eq!(fast_report.mitres, 1, "built without a boolean");
        let fv = fast.volume().expect("volume");
        let sv = slow.volume().expect("volume");
        // The square over a metre of height is a cubic metre; a shear keeps the volume.
        let want = 1e9;
        assert!((fv - want).abs() <= 1e-6 * want, "{fv} vs {want}");
        assert!((fv - sv).abs() <= 1e-6 * want, "{fv} vs boolean {sv}");
        let (flo, fhi) = fast.bounds().expect("bounds");
        let (slo, shi) = slow.bounds().expect("bounds");
        for k in 0..3 {
            assert!(
                (flo[k] - slo[k]).abs() <= 1e-3,
                "low {k}: {flo:?} vs {slo:?}"
            );
            assert!(
                (fhi[k] - shi[k]).abs() <= 1e-3,
                "high {k}: {fhi:?} vs {shi:?}"
            );
        }
    }
}
