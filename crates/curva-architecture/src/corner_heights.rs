//! Corners between walls of different base or height. The plain pieces: where two walls stand
//! together and where each stands alone, the corner points of two outlines, and the cutters that
//! trim a lengthened wall at its corner (the mitre prism over the shared height, and the half-plane
//! beyond the neighbour's outer face). Nothing here is hooked into the wall build yet.

use crate::convert::{self, Report};
use crate::doors::{Counted, DoorPlacement};
use crate::walls::{Built, Detail, WallError, failed, wall_type};
use curva_kernel::{Body, Combine, Curve, KernelError, Point};
use opo_engine::build_scene;
use serde_json::{Map, Value, json};

/// A height range in millimetres, from its bottom to its top.
pub type Span = (f64, f64);

/// A plan point (millimetres).
pub type Plan = [f64; 2];

/// Heights shorter than this are none (millimetres).
const EPS: f64 = 1e-6;

/// Where two walls stand: the range they share, and the ranges where each stands alone.
#[derive(Debug, Clone, PartialEq)]
pub struct Stand {
    /// The shared range, when the walls overlap in height.
    pub shared: Option<Span>,
    /// The ranges where the first wall stands without the second.
    pub alone_a: Vec<Span>,
    /// The ranges where the second wall stands without the first.
    pub alone_b: Vec<Span>,
}

/// The heights where two walls, each given as its `(base, top)`, stand.
#[must_use]
pub fn stand(a: Span, b: Span) -> Stand {
    let lo = a.0.max(b.0);
    let hi = a.1.min(b.1);
    if hi - lo <= EPS {
        return Stand {
            shared: None,
            alone_a: vec![a],
            alone_b: vec![b],
        };
    }
    Stand {
        shared: Some((lo, hi)),
        alone_a: minus(a, (lo, hi)),
        alone_b: minus(b, (lo, hi)),
    }
}

/// The parts of `span` that lie outside `cut`.
fn minus(span: Span, cut: Span) -> Vec<Span> {
    let mut parts = Vec::new();
    if cut.0 - span.0 > EPS {
        parts.push((span.0, cut.0.min(span.1)));
    }
    if span.1 - cut.1 > EPS {
        parts.push((cut.1.max(span.0), span.1));
    }
    parts
}

/// Where the line through `p` with direction `d` meets the line through `q` with direction `e`;
/// `None` for parallel lines.
#[must_use]
pub fn line_meet(p: Plan, d: Plan, q: Plan, e: Plan) -> Option<Plan> {
    let cross = d[0] * e[1] - d[1] * e[0];
    if cross.abs() < 1e-12 {
        return None;
    }
    let qp = [q[0] - p[0], q[1] - p[1]];
    let t = (qp[0] * e[1] - qp[1] * e[0]) / cross;
    Some([p[0] + t * d[0], p[1] + t * d[1]])
}

/// The corner points of two wall outlines, each given as four plan corners `[a0, a1, a2, a3]`
/// with the two long sides `a0 a1` and `a3 a2`: where each long side of the first meets each long
/// side of the second.
#[must_use]
pub fn outline_corners(a: &[Plan; 4], b: &[Plan; 4]) -> Vec<Plan> {
    let sides = |o: &[Plan; 4]| [(o[0], o[1]), (o[3], o[2])];
    let mut corners = Vec::new();
    for (p, q) in sides(a) {
        for (r, s) in sides(b) {
            let d = [q[0] - p[0], q[1] - p[1]];
            let e = [s[0] - r[0], s[1] - r[1]];
            if let Some(point) = line_meet(p, d, r, e) {
                corners.push(point);
            }
        }
    }
    corners
}

/// The inner and outer corner of a joint, where the centre lines of the two walls meet at
/// `centre`, each running from `centre` to its far end (`a_far`, `b_far`). The inner corner lies
/// on the inside of both walls (each centre line's side where the other wall runs); the outer
/// corner on the outside of both. `None` without such corners.
#[must_use]
pub fn inner_outer(
    corners: &[Plan],
    centre: Plan,
    a_far: Plan,
    b_far: Plan,
) -> Option<(Plan, Plan)> {
    // Which side of `far`'s centre line from `centre` a point lies on: -1, 0 or 1.
    let side = |far: Plan, p: Plan| signed(centre, far, p).signum();
    let a_side = side(a_far, b_far);
    let b_side = side(b_far, a_far);
    let inner = corners
        .iter()
        .copied()
        .find(|&p| side(a_far, p) == a_side && side(b_far, p) == b_side)?;
    let outer = corners
        .iter()
        .copied()
        .find(|&p| side(a_far, p) == -a_side && side(b_far, p) == -b_side)?;
    Some((inner, outer))
}

