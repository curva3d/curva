//! OPO's exact geometry (OPO decision 0029) turned into Curva's: NURBS curves one to one,
//! extrusions through Curva's kernel, unions and differences as kernel booleans, and plan areas as
//! closed loops for hatching. OPO works in metres, Curva in millimetres.

use curva_kernel::{Body, Combine, Curve, KernelError};
use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};
use opo_engine::{Body as OpoBody, Loop, NurbsCurve, Profile};

/// Millimetres per metre.
pub const MM: f64 = 1000.0;

/// Points taken along each curved edge when a plan area is worked out for hatching. The 3D stays
/// exact; only the hatch outline of a curved layer is made of short straight pieces.
pub const CURVE_SAMPLES: u32 = 32;

fn mm(p: [f64; 3]) -> [f64; 3] {
    [p[0] * MM, p[1] * MM, p[2] * MM]
}

/// One OPO curve as a Curva NURBS curve, exactly: same degree, knots, control points (in
/// millimetres) and weights.
pub fn curve(c: &NurbsCurve) -> Result<Curve, KernelError> {
    let weights = if c.weights.iter().all(|w| (*w - 1.0).abs() < 1e-15) {
        Vec::new()
    } else {
        c.weights.clone()
    };
    Curve::nurbs(
        c.degree,
        c.knots.clone(),
        c.points.iter().copied().map(mm).collect(),
        weights,
    )
}

/// A closed loop of OPO curves as one closed Curva curve.
pub fn loop_curve(l: &Loop) -> Result<Curve, KernelError> {
    let mut parts = l.0.iter().map(curve).collect::<Result<Vec<_>, _>>()?;
    if parts.len() == 1 {
        return Ok(parts.remove(0));
    }
    Curve::compound(parts)
}

/// What building one OPO solid did.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Report {
    /// Extrusions made.
    pub extrusions: usize,
    /// Booleans run.
    pub booleans: usize,
    /// Cuts the kernel could not make; the solid is kept uncut there.
    pub failed: Vec<String>,
    /// Walls made as one elevation outline extruded across the thickness, with no boolean.
    pub straight_cuts: usize,
    /// Objects taken from copies built before instead of built again.
    pub reused: usize,
}

/// An OPO solid as a Curva solid, in millimetres. `None` when nothing is left (a cut removed it
/// all). A cut the kernel fails on is skipped and listed in `report`, so one bad opening does not
/// lose the wall.
fn body_with(
    b: &OpoBody,
    report: &mut Report,
    straight: bool,
) -> Result<Option<Body>, KernelError> {
    match b {
        OpoBody::Extrusion {
            outer,
            holes,
            direction,
        } => {
            if straight && let Some(solid) = straight_faces(b, &[]) {
                report.straight_cuts += 1;
                return Ok(Some(solid));
            }
            let mut curves = vec![loop_curve(outer)?];
            for h in holes {
                curves.push(loop_curve(h)?);
            }
            let len = direction.iter().map(|d| d * d).sum::<f64>().sqrt();
            if len <= 0.0 {
                return Ok(None);
            }
            let dir = direction.map(|d| d / len);
            report.extrusions += 1;
            Body::extruded(&curves, dir, len * MM, true).map(Some)
        }
        OpoBody::Union { of } => {
            let mut acc: Option<Body> = None;
            for part in of {
                let Some(next) = body_with(part, report, straight)? else {
                    continue;
                };
                acc = Some(match acc {
                    None => next,
                    Some(a) => {
                        report.booleans += 1;
                        match a.combined(&next, Combine::Union)? {
                            Some(joined) => joined,
                            None => next,
                        }
                    }
                });
            }
            Ok(acc)
        }
        OpoBody::Difference { from, minus } => {
            if straight && let Some(solid) = straight_faces(from, minus) {
                report.straight_cuts += 1;
                return Ok(Some(solid));
            }
            let Some(mut acc) = body_with(from, report, straight)? else {
                return Ok(None);
            };
            for part in minus {
                let Some(cut) = body_with(part, report, straight)? else {
                    continue;
                };
                report.booleans += 1;
                match acc.combined(&cut, Combine::Difference) {
                    Ok(Some(left)) => acc = left,
                    Ok(None) => return Ok(None),
                    Err(e) => report.failed.push(e.to_string()),
                }
            }
            Ok(Some(acc))
        }
    }
}

