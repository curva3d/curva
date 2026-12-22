//! A wall that follows the object above it (`WallExtend`): its top line is the underside of that
//! object, cut by the upright surface through the wall's path. Where the object covers the wall the
//! top is its underside; where it does not, the wall keeps its own height. A wall keeps its last top
//! line when the object goes, and a wall cannot follow an object whose own shape comes from it.
//!
//! The line is exact: its points are the corners of the cut, where two of its pieces cross, and
//! the ends and steps of the covered part. Only curved pieces are sampled, until the sampling
//! converges.

use crate::builder::scaled;
use crate::convert::MM;
use crate::levels::values_on_level;
use curva_document::opo::{PATH, TOP_LINE};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Curve, Point};
use serde_json::Value;

/// Slack on the wall's ends, in mm.
const EDGE: f64 = 1.0;
/// The model's tolerance, in mm: pieces and points this close are one.
const TOLERANCE: f64 = 0.01;
/// Sampling a curved piece stops when the length of its polyline changes by less than this.
const CONVERGED: f64 = 1e-4;
/// The most points sampled along one curved piece.
const MOST_SAMPLES: usize = 1 << 14;

/// Whether wall `wall` may follow object `object`: not itself, and not an opening in the wall or
/// an object that follows the wall, whose shape comes from the wall.
#[must_use]
pub fn can_follow(doc: &Document, wall: u64, object: u64) -> bool {
    object != wall
        && doc
            .opo_object(object)
            .is_some_and(|o| o.host.is_none() && o.follows != Some(wall))
}

