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
            // A plain straight wall (no holes) is the kernel's extrusion of its outline: the same
            // solid as its faces sewn (see the tests), with nothing to sew. Falls back to the faces.
            if straight && holes.is_empty() && let Some(solid) = plain_extrusion(b) {
                report.straight_cuts += 1;
                return Ok(Some(solid));
            }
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
            let started = crate::timing::start();
            let solid = Body::extruded(&curves, dir, len * MM, true);
            crate::timing::add(crate::timing::Phase::Extrude, started);
            solid.map(Some)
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
                        let started = crate::timing::start();
                        let joined = a.combined(&next, Combine::Union);
                        crate::timing::add(crate::timing::Phase::Boolean, started);
                        match joined? {
                            Some(joined) => joined,
                            None => next,
                        }
                    }
                });
            }
            Ok(acc)
        }
        OpoBody::Difference { from, minus } => {
            if straight
                && let Some(solid) = elevation_extrusion(from, minus).or_else(|| straight_faces(from, minus))
            {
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
                let started = crate::timing::start();
                let cut_done = acc.combined(&cut, Combine::Difference);
                crate::timing::add(crate::timing::Phase::Boolean, started);
                match cut_done {
                    Ok(Some(left)) => acc = left,
                    Ok(None) => return Ok(None),
                    Err(e) => report.failed.push(e.to_string()),
                }
            }
            Ok(Some(acc))
        }
    }
}

/// A straight wall with square ends and rectangular openings through its thickness, as one
/// solid: its elevation (length by height, the openings on the ground as notches and the others
/// as holes) extruded across the thickness. No sewing, no booleans; the reveals are the holes'
/// sides. `None` for mitred ends, openings that reach the top or the ends, or overlaps: the faces
/// path takes those.
fn elevation_extrusion(from: &OpoBody, minus: &[OpoBody]) -> Option<Body> {
    let (pts, zb, height) = straight_outline(from)?;
    let (i, j) = long_sides(&pts)?;
    let m = pts.len();
    let u_dir = unit(sub(pts[(i + 1) % m], pts[i]));
    let frame = Frame {
        o: pts[0],
        zb,
        height,
        u_dir,
        n_dir: [-u_dir[1], u_dir[0], 0.0],
    };
    let (na, nb) = (frame.n_of(pts[i]), frame.n_of(pts[j]));
    if (frame.n_of(pts[(i + 1) % m]) - na).abs() > SAME
        || (frame.n_of(pts[(j + 1) % m]) - nb).abs() > SAME
        || (na - nb).abs() <= SAME
    {
        return None;
    }
    let side_a = ordered(frame.u_of(pts[i]), frame.u_of(pts[(i + 1) % m]));
    let side_b = ordered(frame.u_of(pts[j]), frame.u_of(pts[(j + 1) % m]));
    // Square ends: both long sides run between the same two ends.
    if (side_a.0 - side_b.0).abs() > SAME || (side_a.1 - side_b.1).abs() > SAME {
        return None;
    }
    let (n_lo, n_hi) = ordered(na, nb);
    let openings = openings(minus, &frame, (n_lo, n_hi), (side_a, side_b))?;
    let (ua, ub) = side_a;
    let mut notches: Vec<&Opening> = Vec::new();
    let mut holes: Vec<&Opening> = Vec::new();
    for o in &openings {
        if o.z1 >= height - SAME || o.u0 <= ua + SAME || o.u1 >= ub - SAME {
            return None;
        }
        if o.z0 <= SAME { notches.push(o) } else { holes.push(o) }
    }
    notches.sort_by(|a, b| a.u0.total_cmp(&b.u0));
    // No two openings share any area.
    for (k, a) in openings.iter().enumerate() {
        for b in &openings[k + 1..] {
            if a.u0 < b.u1 - SAME && b.u0 < a.u1 - SAME && a.z0 < b.z1 - SAME && b.z0 < a.z1 - SAME {
                return None;
            }
        }
    }
    let at = |u: f64, z: f64| frame.at(u, n_lo, z);
    let mut outer = vec![at(ua, 0.0)];
    for o in &notches {
        outer.extend([at(o.u0, 0.0), at(o.u0, o.z1), at(o.u1, o.z1), at(o.u1, 0.0)]);
    }
    outer.extend([at(ub, 0.0), at(ub, height), at(ua, height)]);
    let mut curves = vec![loop_curve(&Loop::polygon(&outer)).ok()?];
    for o in &holes {
        let rect = [at(o.u0, o.z0), at(o.u1, o.z0), at(o.u1, o.z1), at(o.u0, o.z1)];
        curves.push(loop_curve(&Loop::polygon(&rect)).ok()?);
    }
    let solid = Body::extruded(&curves, frame.n_dir, (n_hi - n_lo) * MM, true).ok()?;
    solid.is_solid().then_some(solid)
}