/// The corners of a loop in millimetres: a straight edge's ends, or samples along a curved one.
fn ring(l: &Loop) -> LineString<f64> {
    let mut pts = Vec::new();
    for c in &l.0 {
        if c.degree == 1 {
            pts.extend(c.points.iter().map(|p| Coord {
                x: p[0] * MM,
                y: p[1] * MM,
            }));
        } else {
            for i in 0..=CURVE_SAMPLES {
                let p = c.point_at(f64::from(i) / f64::from(CURVE_SAMPLES));
                pts.push(Coord {
                    x: p[0] * MM,
                    y: p[1] * MM,
                });
            }
        }
    }
    LineString::new(pts)
}

/// An OPO plan area (a tree of areas, unions and differences) worked out as polygons, in
/// millimetres.
pub fn area(p: &Profile) -> MultiPolygon<f64> {
    match p {
        Profile::Area { outer, holes } => MultiPolygon(vec![Polygon::new(
            ring(outer),
            holes.iter().map(ring).collect(),
        )]),
        Profile::Union { of } => of
            .iter()
            .map(area)
            .fold(MultiPolygon(Vec::new()), |a, b| a.union(&b)),
        Profile::Difference { from, minus } => minus
            .iter()
            .map(area)
            .fold(area(from), |a, b| a.difference(&b)),
    }
}

/// An OPO plan area as closed Curva polylines at z = 0, outer edges and holes alike, ready for a
/// hatch (which fills even-odd).
pub fn hatch_loops(p: &Profile) -> Vec<Curve> {
    let mut out = Vec::new();
    for poly in &area(p).0 {
        for ls in std::iter::once(poly.exterior()).chain(poly.interiors()) {
            let mut pts: Vec<[f64; 3]> = ls.coords().map(|c| [c.x, c.y, 0.0]).collect();
            if pts.len() > 1 && pts.first() == pts.last() {
                pts.pop();
            }
            if pts.len() >= 3
                && let Ok(c) = Curve::polyline(pts, true)
            {
                out.push(c);
            }
        }
    }
    out
}

/// An OPO solid as a Curva solid, in millimetres. A straight wall whose openings are cut through
/// its thickness is built as one elevation outline (its length by its height, the openings as
/// notches and holes) extruded across the thickness: one solid, no boolean. Anything else is cut
/// by booleans, as [`body_by_booleans`] does.
pub fn body(b: &OpoBody, report: &mut Report) -> Result<Option<Body>, KernelError> {
    body_with(b, report, true)
}

/// As [`body`], with every cut made by booleans: the path the straight walls are checked against.
pub fn body_by_booleans(b: &OpoBody, report: &mut Report) -> Result<Option<Body>, KernelError> {
    body_with(b, report, false)
}

/// The tolerance for comparing corners, in metres: a micrometre, a thousandth of the sewing
/// tolerance; the footprints of mitred walls carry noise of about 10 nanometres.
const SAME: f64 = 1e-6;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn len(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = len(a);
    [a[0] / n, a[1] / n, a[2] / n]
}