/// The solids of object `id`'s built copy, in the model's unit; none when it is not built.
#[must_use]
pub fn solids_of(doc: &Document, id: u64) -> Vec<Body> {
    let Some(built) = doc.opo_object(id).and_then(|o| o.built) else {
        return Vec::new();
    };
    doc.definitions()
        .iter()
        .find(|d| d.id == built)
        .map(|copy| {
            copy.objects
                .iter()
                .filter_map(|o| match &o.shape {
                    Shape::Body(b) => Some(b.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The vertices of a section piece, in order: a line's ends, a polyline's points and a compound's
/// pieces' vertices, all exactly, and a curved piece sampled until the sampling converges. The
/// flag says whether it closes: a closed polyline, or a piece whose last point is its first.
fn vertices(curve: &Curve) -> (Vec<Point>, bool) {
    match curve {
        Curve::Line { start, end } => (vec![*start, *end], false),
        Curve::Polyline { points, closed } => (points.clone(), *closed),
        // A straight cut can come back as a degree-1 spline: its control points are its corners.
        Curve::Nurbs {
            degree: 1,
            points,
            weights,
            ..
        } if weights.is_empty() => {
            let mut points = points.clone();
            let closed = points.len() > 2 && gap(points[0], points[points.len() - 1]) <= TOLERANCE;
            if closed {
                points.pop();
            }
            (points, closed)
        }
        Curve::Compound { segments } => {
            let mut points: Vec<Point> = Vec::new();
            for segment in segments {
                for p in vertices(segment).0 {
                    if points.last().is_none_or(|q| gap(*q, p) > TOLERANCE) {
                        points.push(p);
                    }
                }
            }
            let closed = points.len() > 2 && gap(points[0], points[points.len() - 1]) <= TOLERANCE;
            if closed {
                points.pop();
            }
            (points, closed)
        }
        _ => (sampled(curve), true),
    }
}

/// The distance between two points, in the model's unit.
fn gap(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

/// Points along a curved piece, doubling their number until its length stops changing.
fn sampled(curve: &Curve) -> Vec<Point> {
    let mut count = 8;
    let mut last = f64::NAN;
    loop {
        let Ok(points) = curve.divided(count) else {
            return Vec::new();
        };
        let length: f64 = points
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum();
        if (length - last).abs() <= CONVERGED * length.max(1.0) || count >= MOST_SAMPLES {
            return points;
        }
        last = length;
        count *= 2;
    }
}

/// A piece of the cut in (s, z) in mm, from `s0` to `s1` (`s0 < s1`), with heights `z0` and `z1`.
#[derive(Clone, Copy)]
struct Piece {
    s0: f64,
    z0: f64,
    s1: f64,
    z1: f64,
}

impl Piece {
    fn at(self, s: f64) -> f64 {
        self.z0 + (s - self.s0) * (self.z1 - self.z0) / (self.s1 - self.s0)
    }
}

/// The top line a wall `a`–`b` (in mm) takes from the solids above it: the lowest cut through its
/// path at each point along it, above the wall's base `a[2]`; where the solids do not cover the
/// wall, the wall's own height `own`, in mm. Returned as OPO's top line: points (s, h) in metres,
/// the corners exact. None for a wall with no length.
#[must_use]
pub fn top_line_under(solids: &[Body], a: Point, b: Point, own: f64) -> Option<Vec<Point>> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length < EDGE {
        return None;
    }
    let along = [dx / length, dy / length, 0.0];
    // The upright surface through the path: its normal lies across the path, level.
    let across = [-along[1], along[0], 0.0];
    let pieces = cut_pieces(solids, a, along, across);
    let breaks = breakpoints(&pieces, length);
    let mut out: Vec<[f64; 2]> = Vec::new();
    for pair in breaks.windows(2) {
        let (b0, b1) = (pair[0], pair[1]);
        let mid = (b0 + b1) / 2.0;
        let lowest = pieces
            .iter()
            .filter(|p| p.s0 <= mid && mid <= p.s1)
            .min_by(|p, q| p.at(mid).total_cmp(&q.at(mid)));
        let height = |s: f64| match lowest {
            Some(p) => (p.at(s) - a[2]).max(0.0),
            None => own,
        };
        push_point(&mut out, [b0, height(b0)]);
        push_point(&mut out, [b1, height(b1)]);
    }
    let line = straight_out(out);
    Some(
        line.into_iter()
            .map(|[s, h]| [s / MM, h / MM, 0.0])
            .collect(),
    )
}

/// The pieces of the cut through the path of every solid, in mm along the path (s) and up (z),
/// without the vertical ones, which have no width along the wall.
fn cut_pieces(solids: &[Body], a: Point, along: Point, across: Point) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for solid in solids {
        let Ok(curves) = solid.section(a, across) else {
            continue;
        };
        for curve in &curves {
            let (points, closed) = vertices(curve);
            let project: Vec<(f64, f64)> = points
                .iter()
                .map(|p| ((p[0] - a[0]) * along[0] + (p[1] - a[1]) * along[1], p[2]))
                .collect();
            let mut pairs: Vec<((f64, f64), (f64, f64))> =
                project.windows(2).map(|w| (w[0], w[1])).collect();
            if closed && project.len() > 2 {
                pairs.push((project[project.len() - 1], project[0]));
            }
            for (p, q) in pairs {
                if (p.0 - q.0).abs() < TOLERANCE {
                    continue;
                }
                let (lo, hi) = if p.0 < q.0 { (p, q) } else { (q, p) };
                pieces.push(Piece {
                    s0: lo.0,
                    z0: lo.1,
                    s1: hi.0,
                    z1: hi.1,
                });
            }
        }
    }
    pieces
}

/// Where the envelope may change: the ends of the wall, the ends of each piece, and where two
/// pieces cross, each inside the wall.
fn breakpoints(pieces: &[Piece], length: f64) -> Vec<f64> {
    let mut breaks = vec![0.0, length];
    for piece in pieces {
        for s in [piece.s0, piece.s1] {
            if s > 0.0 && s < length {
                breaks.push(s);
            }
        }
    }
    for (i, p) in pieces.iter().enumerate() {
        for q in &pieces[i + 1..] {
            let (rp, rq) = (p.s1 - p.s0, q.s1 - q.s0);
            let (zp, zq) = (p.z1 - p.z0, q.z1 - q.z0);
            let denom = rp * zq - zp * rq;
            if denom.abs() < 1e-12 {
                continue;
            }
            let (ds, dz) = (q.s0 - p.s0, q.z0 - p.z0);
            let t = (ds * zq - dz * rq) / denom;
            let u = (ds * zp - dz * rp) / denom;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                let s = p.s0 + t * rp;
                if s > 0.0 && s < length {
                    breaks.push(s);
                }
            }
        }
    }
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|x, y| (*x - *y).abs() < 1e-7);
    breaks
}

/// Adds a point to the line, unless it is the one before.
fn push_point(out: &mut Vec<[f64; 2]>, p: [f64; 2]) {
    let same = out
        .last()
        .is_some_and(|q| (q[0] - p[0]).abs() < TOLERANCE && (q[1] - p[1]).abs() < TOLERANCE);
    if !same {
        out.push(p);
    }
}

/// Drops each point that lies on the straight line between the points on either side of it, so
/// only the corners and steps are left. A step (two points at one s) is kept.
fn straight_out(points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(points.len());
    for p in points {
        while out.len() >= 2 && on_line(out[out.len() - 2], out[out.len() - 1], p) {
            out.pop();
        }
        out.push(p);
    }
    out
}

/// Whether `b` lies on the line from `a` to `c`, within the model's tolerance, between them.
fn on_line(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    if !(a[0] < b[0] && b[0] < c[0]) {
        return false;
    }
    let (ds, dh) = (c[0] - a[0], c[1] - a[1]);
    let distance = ((ds * (b[1] - a[1]) - dh * (b[0] - a[0])) / ds.hypot(dh)).abs();
    distance <= TOLERANCE
}

/// The solids of object `target`, in millimetres.
fn solids_in_mm(doc: &Document, target: u64, unit: f64) -> Vec<Body> {
    solids_of(doc, target)
        .iter()
        .filter_map(|body| body.transformed(scaled(unit, 0.0)).ok())
        .collect()
}

/// The one height, in mm above `a[2]`, that the underside of `solids` has over the whole path
/// `a`–`b` (in mm). None when the solids do not cover the whole path or the underside is not flat,
/// so a sloped object or a partly covering one is refused.
#[must_use]
pub fn flat_under(solids: &[Body], a: Point, b: Point) -> Option<f64> {
    // Where the solids do not cover the path, the line takes -1 mm: a height no cover gives.
    let line = top_line_under(solids, a, b, -1.0)?;
    let heights: Vec<f64> = line.iter().map(|p| p[1] * MM).collect();
    let lowest = heights.iter().copied().fold(f64::MAX, f64::min);
    let highest = heights.iter().copied().fold(f64::MIN, f64::max);
    (lowest >= 0.0 && highest - lowest <= TOLERANCE).then(|| heights[0])
}

/// The flat height a curtain wall `wall` takes from object `target` (see [`flat_under`]), in mm
/// above its base. None when the object is not flat over the whole path, or not built.
#[must_use]
pub fn flat_height(doc: &Document, wall: u64, target: u64, unit: f64) -> Option<f64> {
    let path = doc.opo_object(wall)?.inputs.get(PATH)?;
    let [first, last] = path.as_slice() else {
        return None;
    };
    let scale = |p: &Point| p.map(|c| c * unit);
    let solids = solids_in_mm(doc, target, unit);
    if solids.is_empty() {
        return None;
    }
    flat_under(&solids, scale(first), scale(last))
}

/// The height a curtain wall has now when it follows an object: that object's flat underside.
/// None when it follows nothing or the object is gone, so the height it keeps stands.
#[must_use]
pub fn curtain_height(doc: &Document, wall: u64, unit: f64) -> Option<f64> {
    let target = doc.opo_object(wall)?.follows?;
    flat_height(doc, wall, target, unit)
}

/// The top line wall `wall` takes from the object it follows, in OPO's metres, for the document's
/// `unit`. None when the wall follows nothing, its object is gone or not built, or its path is not
/// a single straight piece (the only one the top line is worked out for).
#[must_use]
pub fn line_for(doc: &Document, wall: u64, unit: f64) -> Option<Vec<Point>> {
    let target = doc.opo_object(wall)?.follows?;
    line_between(doc, wall, target, unit)
}

/// The top line wall `wall` would take from object `target` now (see [`line_for`]), before any is
/// stored: what the extend command shows and keeps. None when the wall's path is not one straight
/// piece or `target` is not built.
#[must_use]
pub fn line_between(doc: &Document, wall: u64, target: u64, unit: f64) -> Option<Vec<Point>> {
    let object = doc.opo_object(wall)?;
    let path = object.inputs.get(PATH)?;
    let [first, last] = path.as_slice() else {
        return None;
    };
    let scale = |p: &Point| p.map(|c| c * unit);
    let (a, b) = (scale(first), scale(last));
    let solids: Vec<Body> = solids_of(doc, target)
        .iter()
        .filter_map(|body| body.transformed(scaled(unit, 0.0)).ok())
        .collect();
    if solids.is_empty() {
        return None;
    }
    // The wall's own height, as its values give it (on a level, the level's height), in metres.
    let levels = &doc.state().levels;
    let values = values_on_level(levels, unit, object.level, &object.values, first[2]);
    let own = values
        .get("unconnected_height")
        .and_then(Value::as_f64)
        .map_or(3000.0, |h| h * MM);
    top_line_under(&solids, a, b, own)
}

/// Each wall in `walls` with the top line it takes now (see [`line_for`]), in OPO's metres: `Some`
/// with the line, or `None` to keep the wall's last one.
#[must_use]
pub fn tops(doc: &Document, walls: &[u64], unit: f64) -> Vec<(u64, Option<Vec<Point>>)> {
    walls
        .iter()
        .map(|&wall| (wall, line_for(doc, wall, unit)))
        .collect()
}

/// The top line a wall keeps, if it has one, as OPO's input.
#[must_use]
pub fn kept(doc: &Document, wall: u64) -> Option<Vec<Point>> {
    doc.opo_object(wall)?.inputs.get(TOP_LINE).cloned()
}

/// The walls that follow an object in `stale`: they are out of date with it.
#[must_use]
pub fn followers_of(doc: &Document, stale: &[u64]) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .map(|object| object.id)
        .filter(|&id| {
            doc.opo_object(id)
                .and_then(|o| o.follows)
                .is_some_and(|followed| stale.contains(&followed))
        })
        .collect()
}

/// Puts wall `id`'s top line into its run `values`: the line it takes now (`tops`), or else the one
/// it keeps from before, when its object is gone.
pub fn with_top(
    doc: &Document,
    id: u64,
    tops: &[(u64, Option<Vec<Point>>)],
    values: &mut serde_json::Map<String, Value>,
) {
    let line = tops
        .iter()
        .find(|(wall, _)| *wall == id)
        .and_then(|(_, line)| line.clone())
        .or_else(|| kept(doc, id));
    if let Some(line) = line {
        values.insert(TOP_LINE.to_owned(), serde_json::json!(line));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::{Host, OpoObject};

    /// A slab over x 0..`to`, y -500..500, its underside at `z`, 300 mm thick.
    fn slab(to: f64, z: f64) -> Body {
        Body::cuboid([-1000.0, -500.0, z], [to + 1000.0, 1000.0, 300.0]).unwrap()
    }

    /// The heights of a top line's points, in mm.
    fn heights_mm(line: &[Point]) -> Vec<f64> {
        line.iter().map(|p| p[1] * MM).collect()
    }

    /// The height of the top line at `s` mm along the wall, in mm, from its straight pieces.
    fn height_at(line: &[Point], s: f64) -> f64 {
        line.windows(2)
            .find(|w| w[0][0] * MM <= s && s <= w[1][0] * MM && w[1][0] > w[0][0])
            .map(|w| {
                let t = (s / MM - w[0][0]) / (w[1][0] - w[0][0]);
                (w[0][1] + t * (w[1][1] - w[0][1])) * MM
            })
            .expect("the line covers s")
    }

    /// A closed profile in the plane y = -500, extruded 1000 mm along y, as a roof or slab.
    fn prism(points: Vec<Point>) -> Body {
        let profile = Curve::polyline(points, true).unwrap();
        Body::extruded(&[profile], [0.0, 1.0, 0.0], 1000.0, true).unwrap()
    }

    #[test]
    fn a_flat_slab_above_gives_a_flat_top_at_its_underside() {
        let line = top_line_under(
            &[slab(5000.0, 3000.0)],
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            2700.0,
        )
        .expect("a line");
        assert_eq!(line.len(), 2, "two corners: the ends");
        assert!((line[0][0]).abs() < 1e-9, "starts at the wall start");
        assert!(
            (line.last().unwrap()[0] - 4.0).abs() < 1e-9,
            "ends at the wall end"
        );
        for h in heights_mm(&line) {
            assert!((h - 3000.0).abs() < 0.01, "{h}");
        }
    }

    #[test]
    fn a_slab_over_part_of_the_wall_leaves_the_rest_at_its_own_height() {
        // The slab covers x from 2000 mm on: its underside 2400 mm, the wall's own 3000 mm before.
        let part = Body::cuboid([2000.0, -500.0, 2400.0], [4000.0, 1000.0, 300.0]).unwrap();
        let line =
            top_line_under(&[part], [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], 3000.0).expect("a line");
        assert!((height_at(&line, 1000.0) - 3000.0).abs() < 0.01);
        assert!((height_at(&line, 3000.0) - 2400.0).abs() < 0.01);
        // The step at 2000 mm is two points at one s.
        assert_eq!(
            line.iter()
                .filter(|p| (p[0] * MM - 2000.0).abs() < 0.01)
                .count(),
            2
        );
    }

    #[test]
    fn a_pitched_underside_is_followed_along_the_wall() {
        // A roof whose underside runs from 3000 mm at x = 0 up to 3500 mm at x = 4000 mm.
        let roof = prism(vec![
            [0.0, -500.0, 3000.0],
            [4000.0, -500.0, 3500.0],
            [4000.0, -500.0, 3800.0],
            [0.0, -500.0, 3300.0],
        ]);
        let line =
            top_line_under(&[roof], [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], 3000.0).expect("a line");
        assert!((height_at(&line, 0.0) - 3000.0).abs() < 0.01);
        assert!((height_at(&line, 2000.0) - 3250.0).abs() < 0.01);
        assert!((height_at(&line, 4000.0) - 3500.0).abs() < 0.01);
    }

    #[test]
    fn a_low_point_a_third_of_the_way_along_is_exact() {
        // The underside falls from 3600 mm to 3000 mm at a third of the length (1333.33 mm), then
        // rises to 3300 mm at the end: the corner at a third must be a point of the line.
        let third = 4000.0 / 3.0;
        let body = prism(vec![
            [0.0, -500.0, 3600.0],
            [third, -500.0, 3000.0],
            [4000.0, -500.0, 3300.0],
            [4000.0, -500.0, 3800.0],
            [0.0, -500.0, 3800.0],
        ]);
        let line =
            top_line_under(&[body], [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], 3000.0).expect("a line");
        assert!(
            (height_at(&line, third) - 3000.0).abs() < 0.01,
            "{}",
            height_at(&line, third)
        );
        assert!((height_at(&line, 0.0) - 3600.0).abs() < 0.01);
        assert!((height_at(&line, 4000.0) - 3300.0).abs() < 0.01);
    }

    #[test]
    fn a_flat_underside_gives_one_height_over_the_whole_path() {
        let height =
            flat_under(&[slab(5000.0, 3000.0)], [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]).expect("flat");
        assert!((height - 3000.0).abs() < 0.01, "{height}");
    }

    #[test]
    fn a_sloped_or_partly_covering_object_gives_no_flat_height() {
        let roof = prism(vec![
            [0.0, -500.0, 3000.0],
            [4000.0, -500.0, 3500.0],
            [4000.0, -500.0, 3800.0],
            [0.0, -500.0, 3300.0],
        ]);
        assert!(
            flat_under(&[roof], [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]).is_none(),
            "sloped"
        );
        let part = Body::cuboid([2000.0, -500.0, 2400.0], [4000.0, 1000.0, 300.0]).unwrap();
        assert!(
            flat_under(&[part], [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]).is_none(),
            "partly"
        );
    }

    #[test]
    fn a_wall_with_no_length_has_no_line() {
        assert!(top_line_under(&[slab(5000.0, 3000.0)], [0.0; 3], [0.0; 3], 3000.0).is_none());
    }

    #[test]
    fn a_wall_keeps_its_last_line_when_the_object_is_gone() {
        use curva_document::opo::TOP_LINE;
        let mut doc = Document::default();
        let last = vec![[0.0, 2.4, 0.0], [4.0, 2.4, 0.0]];
        let wall = doc.add_opo(
            OpoObject::new(crate::walls::WALL_TYPE)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]])
                .with_input(TOP_LINE, last.clone()),
        );
        doc.edit_opo(wall, |o| o.follows = Some(987_654));
        assert_eq!(line_for(&doc, wall, 1.0), None, "the object is not there");
        assert_eq!(kept(&doc, wall), Some(last), "the last line stays");
    }

    #[test]
    fn a_wall_cannot_follow_itself_or_an_opening_in_it() {
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new(crate::walls::WALL_TYPE));
        let door = doc.add_opo(OpoObject::new("door").hosted(Host::new(wall, 1000.0)));
        assert!(!can_follow(&doc, wall, wall), "not itself");
        assert!(!can_follow(&doc, wall, door), "not an opening in it");
        let other = doc.add_opo(OpoObject::new(crate::walls::WALL_TYPE));
        assert!(can_follow(&doc, wall, other));
    }
}