/// A plain straight wall's outline extruded by the kernel, as one solid. `None` when the outline
/// is not a plain straight one or the kernel does not close it into a solid.
fn plain_extrusion(b: &OpoBody) -> Option<Body> {
    let OpoBody::Extrusion { outer, direction, .. } = b else {
        return None;
    };
    straight_outline(b)?;
    let len = direction.iter().map(|d| d * d).sum::<f64>().sqrt();
    if len <= 0.0 {
        return None;
    }
    let dir = direction.map(|d| d / len);
    let curve = loop_curve(outer).ok()?;
    let started = crate::timing::start();
    let solid = Body::extruded(&[curve], dir, len * MM, true).ok()?;
    crate::timing::add(crate::timing::Phase::Extrude, started);
    solid.is_solid().then_some(solid)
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
    tidied_body(b, report, true)
}

/// As [`body`], with every cut made by booleans: the path the straight walls are checked against.
pub fn body_by_booleans(b: &OpoBody, report: &mut Report) -> Result<Option<Body>, KernelError> {
    tidied_body(b, report, false)
}

/// A solid from `b` as [`body_with`] makes it, with its hairline edges tidied first.
fn tidied_body(
    b: &OpoBody,
    report: &mut Report,
    straight: bool,
) -> Result<Option<Body>, KernelError> {
    tidied(b).map_or(Ok(None), |b| body_with(&b, report, straight))
}

/// Two points this close, in metres, are one point; an outline this thin compared with its length
/// is flat. OPO's joined outlines carry edges of a few billionths of a millimetre, which the kernel
/// refuses to sew into a solid.
const HAIRLINE: f64 = 1e-7;

/// The loop with its hairline edges and points removed. `None` when what is left has fewer than
/// three points or no area. A loop with a curved edge is returned as it is.
fn tidy(l: &Loop) -> Option<Loop> {
    if !l.0.iter().all(|c| c.degree == 1 && c.points.len() == 2) {
        return Some(l.clone());
    }
    let mut kept: Vec<[f64; 3]> = Vec::new();
    for c in &l.0 {
        let p = c.points[0];
        if kept.last().is_none_or(|q| len(sub(p, *q)) >= HAIRLINE) {
            kept.push(p);
        }
    }
    while kept.len() > 1 && len(sub(kept[kept.len() - 1], kept[0])) < HAIRLINE {
        kept.pop();
    }
    if kept.len() < 3 {
        return None;
    }
    let n = kept.len();
    // The area in 3D, so an upright outline (a door's cutter or lining) keeps its area too.
    let mut area = [0.0_f64; 3];
    for i in 0..n {
        let (a, b) = (sub(kept[i], kept[0]), sub(kept[(i + 1) % n], kept[0]));
        area[0] += a[1] * b[2] - a[2] * b[1];
        area[1] += a[2] * b[0] - a[0] * b[2];
        area[2] += a[0] * b[1] - a[1] * b[0];
    }
    let twice_area = len(area);
    let length: f64 = (0..n).map(|i| len(sub(kept[(i + 1) % n], kept[i]))).sum();
    if twice_area <= HAIRLINE * length {
        return None;
    }
    if kept.len() == l.0.len() {
        Some(l.clone())
    } else {
        Some(Loop::polygon(&kept))
    }
}