/// The ground-plane cross product of two vectors.
fn cross2(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// The two ends of an interval, smaller first.
fn ordered(a: f64, b: f64) -> (f64, f64) {
    (a.min(b), a.max(b))
}

/// The four corners of a flat closed loop of four straight edges, in order.
fn quad_corners(l: &Loop) -> Option<[[f64; 3]; 4]> {
    if l.0.len() != 4 || l.0.iter().any(|c| c.degree != 1 || c.points.len() != 2) {
        return None;
    }
    let mut corners = [[0.0; 3]; 4];
    for (i, c) in l.0.iter().enumerate() {
        corners[i] = c.points[0];
        let next = l.0[(i + 1) % 4].points[0];
        if len(sub(c.points[1], next)) > SAME {
            return None;
        }
    }
    Some(corners)
}

/// A rectangle, as a polygon in the plane coordinates `(a, b)`.
fn rect(a0: f64, a1: f64, b0: f64, b1: f64) -> Polygon<f64> {
    Polygon::new(
        LineString::from(vec![(a0, b0), (a1, b0), (a1, b1), (a0, b1), (a0, b0)]),
        vec![],
    )
}

/// A closed ring of a plane region, as a closed Curva polyline in millimetres: its plane
/// coordinates mapped to points by `at`.
fn ring_curve(ring: &LineString<f64>, at: &dyn Fn(f64, f64) -> [f64; 3]) -> Option<Curve> {
    let mut pts: Vec<[f64; 3]> = ring.coords().map(|c| mm(at(c.x, c.y))).collect();
    pts.pop();
    Curve::polyline(pts, true).ok()
}

/// A flat face of a plane region with its holes, as a Curva body.
fn plane_face(poly: &Polygon<f64>, at: &dyn Fn(f64, f64) -> [f64; 3]) -> Option<Body> {
    let mut curves = vec![ring_curve(poly.exterior(), at)?];
    for hole in poly.interiors() {
        curves.push(ring_curve(hole, at)?);
    }
    Body::planar(&curves).ok()
}

/// A flat quadrilateral face, in millimetres from metres.
fn quad_face(corners: [[f64; 3]; 4]) -> Option<Body> {
    let pts = corners.iter().map(|c| mm(*c)).collect();
    let curve = Curve::polyline(pts, true).ok()?;
    Body::planar(&[curve]).ok()
}

/// One opening cut through a straight wall's thickness: from `u0` to `u1` along the wall, and
/// from `z0` to `z1` above the ground, in metres.
struct Opening {
    u0: f64,
    u1: f64,
    z0: f64,
    z1: f64,
}

/// The corners of a flat closed loop of straight edges, in order, if they meet end to end.
fn outline_points(l: &Loop) -> Option<Vec<[f64; 3]>> {
    let m = l.0.len();
    if m < 4 || l.0.iter().any(|c| c.degree != 1 || c.points.len() != 2) {
        return None;
    }
    let mut pts = Vec::with_capacity(m);
    for k in 0..m {
        pts.push(l.0[k].points[0]);
        let next = l.0[(k + 1) % m].points[0];
        if len(sub(l.0[k].points[1], next)) > SAME {
            return None;
        }
    }
    Some(pts)
}

/// A straight wall as its faces, sewn into one solid with no boolean. The wall stands on the
/// ground, with two parallel long sides; its ends are whatever edges join the long sides (one
/// mitre, two, or a clipped corner), and each of them is a vertical face. Its openings are
/// rectangles running right through its thickness. Every face is flat: the two long sides with
/// their openings cut out, each end edge, the top, the bottom with the door gaps, and the reveals
/// and sills of the openings. `None` for anything else, which the booleans cut.
fn straight_faces(from: &OpoBody, minus: &[OpoBody]) -> Option<Body> {
    let OpoBody::Extrusion {
        outer,
        holes,
        direction,
    } = from
    else {
        return None;
    };
    if !holes.is_empty()
        || direction[0].abs() > SAME
        || direction[1].abs() > SAME
        || direction[2] <= 0.0
    {
        return None;
    }
    let pts = outline_points(outer)?;
    let m = pts.len();
    let zb = pts[0][2];
    if pts.iter().any(|c| (c[2] - zb).abs() > SAME) {
        return None;
    }
    let height = direction[2];
    let edge = |k: usize| sub(pts[(k + 1) % m], pts[k]);
    // The long sides: the pair of parallel edges, not neighbours, with the greater total length.
    let mut sides: Option<(usize, usize)> = None;
    let mut best = -1.0;
    for i in 0..m {
        for j in (i + 2)..m {
            if (i == 0 && j == m - 1)
                || cross2(edge(i), edge(j)).abs() > 1e-6 * len(edge(i)) * len(edge(j))
            {
                continue;
            }
            let total = len(edge(i)) + len(edge(j));
            if total > best {
                best = total;
                sides = Some((i, j));
            }
        }
    }
    let (i, j) = sides?;
    // The wall's frame: `u` along the long sides, `n` across them.
    let u_dir = unit(edge(i));
    let n_dir = [-u_dir[1], u_dir[0], 0.0];
    let o = pts[0];
    let u_of = |q: [f64; 3]| dot(sub(q, o), u_dir);
    let n_of = |q: [f64; 3]| dot(sub(q, o), n_dir);
    let (na, nb) = (n_of(pts[i]), n_of(pts[j]));
    if (n_of(pts[(i + 1) % m]) - na).abs() > SAME
        || (n_of(pts[(j + 1) % m]) - nb).abs() > SAME
        || (na - nb).abs() <= SAME
    {
        return None;
    }
    let side_a = ordered(u_of(pts[i]), u_of(pts[(i + 1) % m]));
    let side_b = ordered(u_of(pts[j]), u_of(pts[(j + 1) % m]));
    let (n_lo, n_hi) = ordered(na, nb);
    let at = |u: f64, n: f64, z: f64| {
        [
            o[0] + u * u_dir[0] + n * n_dir[0],
            o[1] + u * u_dir[1] + n * n_dir[1],
            zb + z,
        ]
    };
    // The end chains, each from one long side's end to the other's: their edges are the ends.
    let chain = |from: usize, to: usize| {
        let mut v = vec![from];
        let mut k = from;
        while k != to {
            k = (k + 1) % m;
            v.push(k);
        }
        v
    };
    let ends: Vec<Vec<usize>> = vec![chain((i + 1) % m, j), chain((j + 1) % m, i)];

    let mut openings: Vec<Opening> = Vec::new();
    for part in minus {
        let OpoBody::Extrusion {
            outer,
            holes,
            direction,
        } = part
        else {
            return None;
        };
        if !holes.is_empty() {
            return None;
        }
        let q = quad_corners(outer)?;
        // The cutter runs across the wall, and covers the thickness.
        if dot(*direction, n_dir).abs() < len(*direction) * (1.0 - 1e-9) {
            return None;
        }
        let ns: Vec<f64> = q.iter().map(|c| n_of(*c)).collect();
        if ns.iter().any(|v| (v - ns[0]).abs() > SAME) {
            return None;
        }
        let (lo, hi) = ordered(ns[0], ns[0] + dot(*direction, n_dir));
        if lo > n_lo + SAME || hi < n_hi - SAME {
            return None;
        }
        let us: Vec<f64> = q.iter().map(|c| u_of(*c)).collect();
        let zs: Vec<f64> = q.iter().map(|c| c[2] - zb).collect();
        let fold = |v: &[f64]| {
            v.iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                    (lo.min(*x), hi.max(*x))
                })
        };
        let ((u0, u1), (z0, z1)) = (fold(&us), fold(&zs));
        // A rectangle: each of its four corners is at one of the four combinations.
        let rectangle = [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]
            .iter()
            .all(|(a, b)| {
                us.iter()
                    .zip(&zs)
                    .any(|(u, z)| (u - a).abs() <= SAME && (z - b).abs() <= SAME)
            });
        if !rectangle
            || u0 < side_a.0.max(side_b.0) - SAME
            || u1 > side_a.1.min(side_b.1) + SAME
            || z0 < -SAME
            || z1 > height - SAME
            || z1 - z0 <= SAME
        {
            return None;
        }
        openings.push(Opening { u0, u1, z0, z1 });
    }

    let mut faces: Vec<Body> = Vec::new();
    // The long sides, each with its openings cut out.
    for (n, (lo, hi)) in [(na, side_a), (nb, side_b)] {
        let mut region = MultiPolygon(vec![rect(lo, hi, 0.0, height)]);
        for opening in &openings {
            let cut = rect(opening.u0, opening.u1, opening.z0, opening.z1);
            region = region.difference(&MultiPolygon(vec![cut]));
        }
        if region.0.len() != 1 {
            return None;
        }
        faces.push(plane_face(&region.0[0], &|u, z| at(u, n, z))?);
    }
    // The ends: each edge of the end chains is a vertical face.
    for chain in &ends {
        for w in chain.windows(2) {
            let (a, b) = (pts[w[0]], pts[w[1]]);
            let (ua, na_, ub, nb_) = (u_of(a), n_of(a), u_of(b), n_of(b));
            faces.push(quad_face([
                at(ua, na_, 0.0),
                at(ua, na_, height),
                at(ub, nb_, height),
                at(ub, nb_, 0.0),
            ])?);
        }
    }
    // The bottom, with the door gaps, and the top: the whole outline in plan.
    let mut ring: Vec<(f64, f64)> = pts.iter().map(|p| (u_of(*p), n_of(*p))).collect();
    ring.push(ring[0]);
    let outline = Polygon::new(LineString::from(ring), vec![]);
    let mut floor = MultiPolygon(vec![outline.clone()]);
    for opening in openings.iter().filter(|o| o.z0 <= SAME) {
        let gap = rect(opening.u0, opening.u1, n_lo - 1.0, n_hi + 1.0);
        floor = floor.difference(&MultiPolygon(vec![gap]));
    }
    // A door gap splits the floor into pieces: one face each.
    for piece in &floor.0 {
        faces.push(plane_face(piece, &|u, n| at(u, n, 0.0))?);
    }
    faces.push(plane_face(&outline, &|u, n| at(u, n, height))?);
    // The reveals on each side of an opening, its head, and its sill when it does not reach the
    // ground.
    for opening in &openings {
        for u in [opening.u0, opening.u1] {
            let reveal = rect(n_lo, n_hi, opening.z0, opening.z1);
            faces.push(plane_face(&reveal, &|n, z| at(u, n, z))?);
        }
        let across = rect(opening.u0, opening.u1, n_lo, n_hi);
        faces.push(plane_face(&across, &|u, n| at(u, n, opening.z1))?);
        if opening.z0 > SAME {
            faces.push(plane_face(&across, &|u, n| at(u, n, opening.z0))?);
        }
    }
    let solid = Body::assembled(&faces).ok()?;
    solid.is_solid().then_some(solid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        Loop::polygon(&[[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]])
    }

    fn block(x0: f64, y0: f64, x1: f64, y1: f64, h: f64) -> OpoBody {
        OpoBody::Extrusion {
            outer: rect(x0, y0, x1, y1),
            holes: vec![],
            direction: [0.0, 0.0, h],
        }
    }

    fn volume(b: &OpoBody) -> (f64, Report) {
        let mut r = Report::default();
        let v = body(b, &mut r)
            .expect("builds")
            .expect("not empty")
            .volume()
            .expect("volume");
        (v, r)
    }

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b}");
    }

    #[test]
    fn a_line_keeps_its_length_in_millimetres() {
        let c = curve(&NurbsCurve::line([0.0, 0.0, 0.0], [3.0, 4.0, 0.0])).expect("curve");
        close(c.length().expect("length"), 5000.0, 1e-9);
    }

    #[test]
    fn a_circle_stays_exact() {
        // Rational arcs carried over unchanged: every point lies on the circle to rounding.
        let c = loop_curve(&Loop::circle([0.0, 0.0], 0.5, 0.0)).expect("circle");
        let pts = c.sample().expect("points");
        assert!(pts.len() > 8);
        for p in pts {
            close(p[0].hypot(p[1]), 500.0, 1e-9);
        }
        // The kernel measures length numerically, to its own accuracy.
        close(c.length().expect("length"), 2.0 * PI * 500.0, 1e-3);
    }

    #[test]
    fn an_extrusion_with_a_hole() {
        let b = OpoBody::Extrusion {
            outer: rect(0.0, 0.0, 2.0, 1.0),
            holes: vec![rect(0.5, 0.25, 1.0, 0.75)],
            direction: [0.0, 0.0, 3.0],
        };
        let (v, r) = volume(&b);
        close(v, (2.0 - 0.25) * 3.0 * 1e9, 1e3);
        assert_eq!(r.extrusions, 1);
    }

    #[test]
    fn a_round_extrusion_is_a_true_cylinder() {
        let b = OpoBody::Extrusion {
            outer: Loop::circle([0.0, 0.0], 0.1, 0.0),
            holes: vec![],
            direction: [0.0, 0.0, 1.0],
        };
        close(volume(&b).0, PI * 0.01 * 1e9, 1e3);
    }

    #[test]
    fn a_wall_with_a_door_opening_cut() {
        // 5 m × 0.2 m × 2.7 m wall, a 0.9 m × 2.1 m opening right through it.
        let wall = OpoBody::Difference {
            from: Box::new(block(0.0, 0.0, 5.0, 0.2, 2.7)),
            minus: vec![block(2.0, -0.1, 2.9, 0.3, 2.1)],
        };
        let (v, r) = volume(&wall);
        close(v, (5.0 * 0.2 * 2.7 - 0.9 * 0.2 * 2.1) * 1e9, 1e4);
        assert_eq!(r.booleans, 1);
        assert!(r.failed.is_empty());
    }

    #[test]
    fn a_union_of_overlapping_blocks() {
        let u = OpoBody::Union {
            of: vec![
                block(0.0, 0.0, 2.0, 1.0, 1.0),
                block(1.0, 0.0, 3.0, 1.0, 1.0),
            ],
        };
        close(volume(&u).0, 3.0 * 1e9, 1e4);
    }

    #[test]
    fn cutting_everything_away_leaves_nothing() {
        let d = OpoBody::Difference {
            from: Box::new(block(0.0, 0.0, 1.0, 1.0, 1.0)),
            minus: vec![OpoBody::Extrusion {
                outer: rect(-1.0, -1.0, 2.0, 2.0),
                holes: vec![],
                direction: [0.0, 0.0, 3.0],
            }],
        };
        let mut r = Report::default();
        assert!(body(&d, &mut r).expect("builds").is_none());
    }

    #[test]
    fn a_layer_area_with_the_opening_cut_out() {
        // A 5 m layer band, 0.1 m thick, with a door's 0.9 m footprint taken out: two pieces.
        let band = Profile::Difference {
            from: Box::new(Profile::Area {
                outer: rect(0.0, 0.0, 5.0, 0.1),
                holes: vec![],
            }),
            minus: vec![Profile::Area {
                outer: rect(2.0, -0.05, 2.9, 0.15),
                holes: vec![],
            }],
        };
        let loops = hatch_loops(&band);
        assert_eq!(loops.len(), 2);
        let total: f64 = loops.iter().map(|c| c.length().expect("length")).sum();
        close(total, 2.0 * (2000.0 + 100.0) + 2.0 * (2100.0 + 100.0), 1e-6);
    }
}
