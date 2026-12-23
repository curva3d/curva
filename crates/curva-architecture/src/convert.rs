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

/// A full circle that OPO gives as one closed degree-2 rational curve of nine control points: the
/// first, third and so on on the circle, the others on its square, with weights 1 and √½ in turn,
/// and the standard knots. Returned as its centre and radius (metres) and the unit directions of
/// its plane, the second a quarter turn on from the first, in the order the curve runs. `None` for
/// any other curve. Such a loop is built as a true circle, so its extrusion is a true cylinder
/// (one round face), not a spline's many faces.
fn full_circle(c: &NurbsCurve) -> Option<FullCircle> {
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
struct FullCircle {
    centre: [f64; 3],
    radius: f64,
    x: [f64; 3],
    y: [f64; 3],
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
fn rounded_metres(v: f64) -> f64 {
    (v * 1e9).round() / 1e9
}

/// A full circle pulled straight out of its plane, as a true cylinder on that circle: the cylinder
/// of that size is built once per thread and copies are placed on each circle, so equal balusters
/// cost one build. Returns the solid and whether it is a copy. `None` when the pull is not along the
/// circle's normal in the circle's turning sense, or the cylinder cannot be made, and the general
/// path is used.
fn cylinder_on(circle: FullCircle, pull: [f64; 3]) -> Option<(Body, bool)> {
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

/// A closed loop of OPO curves as one closed Curva curve. A full circle, as OPO gives it, is a
/// true circle; anything else is the curves as they are, joined.
pub fn loop_curve(l: &Loop) -> Result<Curve, KernelError> {
    if let [only] = l.0.as_slice()
        && let Some(fc) = full_circle(only)
        && let Ok(circle) = Curve::circle_on(mm(fc.centre), fc.radius * MM, fc.x, fc.y)
    {
        return Ok(circle);
    }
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
    /// Prisms cut at both ends by two planes, built as one solid with no boolean (see `mitre`).
    pub mitres: usize,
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
            if holes.is_empty()
                && let [only] = outer.0.as_slice()
                && let Some(fc) = full_circle(only)
                && let Some((solid, reused)) = cylinder_on(fc, *direction)
            {
                if reused {
                    report.reused += 1;
                } else {
                    report.extrusions += 1;
                }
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
            if straight && let Some(solid) = crate::mitre::mitred_prism(from, minus) {
                report.mitres += 1;
                return Ok(Some(solid));
            }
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
        OpoBody::Revolution { .. } => Ok(None),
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
    let solid = Body::assembled(&faces).ok()?;
    solid.is_solid().then_some(solid)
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
}

#[cfg(test)]
mod circle_tests {
    use super::*;

    /// OPO's full circle: nine control points, weights 1 and √½ in turn, standard knots.
    fn circle_spline(centre: [f64; 3], r: f64) -> NurbsCurve {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let at = |a: f64, b: f64| [centre[0] + r * a, centre[1] + r * b, centre[2]];
        NurbsCurve {
            degree: 2,
            knots: vec![
                0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0,
            ],
            points: vec![
                at(1.0, 0.0),
                at(1.0, 1.0),
                at(0.0, 1.0),
                at(-1.0, 1.0),
                at(-1.0, 0.0),
                at(-1.0, -1.0),
                at(0.0, -1.0),
                at(1.0, -1.0),
                at(1.0, 0.0),
            ],
            weights: vec![1.0, s, 1.0, s, 1.0, s, 1.0, s, 1.0],
        }
    }

    #[test]
    fn a_nine_point_full_circle_is_a_true_circle() {
        let curve =
            loop_curve(&Loop(vec![circle_spline([0.0, 0.0, 0.0], 0.008)])).expect("the loop");
        assert!(
            matches!(curve, Curve::Circle { .. }),
            "a full circle is a circle"
        );
        if let Curve::Circle { radius, .. } = curve {
            assert!((radius - 8.0).abs() <= 1e-9, "radius {radius} mm");
        }
    }

    #[test]
    fn a_cylinder_from_a_full_circle_has_its_volume() {
        let cylinder = OpoBody::Extrusion {
            outer: Loop(vec![circle_spline([0.0, 0.0, 0.0], 0.008)]),
            holes: vec![],
            direction: [0.0, 0.0, 1.0],
        };
        let mut report = Report::default();
        let solid = body(&cylinder, &mut report)
            .expect("builds")
            .expect("not empty");
        let v = solid.volume().expect("volume");
        let want = std::f64::consts::PI * 8.0 * 8.0 * 1000.0;
        assert!((v - want).abs() <= 1e-6 * want, "{v} vs {want}");
        // The base on the circle's plane, the top a metre above it, and the circle's own radius.
        let (lo, hi) = solid.bounds().expect("bounds");
        assert!(
            lo[2].abs() <= 1e-6 && (hi[2] - 1000.0).abs() <= 1e-6,
            "{lo:?} {hi:?}"
        );
        assert!(
            (lo[0] + 8.0).abs() <= 1e-6 && (hi[0] - 8.0).abs() <= 1e-6,
            "{lo:?} {hi:?}"
        );
        assert!(
            (lo[1] + 8.0).abs() <= 1e-6 && (hi[1] - 8.0).abs() <= 1e-6,
            "{lo:?} {hi:?}"
        );
    }

    #[test]
    fn equal_balusters_are_one_build_and_copies() {
        // A size no other test uses, so the cache starts empty for it on this thread.
        let mut report = Report::default();
        for x in [0.0, 1.0, 2.0] {
            let baluster = OpoBody::Extrusion {
                outer: Loop(vec![circle_spline([x, 0.0, 0.0], 0.0123)]),
                holes: vec![],
                direction: [0.0, 0.0, 2.0],
            };
            body(&baluster, &mut report).expect("builds");
        }
        assert_eq!(report.extrusions, 1, "one build");
        assert_eq!(report.reused, 2, "two copies");
    }

    #[test]
    fn a_spline_that_is_not_a_circle_stays_a_spline() {
        let mut spline = circle_spline([0.0, 0.0, 0.0], 0.008);
        spline.points[2][1] = 0.012;
        let curve = loop_curve(&Loop(vec![spline])).expect("the loop");
        assert!(
            !matches!(curve, Curve::Circle { .. }),
            "moved off the circle"
        );
    }
}