/// `b` with the hairline edges of its loops tidied (see [`tidy`]); `None` when nothing is left.
fn tidied(b: &OpoBody) -> Option<OpoBody> {
    match b {
        OpoBody::Extrusion {
            outer,
            holes,
            direction,
        } => Some(OpoBody::Extrusion {
            outer: tidy(outer)?,
            holes: holes.iter().filter_map(tidy).collect(),
            direction: *direction,
        }),
        OpoBody::Union { of } => Some(OpoBody::Union {
            of: of.iter().filter_map(tidied).collect(),
        }),
        OpoBody::Difference { from, minus } => Some(OpoBody::Difference {
            from: Box::new(tidied(from)?),
            minus: minus.iter().filter_map(tidied).collect(),
        }),
    }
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

/// The candidate nearest to `v`, when one is within `SAME`; `None` when none is.
fn exact(v: f64, candidates: &[f64]) -> Option<f64> {
    candidates
        .iter()
        .map(|c| (*c, (c - v).abs()))
        .filter(|(_, d)| *d <= SAME)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c)
}

/// `p` with each corner put back on the exact value it came from: the first coordinate on one
/// of `cu`, the second on one of `cz`. `None` when a corner matches none, or `p` has holes. A
/// boolean difference hands back corners about 1e-9 m off, so its faces would not sew to the
/// others' exact corners.
fn exact_polygon(p: &Polygon<f64>, cu: &[f64], cz: &[f64]) -> Option<Polygon<f64>> {
    if !p.interiors().is_empty() {
        return None;
    }
    let mut ring: Vec<(f64, f64)> = Vec::new();
    for c in p.exterior().coords() {
        let point = (exact(c.x, cu)?, exact(c.y, cz)?);
        if ring.last() != Some(&point) {
            ring.push(point);
        }
    }
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    (ring.len() >= 3).then(|| Polygon::new(LineString::from(ring), vec![]))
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
    let faces_started = crate::timing::start();
    let (pts, zb, height) = straight_outline(from)?;
    let (i, j) = long_sides(&pts)?;
    let m = pts.len();
    // The wall's frame: `u` along the long sides, `n` across them.
    let u_dir = unit(sub(pts[(i + 1) % m], pts[i]));
    let frame = Frame {
        o: pts[0],
        zb,
        height,
        u_dir,
        n_dir: [-u_dir[1], u_dir[0], 0.0],
    };
    let (na, nb) = (frame.n_of(pts[i]), frame.n_of(pts[j]));
    if (frame.n_of(pts[(i + 1) % m]) - na).abs() > SAME
        || (frame.n_of(pts[(j + 1) % m]) - nb).abs() > SAME
        || (na - nb).abs() <= SAME
    {
        return None;
    }
    let side_a = ordered(frame.u_of(pts[i]), frame.u_of(pts[(i + 1) % m]));
    let side_b = ordered(frame.u_of(pts[j]), frame.u_of(pts[(j + 1) % m]));
    let (n_lo, n_hi) = ordered(na, nb);
    let openings = openings(minus, &frame, (n_lo, n_hi), (side_a, side_b))?;
    let mut faces = long_side_faces(&frame, [(na, side_a), (nb, side_b)], &openings)?;
    faces.extend(end_faces(&frame, &pts, (i, j))?);
    faces.extend(floor_and_top(&frame, &pts, (n_lo, n_hi), &openings)?);
    faces.extend(reveal_faces(&frame, (n_lo, n_hi), &openings)?);
    crate::timing::add(crate::timing::Phase::Faces, faces_started);
    let sew_started = crate::timing::start();
    let solid = Body::assembled(&faces).ok()?;
    let solid = solid.is_solid().then_some(solid);
    crate::timing::add(crate::timing::Phase::Sew, sew_started);
    solid
}