/// The square of side `size` centred on `centre`, cut to the half-plane of the line through `a`
/// and `b` on the side where `side` lies. Empty when `side` is on the line.
#[must_use]
pub fn half_square(a: Plan, b: Plan, side: Plan, centre: Plan, size: f64) -> Vec<Plan> {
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
        let (kp, kq) = (keep(p), keep(q));
        if kp {
            out.push(p);
        }
        if kp != kq {
            let (sp, sq) = (signed(a, b, p), signed(a, b, q));
            let t = sp / (sp - sq);
            out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
        }
    }
    out
}

/// The side of the line through `a` and `b` that `p` lies on, as a signed area (positive left).
fn signed(a: Plan, b: Plan, p: Plan) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// A prism of the plan polygon `poly` from height `z0` to `z1` (millimetres), as a kernel body.
///
/// # Errors
///
/// When the polygon has fewer than three points or the kernel cannot make the solid.
pub fn prism(poly: &[Plan], z0: f64, z1: f64) -> Result<Body, KernelError> {
    if poly.len() < 3 {
        return Err(KernelError("a cutter needs a polygon".to_owned()));
    }
    let mut points: Vec<Point> = Vec::with_capacity(poly.len());
    for p in poly {
        let q = [p[0], p[1], z0];
        if points
            .last()
            .is_none_or(|l| dist(Plan::from([l[0], l[1]]), *p) > 1e-9)
        {
            points.push(q);
        }
    }
    while points.len() > 1
        && dist(
            [points[0][0], points[0][1]],
            [points[points.len() - 1][0], points[points.len() - 1][1]],
        ) < 1e-9
    {
        points.pop();
    }
    let curve = Curve::polyline(points, true)?;
    Body::extruded(&[curve], [0.0, 0.0, 1.0], z1 - z0, true)
}

/// One straight wall in plan, for the corner choice: its two ends (millimetres) and its height
/// span `(base, top)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Straight {
    /// The first end.
    pub a: Plan,
    /// The second end.
    pub b: Plan,
    /// The height span `(base, top)`.
    pub span: Span,
}

/// A wall that must be lengthened at one end: its index in the list and whether the end is `a`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lengthen {
    /// The wall's index.
    pub wall: usize,
    /// Whether the lengthened end is the wall's first end.
    pub at_a: bool,
}

/// The walls to lengthen at a corner: a wall whose end meets exactly one other wall at a right
/// angle, with its other end free, and which stands alone at some height the other does not.
/// Walls of equal height and base give none; corners that are not right angles give none yet.
#[must_use]
pub fn lengthened_walls(walls: &[Straight]) -> Vec<Lengthen> {
    let same = |p: Plan, q: Plan| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-6;
    let touches = |w: &Straight, p: Plan| same(w.a, p) || same(w.b, p);
    let mut out = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        for at_a in [true, false] {
            let (end, far) = if at_a { (w.a, w.b) } else { (w.b, w.a) };
            // The other end must be free.
            let far_joined = walls
                .iter()
                .enumerate()
                .any(|(j, o)| j != i && touches(o, far));
            if far_joined {
                continue;
            }
            // Exactly one other wall at this end.
            let others: Vec<usize> = walls
                .iter()
                .enumerate()
                .filter(|(j, o)| *j != i && touches(o, end))
                .map(|(j, _)| j)
                .collect();
            let [j] = others[..] else { continue };
            let o = walls[j];
            let other_far = if same(o.a, end) { o.b } else { o.a };
            let dir = [far[0] - end[0], far[1] - end[1]];
            let odir = [other_far[0] - end[0], other_far[1] - end[1]];
            let dot = dir[0] * odir[0] + dir[1] * odir[1];
            let scale = dir[0].hypot(dir[1]) * odir[0].hypot(odir[1]);
            if scale < EPS || dot.abs() > 1e-6 * scale {
                continue;
            }
            let s = stand(w.span, o.span);
            if s.shared.is_some() && !s.alone_a.is_empty() {
                out.push(Lengthen { wall: i, at_a });
            }
        }
    }
    out
}

