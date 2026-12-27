//! A straight extrusion cut at one or both ends by the planes of cutter extrusions, built as one
//! solid with no boolean. OPO draws a round rail's mitred ends this way (a flat outline pulled along
//! the rail, and a cutter pulled from each end plane), and a post's cut top the same way with one
//! cutter. Each outline point is moved along the extrusion onto each cut plane, and the faces are
//! sewn together. Anything that is not that shape gives `None`, and the boolean stays.

use crate::convert::MM;
use curva_kernel::{Body, Curve};
use opo_engine::{Body as OpoBody, Loop};

/// The tolerance for comparing corners, in metres (see `convert`).
pub(crate) const SAME: f64 = 1e-6;

pub(crate) fn mm(p: [f64; 3]) -> [f64; 3] {
    [p[0] * MM, p[1] * MM, p[2] * MM]
}

pub(crate) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn len(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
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

/// Whether every point lies on the plane through `origin` with `normal` (unit), within a micrometre.
fn on_plane(pts: &[[f64; 3]], origin: [f64; 3], normal: [f64; 3]) -> bool {
    pts.iter()
        .all(|p| dot(sub(*p, origin), normal).abs() <= 1e-6)
}

/// A plane a cutter cuts with: a point on it, its unit normal, and the side its cutter extends to
/// (`+1` or `-1` along the normal). The part is kept on the other side.
struct CutPlane {
    point: [f64; 3],
    normal: [f64; 3],
    side: f64,
    /// The cutter's own outline, in metres, which bounds the cut where the plane is crossed.
    outline: Vec<[f64; 3]>,
}

/// Whether `p` (on the plane) lies inside the cutter's outline: on the inner side of every edge,
/// within a micrometre. A point inside that kernel is inside the outline, so no false yes.
fn inside(plane: &CutPlane, p: [f64; 3]) -> bool {
    let n = plane.outline.len();
    (0..n).all(|j| {
        let a = plane.outline[j];
        let edge = sub(plane.outline[(j + 1) % n], a);
        dot(cross(edge, sub(p, a)), plane.normal) / len(edge) >= -1e-6
    })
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
    if !on_plane(&pts, pts[0], normal) {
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
        outline: pts,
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

/// The solid made from the prism `from` cut by the cutters in `minus`, as one body in millimetres,
/// or `None` when the parts are not that shape. `from` is one flat straight-edged outline with no
/// holes, pulled along its direction. Each cutter is a flat outline pulled out of its plane, and
/// each plane crosses every edge of the prism within its length. Of the cutters, one may bound the
/// part from below and one from above; the end the cutters leave open is the prism's own foot or
/// head, which must then be flat. Two cutters must face opposite ways; one cutter may face either.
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
    if !holes.is_empty() || !(1..=2).contains(&minus.len()) {
        return None;
    }
    let pts = polygon_of(outer)?;
    let d = *direction;
    let planes: Vec<CutPlane> = minus.iter().map(cut_plane).collect::<Option<_>>()?;
    let (bounds, low, high) = plane_bounds(&pts, d, &planes)?;
    if planes.len() == 2 && (low.is_none() || high.is_none()) {
        return None;
    }
    // The outline's own normal, for an open end at its foot or head.
    let outline_normal = newell(&pts);
    let facing = dot(outline_normal, d);
    let open_end = low.is_none() || high.is_none();
    let open_end_flat = facing.abs() > 1e-12
        && on_plane(
            &pts,
            pts[0],
            outline_normal.map(|v| v / len(outline_normal)),
        );
    if open_end && !open_end_flat {
        return None;
    }
    let unit_normal = outline_normal.map(|v| v / len(outline_normal));
    let outward_low = match low {
        Some(k) => planes[k].normal.map(|v| v * planes[k].side),
        None => unit_normal.map(|v| -v * facing.signum()),
    };
    let outward_high = match high {
        Some(k) => planes[k].normal.map(|v| v * planes[k].side),
        None => unit_normal.map(|v| v * facing.signum()),
    };
    let mut starts: Vec<[f64; 3]> = Vec::with_capacity(pts.len());
    let mut ends: Vec<[f64; 3]> = Vec::with_capacity(pts.len());
    for (i, p) in pts.iter().enumerate() {
        let lo = low.map_or(0.0, |k| bounds[k][i]);
        let hi = high.map_or(1.0, |k| bounds[k][i]);
        if lo >= hi {
            return None;
        }
        starts.push(std::array::from_fn(|k| p[k] + lo * d[k]));
        ends.push(std::array::from_fn(|k| p[k] + hi * d[k]));
    }
    build_faces(&pts, d, &starts, &ends, outward_low, outward_high)
}

/// Where each cutter bounds the prism along it: for each cutter, the `t` of each outline point
/// (0 at the foot, 1 at the head), and the cutters that bound it from below and from above.
#[allow(clippy::type_complexity)]
fn plane_bounds(
    pts: &[[f64; 3]],
    d: [f64; 3],
    planes: &[CutPlane],
) -> Option<(Vec<Vec<f64>>, Option<usize>, Option<usize>)> {
    // Along the prism t runs from 0 at its foot to 1 at its head. A plane keeps the part where
    // g(t) = side * (point + t d - origin) . normal is at most zero, so the part is bounded by the t
    // where g is zero: from below when the rate is negative, from above when it is positive.
    let mut bounds: Vec<Vec<f64>> = Vec::with_capacity(planes.len());
    let mut low: Option<usize> = None;
    let mut high: Option<usize> = None;
    for (k, plane) in planes.iter().enumerate() {
        let rate = plane.side * dot(d, plane.normal);
        if rate.abs() <= 1e-12 {
            return None;
        }
        let mut at_each = Vec::with_capacity(pts.len());
        for p in pts {
            let at = plane.side * dot(sub(*p, plane.point), plane.normal);
            let t = -at / rate;
            if !(t > 0.0 && t < 1.0) {
                return None;
            }
            let cut: [f64; 3] = std::array::from_fn(|k| p[k] + t * d[k]);
            if !inside(plane, cut) {
                return None;
            }
            at_each.push(t);
        }
        bounds.push(at_each);
        let slot = if rate < 0.0 { &mut low } else { &mut high };
        if slot.replace(k).is_some() {
            return None;
        }
    }
    Some((bounds, low, high))
}

/// The faces of the cut prism: its two ends, then each side turned to point away from the
/// outline's middle.
fn build_faces(
    pts: &[[f64; 3]],
    d: [f64; 3],
    starts: &[[f64; 3]],
    ends: &[[f64; 3]],
    outward_low: [f64; 3],
    outward_high: [f64; 3],
) -> Option<Body> {
    // Each face is turned to point outward: the ends along the kept side's outward normal, each side
    // away from the outline's middle.
    let centre = mean(pts);
    let mut faces = Vec::with_capacity(pts.len() + 2);
    faces.push(oriented_face(starts, outward_low)?);
    faces.push(oriented_face(ends, outward_high)?);
    let n = pts.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let side = cross(sub(pts[j], pts[i]), d);
        let outward = dot(side, sub(mean(&[pts[i], pts[j]]), centre));
        if outward == 0.0 {
            return None;
        }
        let want = side.map(|v| v * outward.signum());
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

    /// Builds `cut` both ways and checks the mitred build made no boolean and matches the boolean.
    fn same_as_the_boolean(cut: &OpoBody, want: f64) {
        let mut fast_report = Report::default();
        let fast = body(cut, &mut fast_report)
            .expect("builds")
            .expect("not empty");
        let mut slow_report = Report::default();
        let slow = body_by_booleans(cut, &mut slow_report)
            .expect("builds")
            .expect("not empty");
        assert_eq!(fast_report.mitres, 1, "built without a boolean");
        let fv = fast.volume().expect("volume");
        let sv = slow.volume().expect("volume");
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
        // The square over a metre of height is a cubic metre; a shear keeps the volume.
        same_as_the_boolean(&cut, 1e9);
    }

    #[test]
    fn a_cutter_too_small_for_the_prism_is_left_to_the_boolean() {
        // The same post, cut by a quarter-size cutter: the cut does not cover the post's top, so
        // the mitred build must refuse and the boolean makes the cut.
        let post = OpoBody::Extrusion {
            outer: Loop::polygon(&[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ]),
            holes: vec![],
            direction: [0.0, 0.0, 2.0],
        };
        let small = OpoBody::Extrusion {
            outer: Loop::polygon(&[
                [0.25, 0.25, 1.0],
                [0.75, 0.25, 1.0],
                [0.75, 0.75, 1.0],
                [0.25, 0.75, 1.0],
            ]),
            holes: vec![],
            direction: [0.0, 0.0, 5.0],
        };
        let cut = OpoBody::Difference {
            from: Box::new(post),
            minus: vec![small],
        };
        let mut report = Report::default();
        body(&cut, &mut report).expect("builds");
        assert_eq!(report.mitres, 0, "the boolean makes this cut");
    }

    #[test]
    fn a_post_cut_by_one_plane_keeps_its_foot() {
        // A unit upright box cut at z = 1: the top above is removed and the foot is the prism's own.
        let post = OpoBody::Extrusion {
            outer: Loop::polygon(&[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ]),
            holes: vec![],
            direction: [0.0, 0.0, 2.0],
        };
        let cut = OpoBody::Difference {
            from: Box::new(post),
            minus: vec![cutter(1.0, 5.0)],
        };
        same_as_the_boolean(&cut, 1e9);
    }
}