/// A plain straight wall's outline: its points, the height of its base, and its height. Anything
/// else (a slope, a hole, a tilted cut) is not one.
fn straight_outline(from: &OpoBody) -> Option<(Vec<[f64; 3]>, f64, f64)> {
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
    let zb = pts[0][2];
    if pts.iter().any(|c| (c[2] - zb).abs() > SAME) {
        return None;
    }
    Some((pts, zb, direction[2]))
}

/// The pair of parallel edges, not neighbours, with the greater total length: the long sides.
fn long_sides(pts: &[[f64; 3]]) -> Option<(usize, usize)> {
    let m = pts.len();
    let edge = |k: usize| sub(pts[(k + 1) % m], pts[k]);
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
    sides
}

/// A straight wall's frame: from `o` at its base, `u` along its long sides and `n` across them.
struct Frame {
    o: [f64; 3],
    zb: f64,
    height: f64,
    u_dir: [f64; 3],
    n_dir: [f64; 3],
}

impl Frame {
    fn u_of(&self, q: [f64; 3]) -> f64 {
        dot(sub(q, self.o), self.u_dir)
    }

    fn n_of(&self, q: [f64; 3]) -> f64 {
        dot(sub(q, self.o), self.n_dir)
    }

    /// The point at `u` and `n` across, `z` above the base.
    fn at(&self, u: f64, n: f64, z: f64) -> [f64; 3] {
        [
            self.o[0] + u * self.u_dir[0] + n * self.n_dir[0],
            self.o[1] + u * self.u_dir[1] + n * self.n_dir[1],
            self.zb + z,
        ]
    }
}

/// The least and the greatest of some values.
fn span(values: &[f64]) -> (f64, f64) {
    values
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
            (lo.min(*x), hi.max(*x))
        })
}

/// The openings the cutters make in a straight wall: each a rectangle across the wall, inside
/// both long sides.
fn openings(
    minus: &[OpoBody],
    f: &Frame,
    (n_lo, n_hi): (f64, f64),
    (side_a, side_b): ((f64, f64), (f64, f64)),
) -> Option<Vec<Opening>> {
    let mut out = Vec::new();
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
        if dot(*direction, f.n_dir).abs() < len(*direction) * (1.0 - 1e-9) {
            return None;
        }
        let ns: Vec<f64> = q.iter().map(|c| f.n_of(*c)).collect();
        if ns.iter().any(|v| (v - ns[0]).abs() > SAME) {
            return None;
        }
        let (lo, hi) = ordered(ns[0], ns[0] + dot(*direction, f.n_dir));
        if lo > n_lo + SAME || hi < n_hi - SAME {
            return None;
        }
        let us: Vec<f64> = q.iter().map(|c| f.u_of(*c)).collect();
        let zs: Vec<f64> = q.iter().map(|c| c[2] - f.zb).collect();
        let ((u0, u1), (z0, z1)) = (span(&us), span(&zs));
        // An opening on the ground starts at exactly 0, so its reveals and the walls' edges share it.
        let z0 = if z0.abs() <= SAME { 0.0 } else { z0 };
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
            || z1 > f.height - SAME
            || z1 - z0 <= SAME
        {
            return None;
        }
        out.push(Opening { u0, u1, z0, z1 });
    }
    Some(out)
}

/// The two long sides, each with its openings cut out.
fn long_side_faces(
    f: &Frame,
    sides: [(f64, (f64, f64)); 2],
    openings: &[Opening],
) -> Option<Vec<Body>> {
    let mut faces = Vec::new();
    for (n, (lo, hi)) in sides {
        let mut region = MultiPolygon(vec![rect(lo, hi, 0.0, f.height)]);
        for opening in openings {
            let cut = rect(opening.u0, opening.u1, opening.z0, opening.z1);
            region = region.difference(&MultiPolygon(vec![cut]));
        }
        if region.0.len() != 1 {
            return None;
        }
        // `difference` hands back corners about 1e-9 m off their exact values; put them back.
        let cu: Vec<f64> = [lo, hi]
            .into_iter()
            .chain(openings.iter().flat_map(|o| [o.u0, o.u1]))
            .collect();
        let cz: Vec<f64> = [0.0, f.height]
            .into_iter()
            .chain(openings.iter().flat_map(|o| [o.z0, o.z1]))
            .collect();
        let side = exact_polygon(&region.0[0], &cu, &cz)?;
        faces.push(plane_face(&side, &|u, z| f.at(u, n, z))?);
    }
    Some(faces)
}