/// One straight wall as the wall build holds it, for the corner hook: its OPO path (metres, as
/// stored), its values, and its base height (millimetres).
pub struct Joint {
    /// The path, metres, in the order OPO builds the wall.
    pub path: [[f64; 2]; 2],
    /// The wall's values (height, alignment, layers).
    pub values: Map<String, Value>,
    /// The base height (millimetres).
    pub base: f64,
}

/// The wall's height in millimetres, from its values.
fn joint_height(values: &Map<String, Value>) -> Option<f64> {
    values
        .get("unconnected_height")
        .and_then(Value::as_f64)
        .map(|h| h * 1000.0)
}

/// The wall's total thickness in millimetres: OPO's `total_thickness` of the wall, as the IFC
/// layers read it (the type's own layers, or the default type's).
fn thickness_of(joint: &Joint) -> Result<f64, WallError> {
    let (library, wall) = wall_type()?;
    let path = [
        [joint.path[0][0], joint.path[0][1]],
        [joint.path[1][0], joint.path[1][1]],
    ];
    let mut inputs = Map::new();
    inputs.insert("path".into(), json!([path[0], path[1]]));
    let evaluated = wall
        .evaluate(library, &joint.values, &inputs, None)
        .map_err(failed)?;
    let metres = evaluated
        .value("total_thickness")
        .map_err(failed)?
        .as_f64()
        .ok_or_else(|| WallError("the wall type has no total thickness".into()))?;
    Ok(metres * 1000.0)
}

/// The four corners of a wall's outline from `c0` to `c1`, `t` thick, centred on the line:
/// `[c0 - h, c1 - h, c1 + h, c0 + h]` with `h` the half thickness across.
fn outline(c0: Plan, c1: Plan, t: f64) -> [Plan; 4] {
    let d = [c1[0] - c0[0], c1[1] - c0[1]];
    let len = d[0].hypot(d[1]);
    let h = t / 2.0;
    let n = [-d[1] / len * h, d[0] / len * h];
    [
        [c0[0] - n[0], c0[1] - n[1]],
        [c1[0] - n[0], c1[1] - n[1]],
        [c1[0] + n[0], c1[1] + n[1]],
        [c0[0] + n[0], c0[1] + n[1]],
    ]
}

fn unit(v: Plan) -> Plan {
    let len = v[0].hypot(v[1]).max(EPS);
    [v[0] / len, v[1] / len]
}