/// The ends: each edge of the two end chains (from one long side's end to the other's) is a
/// vertical face.
fn end_faces(f: &Frame, pts: &[[f64; 3]], (i, j): (usize, usize)) -> Option<Vec<Body>> {
    let m = pts.len();
    let chain = |from: usize, to: usize| {
        let mut v = vec![from];
        let mut k = from;
        while k != to {
            k = (k + 1) % m;
            v.push(k);
        }
        v
    };
    let mut faces = Vec::new();
    for chain in [chain((i + 1) % m, j), chain((j + 1) % m, i)] {
        for w in chain.windows(2) {
            let (a, b) = (pts[w[0]], pts[w[1]]);
            let (ua, na, ub, nb) = (f.u_of(a), f.n_of(a), f.u_of(b), f.n_of(b));
            faces.push(quad_face([
                f.at(ua, na, 0.0),
                f.at(ua, na, f.height),
                f.at(ub, nb, f.height),
                f.at(ub, nb, 0.0),
            ])?);
        }
    }
    Some(faces)
}

/// The bottom, with the door gaps, and the top: the whole outline in plan.
fn floor_and_top(
    f: &Frame,
    pts: &[[f64; 3]],
    (n_lo, n_hi): (f64, f64),
    openings: &[Opening],
) -> Option<Vec<Body>> {
    let mut ring: Vec<(f64, f64)> = pts.iter().map(|p| (f.u_of(*p), f.n_of(*p))).collect();
    ring.push(ring[0]);
    let outline = Polygon::new(LineString::from(ring), vec![]);
    let mut floor = MultiPolygon(vec![outline.clone()]);
    for opening in openings.iter().filter(|o| o.z0 <= SAME) {
        let gap = rect(opening.u0, opening.u1, n_lo - 1.0, n_hi + 1.0);
        floor = floor.difference(&MultiPolygon(vec![gap]));
    }
    // A door gap splits the floor into pieces: one face each.
    let mut faces = Vec::new();
    // The corners go back on the outline's and the gaps' exact values (see `long_side_faces`).
    let cu: Vec<f64> = outline
        .exterior()
        .coords()
        .map(|c| c.x)
        .chain(openings.iter().flat_map(|o| [o.u0, o.u1]))
        .collect();
    let cn: Vec<f64> = outline.exterior().coords().map(|c| c.y).collect();
    for piece in &floor.0 {
        let piece = exact_polygon(piece, &cu, &cn)?;
        faces.push(plane_face(&piece, &|u, n| f.at(u, n, 0.0))?);
    }
    faces.push(plane_face(&outline, &|u, n| f.at(u, n, f.height))?);
    Some(faces)
}

/// The reveals on each side of an opening, its head, and its sill when it does not reach the
/// ground.
fn reveal_faces(f: &Frame, (n_lo, n_hi): (f64, f64), openings: &[Opening]) -> Option<Vec<Body>> {
    let mut faces = Vec::new();
    for opening in openings {
        for u in [opening.u0, opening.u1] {
            let reveal = rect(n_lo, n_hi, opening.z0, opening.z1);
            faces.push(plane_face(&reveal, &|n, z| f.at(u, n, z))?);
        }
        let across = rect(opening.u0, opening.u1, n_lo, n_hi);
        faces.push(plane_face(&across, &|u, n| f.at(u, n, opening.z1))?);
        if opening.z0 > SAME {
            faces.push(plane_face(&across, &|u, n| f.at(u, n, opening.z0))?);
        }
    }
    Some(faces)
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
    /// A block of the given plan rectangle from height `z` up by `h` (metres).
    fn raised(x0: f64, y0: f64, x1: f64, y1: f64, z: f64, h: f64) -> OpoBody {
        OpoBody::Extrusion {
            outer: Loop::polygon(&[[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]]),
            holes: vec![],
            direction: [0.0, 0.0, h],
        }
    }

    /// The wall as the straight-face path and the boolean path build it, each with its volume
    /// (mm^3) and whether the straight path was taken.
    fn both_ways(wall: &OpoBody) -> ((f64, usize), f64) {
        let mut straight = Report::default();
        let v = body(wall, &mut straight)
            .expect("builds")
            .expect("not empty")
            .volume()
            .expect("volume");
        let mut boolean = Report::default();
        let b = body_by_booleans(wall, &mut boolean)
            .expect("builds")
            .expect("not empty")
            .volume()
            .expect("volume");
        ((v, straight.straight_cuts), b)
    }

    /// A 0.23 m thick wall of `length` m, 2.7 m high, with a 0.9 x 2.1 m door at 2.05 m and a
    /// 1.2 x 1.2 m window at z 0.9 m, at 3.5 m, in it, as cutters across the wall.
    fn walls_of(length: f64, door: bool, window: bool) -> OpoBody {
        let mut minus = Vec::new();
        if door {
            minus.push(block(2.05, -0.1, 2.95, 0.33, 2.1));
        }
        if window {
            minus.push(raised(3.5, -0.1, 4.7, 0.33, 0.9, 1.2));
        }
        let _ = length;
        OpoBody::Difference {
            from: Box::new(block(0.0, 0.0, length, 0.23, 2.7)),
            minus,
        }
    }

    fn hand_volume(length: f64, door: bool, window: bool) -> f64 {
        let mut v = length * 0.23 * 2.7;
        if door {
            v -= 0.9 * 0.23 * 2.1;
        }
        if window {
            v -= 1.2 * 0.23 * 1.2;
        }
        v * 1e9
    }

    #[test]
    fn walls_with_a_door_a_window_or_both_have_their_hand_computed_volumes() {
        for length in [5.0, 50.0] {
            for (door, window) in [(true, false), (false, true), (true, true)] {
                let wall = walls_of(length, door, window);
                let expected = hand_volume(length, door, window);
                let ((straight, cuts), boolean) = both_ways(&wall);
                let tol = 1e-9 * expected;
                close(straight, expected, tol);
                close(boolean, expected, tol);
                assert!(
                    cuts >= 1,
                    "the straight path was not taken for {length} m, door {door}, window {window}"
                );
            }
        }
    }

    #[test]
    fn a_hairline_edge_is_dropped_and_the_square_keeps_its_four_corners() {
        // A corner doubled by a point a billionth of a metre from it.
        let l = Loop::polygon(&[
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0 + 1e-9, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ]);
        assert_eq!(tidy(&l).expect("a square").0.len(), 4);
    }

    #[test]
    fn an_upright_rectangle_keeps_its_area_and_its_corners() {
        // A door's cutter stands in the XZ plane, so it has no area seen from above.
        let l = Loop::polygon(&[
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 2.0],
            [0.0, 0.0, 2.0],
        ]);
        assert_eq!(tidy(&l).expect("an upright rectangle").0.len(), 4);
    }

    #[test]
    fn a_flat_outline_has_no_area_and_is_dropped() {
        let l = Loop::polygon(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]);
        assert!(tidy(&l).is_none());
    }

    #[test]
    fn a_real_triangle_stays_as_it_is() {
        let l = Loop::polygon(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        assert_eq!(tidy(&l).expect("a triangle").0.len(), 3);
    }

    #[test]
    fn a_flat_hole_is_dropped_and_the_wall_is_kept() {
        let flat = Loop::polygon(&[[0.5, 0.25, 0.0], [1.0, 0.25, 0.0], [0.75, 0.25, 0.0]]);
        let b = OpoBody::Extrusion {
            outer: rect(0.0, 0.0, 2.0, 1.0),
            holes: vec![flat],
            direction: [0.0, 0.0, 3.0],
        };
        match tidied(&b) {
            Some(OpoBody::Extrusion { holes, .. }) => assert!(holes.is_empty()),
            _ => panic!("the wall was not kept"),
        }
    }

    /// The kernel's own extrusion of a plain straight wall's outline, as `body_with` makes it when
    /// the faces path does not take it.
    fn extruded_wall(b: &OpoBody) -> Body {
        let OpoBody::Extrusion { outer, direction, .. } = b else {
            panic!("an extrusion");
        };
        let len = direction.iter().map(|d| d * d).sum::<f64>().sqrt();
        let dir = direction.map(|d| d / len);
        Body::extruded(&[loop_curve(outer).expect("curve")], dir, len * MM, true)
            .expect("extrudes")
    }

    /// For a plain straight wall: the faces path and the kernel's extrusion agree on volume,
    /// bounds, face and edge counts, and both are solids.
    fn faces_and_extrusion_agree(b: &OpoBody) {
        let stitched = straight_faces(b, &[]).expect("the faces path takes it");
        let extruded = extruded_wall(b);
        assert!(stitched.is_solid() && extruded.is_solid());
        close(stitched.volume().expect("v"), extruded.volume().expect("v"), 1.0);
        let (a0, a1) = stitched.bounds().expect("b");
        let (e0, e1) = extruded.bounds().expect("b");
        for k in 0..3 {
            close(a0[k], e0[k], 1e-3);
            close(a1[k], e1[k], 1e-3);
        }
        assert_eq!(stitched.counts().expect("c"), extruded.counts().expect("c"));
    }

    #[test]
    fn a_plain_block_wall_extrudes_to_the_same_solid_as_the_faces_path() {
        for (x, t) in [(4.0, 0.23), (1.2, 0.1), (9.0, 0.3)] {
            faces_and_extrusion_agree(&block(0.0, 0.0, x, t, 2.7));
        }
    }

    #[test]
    fn a_mitred_l_wall_extrudes_to_the_same_solid_as_the_faces_path() {
        let l = OpoBody::Extrusion {
            outer: Loop::polygon(&[
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 3.0, 0.0],
                [3.77, 3.0, 0.0],
                [3.77, 0.23, 0.0],
                [0.0, 0.23, 0.0],
            ]),
            holes: vec![],
            direction: [0.0, 0.0, 2.7],
        };
        faces_and_extrusion_agree(&l);
    }

    fn shoelace(pts: &[[f64; 3]]) -> f64 {
        let n = pts.len();
        (0..n)
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            .abs()
            / 2.0
    }

    /// A plain extrusion of the outline `pts` (metres) by `h`: its kernel solid is a solid whose
    /// volume is the outline's area times the height, in millimetres (the kernel's unit).
    fn plain_matches_area(pts: &[[f64; 3]], h: f64) {
        let b = OpoBody::Extrusion {
            outer: Loop::polygon(pts),
            holes: vec![],
            direction: [0.0, 0.0, h],
        };
        let solid = plain_extrusion(&b).expect("a plain straight outline takes the extrusion");
        assert!(solid.is_solid());
        let want = shoelace(pts) * h * 1e9;
        let got = solid.volume().expect("volume");
        assert!((got - want).abs() <= want * 1e-9, "{got} vs {want}");
    }

    #[test]
    fn joined_ends_l_t_and_x_walls_extrude_to_their_area() {
        let t = [
            [0.0, 0.0, 0.0],
            [6.0, 0.0, 0.0],
            [6.0, 0.23, 0.0],
            [3.6, 0.23, 0.0],
            [3.6, 3.0, 0.0],
            [2.4, 3.0, 0.0],
            [2.4, 0.23, 0.0],
            [0.0, 0.23, 0.0],
        ];
        let x = [
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [2.0, 0.2, 0.0],
            [2.2, 0.2, 0.0],
            [2.2, 0.0, 0.0],
            [4.2, 0.0, 0.0],
            [4.2, 0.23, 0.0],
            [2.2, 0.23, 0.0],
            [2.2, 3.0, 0.0],
            [2.0, 3.0, 0.0],
            [2.0, 0.23, 0.0],
            [0.0, 0.23, 0.0],
        ];
        plain_matches_area(&t, 2.7);
        plain_matches_area(&x, 2.7);
        plain_matches_area(&[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0], [3.77, 3.0, 0.0], [3.77, 0.23, 0.0], [0.0, 0.23, 0.0]], 2.7);
    }

    #[test]
    fn very_thin_and_very_long_walls_extrude_to_their_area() {
        plain_matches_area(&[[0.0, 0.0, 0.0], [60.0, 0.0, 0.0], [60.0, 0.01, 0.0], [0.0, 0.01, 0.0]], 2.7);
        plain_matches_area(&[[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [0.5, 0.23, 0.0], [0.0, 0.23, 0.0]], 0.05);
    }

    #[test]
    fn sloped_tops_and_tilted_walls_do_not_take_the_extrusion() {
        let sloped_top = OpoBody::Extrusion {
            outer: Loop::polygon(&[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.23, 0.5], [0.0, 0.23, 0.0]]),
            holes: vec![],
            direction: [0.0, 0.0, 2.7],
        };
        assert!(plain_extrusion(&sloped_top).is_none());
        let tilted = OpoBody::Extrusion {
            outer: rect(0.0, 0.0, 4.0, 0.23),
            holes: vec![],
            direction: [0.3, 0.0, 2.7],
        };
        assert!(plain_extrusion(&tilted).is_none());
    }

    #[test]
    fn a_wall_with_a_door_and_a_window_extrudes_like_its_faces() {
        let wall = block(0.0, 0.0, 4.0, 0.23, 2.7);
        // Cutters run across the wall, from before its front face to past its back one.
        let across = |x0: f64, x1: f64, z0: f64, z1: f64| OpoBody::Extrusion {
            outer: Loop::polygon(&[[x0, -0.1, z0], [x1, -0.1, z0], [x1, -0.1, z1], [x0, -0.1, z1]]),
            holes: vec![],
            direction: [0.0, 0.43, 0.0],
        };
        let door = across(1.0, 1.9, 0.0, 2.2);
        let window = across(2.5, 3.3, 0.9, 1.4);
        let minus = [door, window];
        let got = elevation_extrusion(&wall, &minus).expect("the elevation path takes it");
        // The boolean path, the reference: the wall less each cutter, by booleans.
        let cut = OpoBody::Difference {
            from: Box::new(wall.clone()),
            minus: minus.to_vec(),
        };
        let mut report = Report::default();
        let booleans = body_by_booleans(&cut, &mut report)
            .expect("builds")
            .expect("not empty");
        assert!(got.is_solid() && booleans.is_solid());
        let want = (4.0 * 2.7 - 0.9 * 2.2 - 0.8 * 0.5) * 0.23 * 1e9;
        close(got.volume().expect("v"), want, want * 1e-9);
        close(booleans.volume().expect("v"), want, want * 1e-6);
        let (a0, a1) = got.bounds().expect("b");
        let (b0, b1) = booleans.bounds().expect("b");
        for k in 0..3 {
            close(a0[k], b0[k], 1e-3);
            close(a1[k], b1[k], 1e-3);
        }
    }

    #[test]
    fn a_true_plus_of_two_joined_walls_extrudes_to_its_area() {
        let t = 0.23;
        let (c, a) = (2.0, 4.0);
        let h = t / 2.0;
        let plus = [
            [c - h, 0.0, 0.0],
            [c + h, 0.0, 0.0],
            [c + h, c - h, 0.0],
            [a, c - h, 0.0],
            [a, c + h, 0.0],
            [c + h, c + h, 0.0],
            [c + h, a, 0.0],
            [c - h, a, 0.0],
            [c - h, c + h, 0.0],
            [0.0, c + h, 0.0],
            [0.0, c - h, 0.0],
            [c - h, c - h, 0.0],
        ];
        plain_matches_area(&plus, 2.7);
    }
}