/// The solids of the lengthened walls at right-angle corners, each in its wall's own frame (base
/// at height 0), as `(wall index, solid)`. Walls with doors, and walls not centred on their path,
/// are left to the wall build as they are.
///
/// # Errors
///
/// When OPO cannot build a lengthened wall or its cut.
pub fn corner_solids(
    joints: &[Joint],
    has_doors: &[bool],
) -> Result<Vec<(usize, Body)>, WallError> {
    let plan = |p: [f64; 2]| [p[0] * 1000.0, p[1] * 1000.0];
    let straights: Vec<Straight> = joints
        .iter()
        .map(|j| {
            let height = joint_height(&j.values).unwrap_or(0.0);
            Straight {
                a: plan(j.path[0]),
                b: plan(j.path[1]),
                span: (j.base, j.base + height),
            }
        })
        .collect();
    let mut out = Vec::new();
    for l in lengthened_walls(&straights) {
        let centred = |j: &Joint| {
            j.values.get("location_line").and_then(Value::as_str) == Some("wall_centre")
        };
        let w = &joints[l.wall];
        let sw = straights[l.wall];
        if has_doors[l.wall] || !centred(w) {
            continue;
        }
        let (e, f) = if l.at_a { (sw.a, sw.b) } else { (sw.b, sw.a) };
        let Some(n_idx) = (0..joints.len()).find(|&j| {
            j != l.wall && (dist(straights[j].a, e) < EPS || dist(straights[j].b, e) < EPS)
        }) else {
            continue;
        };
        let n = &joints[n_idx];
        if !centred(n) {
            continue;
        }
        let sn = straights[n_idx];
        let g = if dist(sn.a, e) < EPS { sn.b } else { sn.a };
        let tw = thickness_of(w)?;
        let tn = thickness_of(n)?;
        let height_w = joint_height(&w.values).unwrap_or(0.0);
        if tw <= 0.0 || tn <= 0.0 || height_w <= 0.0 {
            continue;
        }
        // The lengthened end: past the joint by both thicknesses; the outer-face cutter trims it.
        let u = unit([e[0] - f[0], e[1] - f[1]]);
        let ext = tw + tn;
        let e_ext = [e[0] + u[0] * ext, e[1] + u[1] * ext];
        let w_outline = outline(f, e_ext, tw);
        let n_outline = outline(e, g, tn);
        let corners = outline_corners(&w_outline, &n_outline);
        let Some((inner, outer)) = inner_outer(&corners, e, f, g) else {
            continue;
        };
        let size = 4.0 * (ext + tw + tn);
        let s = stand(sw.span, sn.span);
        let Some(shared) = s.shared else { continue };
        let local = |z: f64| z - w.base;
        // The mitre: the half of the joint square on the side away from the wall's far end.
        let away = unit([e[0] - f[0], e[1] - f[1]]);
        let side = [e[0] + away[0] * size, e[1] + away[1] * size];
        let mitre = half_square(inner, outer, side, e, size);
        let mitre = prism(&mitre, local(shared.0), local(shared.1)).map_err(failed)?;
        // The outer face of the neighbour: the long side on the lengthened wall's side of it.
        let v = unit([g[0] - e[0], g[1] - e[1]]);
        let m = [-v[1], v[0]];
        let toward = if u[0] * m[0] + u[1] * m[1] >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let th = tn / 2.0;
        let face = [e[0] + m[0] * th * toward, e[1] + m[1] * th * toward];
        let beyond_side = [
            face[0] + m[0] * toward * size,
            face[1] + m[1] * toward * size,
        ];
        let beyond_half = half_square(
            face,
            [face[0] + v[0], face[1] + v[1]],
            beyond_side,
            face,
            size,
        );
        let beyond = prism(&beyond_half, -1.0, height_w + 1.0).map_err(failed)?;
        // The path, with the joined end moved out to `e_ext`.
        let p0 = w.path[0];
        let p1 = w.path[1];
        let at = |p: [f64; 2]| dist(plan(p), e);
        let path = if at(p0) < at(p1) {
            [[e_ext[0] / 1000.0, e_ext[1] / 1000.0], p1]
        } else {
            [p0, [e_ext[0] / 1000.0, e_ext[1] / 1000.0]]
        };
        let body = lengthened_solid(path, &w.values, &[mitre, beyond])?;
        out.push((l.wall, body));
    }
    Ok(out)
}

fn dist(p: Plan, q: Plan) -> f64 {
    (p[0] - q[0]).hypot(p[1] - q[1])
}

/// The joints of the built pieces: each piece's OPO path and values, with its base height (lift
/// included), in the order the pieces are built.
pub fn joints(pieces: &[(Value, Map<String, Value>)], bases: &[f64]) -> Vec<Joint> {
    pieces
        .iter()
        .zip(bases)
        .map(|((path, values), base)| {
            let p = path.as_array();
            let end = |i: usize| -> [f64; 2] {
                let pair = p.and_then(|a| a.get(i)).and_then(Value::as_array);
                let x = pair
                    .and_then(|q| q.first())
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let y = pair
                    .and_then(|q| q.get(1))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                [x, y]
            };
            Joint {
                path: [end(0), end(1)],
                values: values.clone(),
                base: *base,
            }
        })
        .collect()
}

/// Which pieces have a door: a door names its piece through the counted pieces.
pub fn walls_with_doors(counted: &Counted, doors: &[usize], pieces: usize) -> Vec<bool> {
    let mut has = vec![false; pieces];
    for &d in doors {
        if let Some(Some((p, _, _, _))) = counted.get(d) {
            has[*p] = true;
        }
    }
    has
}

/// Puts each lengthened corner wall's solid in place of the wall's own solid in `built`. Called
/// after the walls are added; walls with no corner change keep their solids as they are.
///
/// # Errors
///
/// When a lengthened wall cannot be built.
pub fn apply(
    pieces: &[(Value, Map<String, Value>)],
    counted: &Counted,
    doors: &[DoorPlacement],
    bases: &[f64],
    built: &mut Built,
) -> Result<(), WallError> {
    let joints = joints(pieces, bases);
    let door_walls: Vec<usize> = doors.iter().map(|d| d.wall).collect();
    let has_doors = walls_with_doors(counted, &door_walls, pieces.len());
    for (wall, body) in corner_solids(&joints, &has_doors)? {
        let Some(solid) = built.solid_walls.iter().position(|&w| w == wall) else {
            continue;
        };
        built.solids[solid] = body.translated([0.0, 0.0, bases[wall]]);
    }
    Ok(())
}

/// One wall's solid made from a scene of its own: the wall on `path` (metres, its values as given,
/// standing at height 0 in its own frame), with each cutter (kernel bodies, in the same frame,
/// millimetres) taken off it. No neighbour is in the scene, so the ends are square.
///
/// # Errors
///
/// When OPO cannot build the wall, the scene, or the cut leaves nothing.
pub fn lengthened_solid(
    path: [[f64; 2]; 2],
    values: &Map<String, Value>,
    cutters: &[Body],
) -> Result<Body, WallError> {
    let (library, wall) = wall_type()?;
    let mut inputs = Map::new();
    inputs.insert("path".into(), json!([path[0], path[1]]));
    let evaluated = wall
        .evaluate(library, values, &inputs, None)
        .map_err(failed)?;
    let scene = build_scene(&[&evaluated], &[], Detail::Medium.lod()).map_err(failed)?;
    let mut report = Report::default();
    let mut body = convert::body(&scene.walls[0].body, &mut report)
        .map_err(failed)?
        .ok_or_else(|| WallError("the lengthened wall has no solid".into()))?;
    for cutter in cutters {
        body = body
            .combined(cutter, Combine::Difference)
            .map_err(failed)?
            .ok_or_else(|| WallError("the cut leaves no wall".into()))?;
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walls::WallSettings;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn a_wall_on_the_ground_and_a_raised_one_share_the_part_they_both_stand() {
        // Raised 500..2700 against ground 0..2700: shared 500..2700, the ground alone below 500.
        let s = stand((500.0, 2700.0), (0.0, 2700.0));
        assert_eq!(s.shared, Some((500.0, 2700.0)));
        assert!(s.alone_a.is_empty());
        assert_eq!(s.alone_b, vec![(0.0, 500.0)]);
    }

    #[test]
    fn a_taller_wall_stands_alone_above_the_shorter() {
        let s = stand((0.0, 3200.0), (0.0, 2700.0));
        assert_eq!(s.shared, Some((0.0, 2700.0)));
        assert_eq!(s.alone_a, vec![(2700.0, 3200.0)]);
        assert!(s.alone_b.is_empty());
    }

    #[test]
    fn both_at_once_stand_alone_at_both_ends() {
        let s = stand((0.0, 3200.0), (500.0, 2700.0));
        assert_eq!(s.shared, Some((500.0, 2700.0)));
        assert_eq!(s.alone_a, vec![(0.0, 500.0), (2700.0, 3200.0)]);
        assert!(s.alone_b.is_empty());
    }

    #[test]
    fn walls_with_no_shared_height_have_no_shared_part() {
        let s = stand((0.0, 1000.0), (1000.0, 2000.0));
        assert_eq!(s.shared, None);
        assert_eq!(s.alone_a, vec![(0.0, 1000.0)]);
        assert_eq!(s.alone_b, vec![(1000.0, 2000.0)]);
    }

    #[test]
    fn parallel_lines_do_not_meet() {
        assert!(line_meet([0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 0.0]).is_none());
        let p = line_meet([0.0, 0.0], [1.0, 0.0], [5.0, -3.0], [0.0, 1.0]).expect("meet");
        assert!(close(p[0], 5.0) && close(p[1], 0.0));
    }

    /// Two walls at 90 degrees: `a` along x, 230 thick, its end at x = 4000 (centre line y = 0);
    /// `b` along y, 230 thick, centred on x = 4000, from y = 0 up.
    fn ninety() -> ([Plan; 4], [Plan; 4]) {
        let a = [
            [0.0, -115.0],
            [4000.0, -115.0],
            [4000.0, 115.0],
            [0.0, 115.0],
        ];
        let b = [
            [3885.0, 0.0],
            [3885.0, 2000.0],
            [4115.0, 2000.0],
            [4115.0, 0.0],
        ];
        (a, b)
    }

    #[test]
    fn a_right_corner_has_its_inner_and_outer_points_at_the_square_corners() {
        let (a, b) = ninety();
        let corners = outline_corners(&a, &b);
        let (inner, outer) =
            inner_outer(&corners, [4000.0, 0.0], [0.0, 0.0], [4000.0, 2000.0]).expect("corners");
        // The inner corner is the one nearest the centre point, the outer the one at the far side.
        assert!(
            close(inner[0], 3885.0) && close(inner[1], 115.0),
            "{inner:?}"
        );
        assert!(
            close(outer[0], 4115.0) && close(outer[1], -115.0),
            "{outer:?}"
        );
    }

    #[test]
    fn the_mitre_half_square_is_half_the_square() {
        let (a, b) = ninety();
        let (inner, outer) = inner_outer(
            &outline_corners(&a, &b),
            [4000.0, 0.0],
            [0.0, 0.0],
            [4000.0, 2000.0],
        )
        .expect("corners");
        // The side toward the second wall's inside, away from the first wall's far end.
        let half = half_square(inner, outer, [4115.0, 115.0], [4000.0, 0.0], 1000.0);
        let area: f64 = {
            let n = half.len();
            (0..n)
                .map(|i| {
                    let (p, q) = (half[i], half[(i + 1) % n]);
                    p[0] * q[1] - q[0] * p[1]
                })
                .sum::<f64>()
                .abs()
                / 2.0
        };
        // The corner triangle of the 230 square is half of 230 x 230 = 26,450 mm2; a half of a
        // 1000 mm square cut through the centre is 500,000 mm2.
        assert!(close(area, 500_000.0), "area {area}");
    }

    #[test]
    fn a_mitre_prism_has_the_volume_of_its_triangle_times_its_height() {
        // The corner triangle of a 230 mm joint: legs 230, half the joint square.
        let tri = [[3885.0, 115.0], [4115.0, 115.0], [4115.0, -115.0]];
        let body = prism(&tri, 500.0, 2700.0).expect("prism");
        let expected = 0.5 * 230.0 * 230.0 * 2200.0;
        let v = body.volume().expect("volume");
        assert!((v - expected).abs() < 1e3, "{v} vs {expected}");
    }

    #[test]
    fn the_lengthened_wall_cut_at_the_mitre_has_the_ninety_degree_counts() {
        // 4115 long from the joint, 230 thick, 2700 high, in its own frame from height 0; the
        // mitre triangle over the shared height (local 0..2200: global 500..2700 for a base of 500).
        let values = WallSettings::default().values();
        let tri = prism(
            &[[3885.0, 115.0], [4115.0, 115.0], [4115.0, -115.0]],
            0.0,
            2200.0,
        )
        .expect("prism");
        let body = lengthened_solid([[0.0, 0.0], [4.115, 0.0]], &values, &[tri]).expect("solid");
        assert_eq!(body.counts().expect("counts"), [8, 17, 11]);
        assert!(body.is_solid());
        let v = body.volume().expect("volume");
        assert!((v - 2_497_225_000.0).abs() < 1e3, "volume {v}");
    }

    fn straight(a: Plan, b: Plan, span: Span) -> Straight {
        Straight { a, b, span }
    }

    #[test]
    fn equal_walls_at_a_right_corner_lengthen_nothing() {
        let walls = [
            straight([0.0, 0.0], [4000.0, 0.0], (0.0, 2700.0)),
            straight([4000.0, 0.0], [4000.0, 2000.0], (0.0, 2700.0)),
        ];
        assert!(lengthened_walls(&walls).is_empty());
    }

    #[test]
    fn the_ground_wall_is_lengthened_beside_a_raised_one() {
        let walls = [
            straight([0.0, 0.0], [4000.0, 0.0], (500.0, 2700.0)),
            straight([4000.0, 0.0], [4000.0, 2000.0], (0.0, 2700.0)),
        ];
        assert_eq!(
            lengthened_walls(&walls),
            vec![Lengthen {
                wall: 1,
                at_a: true
            }]
        );
    }

    #[test]
    fn only_the_taller_wall_is_lengthened_at_a_shared_base() {
        let walls = [
            straight([0.0, 0.0], [4000.0, 0.0], (0.0, 3200.0)),
            straight([4000.0, 0.0], [4000.0, 2000.0], (0.0, 2700.0)),
        ];
        assert_eq!(
            lengthened_walls(&walls),
            vec![Lengthen {
                wall: 0,
                at_a: false
            }]
        );
    }

    #[test]
    fn both_walls_are_lengthened_when_each_stands_alone_somewhere() {
        let walls = [
            straight([0.0, 0.0], [4000.0, 0.0], (0.0, 2700.0)),
            straight([4000.0, 0.0], [4000.0, 2000.0], (500.0, 3200.0)),
        ];
        let mut got = lengthened_walls(&walls);
        got.sort_by_key(|l| l.wall);
        assert_eq!(
            got,
            vec![
                Lengthen {
                    wall: 0,
                    at_a: false
                },
                Lengthen {
                    wall: 1,
                    at_a: true
                },
            ]
        );
    }

    #[test]
    fn walls_with_no_shared_height_run_through_without_a_lengthening() {
        let walls = [
            straight([0.0, 0.0], [4000.0, 0.0], (0.0, 1000.0)),
            straight([4000.0, 0.0], [4000.0, 2000.0], (1000.0, 2000.0)),
        ];
        assert!(lengthened_walls(&walls).is_empty());
    }

    #[test]
    fn an_oblique_corner_or_a_joined_far_end_is_left_for_later() {
        let oblique = [
            straight([0.0, 0.0], [4000.0, 0.0], (500.0, 2700.0)),
            straight([4000.0, 0.0], [6000.0, 2000.0], (0.0, 2700.0)),
        ];
        assert!(lengthened_walls(&oblique).is_empty());
        let joined = [
            straight([0.0, 0.0], [4000.0, 0.0], (500.0, 2700.0)),
            straight([4000.0, 0.0], [4000.0, 2000.0], (0.0, 2700.0)),
            straight([4000.0, 2000.0], [2000.0, 2000.0], (500.0, 2700.0)),
        ];
        assert!(lengthened_walls(&joined).is_empty());
    }

    fn joint_values() -> Map<String, Value> {
        let mut values = crate::wall_types::wall_type_values(crate::wall_types::DEFAULT_NAME)
            .expect("the default type");
        values.extend(WallSettings::default().values());
        values
    }

    #[test]
    fn a_raised_and_a_ground_wall_at_a_right_corner_both_lengthen_where_they_stand_alone() {
        let values = joint_values();
        let raised = Joint {
            path: [[0.0, 0.0], [4.0, 0.0]],
            values: values.clone(),
            base: 500.0,
        };
        let ground = Joint {
            path: [[4.0, 0.0], [4.0, 2.0]],
            values,
            base: 0.0,
        };
        let solids = corner_solids(&[raised, ground], &[false, false]).expect("solids");
        assert_eq!(solids.len(), 2);
        for (index, body) in &solids {
            assert_eq!(body.counts().expect("counts"), [8, 17, 11], "wall {index}");
        }
        // The ground wall: 2115 long after the outer-face trim, less the mitre triangle.
        let ground = solids
            .iter()
            .find(|(i, _)| *i == 1)
            .expect("the ground wall")
            .1
            .volume()
            .expect("volume");
        assert!(
            (ground - 1_255_225_000.0).abs() < 1e4,
            "ground volume {ground}"
        );
        // The raised wall: 4115 long to the neighbour's outer face, less the same triangle.
        let raised = solids
            .iter()
            .find(|(i, _)| *i == 0)
            .expect("the raised wall")
            .1
            .volume()
            .expect("volume");
        assert!(
            (raised - 2_497_225_000.0).abs() < 1e4,
            "raised volume {raised}"
        );
    }

    #[test]
    fn equal_walls_leave_the_wall_build_as_it_is() {
        let values = joint_values();
        let a = Joint {
            path: [[0.0, 0.0], [4.0, 0.0]],
            values: values.clone(),
            base: 0.0,
        };
        let b = Joint {
            path: [[4.0, 0.0], [4.0, 2.0]],
            values,
            base: 0.0,
        };
        assert!(
            corner_solids(&[a, b], &[false, false])
                .expect("solids")
                .is_empty()
        );
    }

    #[test]
    fn a_prism_needs_a_polygon() {
        assert!(prism(&[[0.0, 0.0], [1.0, 0.0]], 0.0, 10.0).is_err());
    }
}
