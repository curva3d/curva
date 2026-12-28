//! The top line of a wall under the solids above it (`top_line_under`): at each point along the
//! wall, the lowest cut through its path, so a wall under a sloped roof takes the roof's underside
//! as its top. Points are (s, h) in metres, the corners exact. Taken from the wall-follow work on
//! check/curtain-extend (the solver and its follow-up fixes, commits 640e922c5, 22481e8c9,
//! 3301545fe, f2cca7c76, cb24a21f2), with the object-level helpers left out.

//! Not yet wired: nothing calls `top_line_under` or reads a wall's `follows` yet; the wall's
//! `top_line` value is written by the commands commit, after this one.

use crate::convert::MM;
use curva_kernel::{Body, Curve, Point};

/// Slack on the wall's ends, in mm.
const EDGE: f64 = 1.0;
/// The model's tolerance, in mm: pieces and points this close are one.
const TOLERANCE: f64 = 0.01;
/// Sampling a curved piece stops when the length of its polyline changes by less than this.
const CONVERGED: f64 = 1e-4;
/// The most points sampled along one curved piece.
const MOST_SAMPLES: usize = 1 << 14;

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
        // A curve sampled as it is: closed only when its last point is its first, as a compound is.
        _ => {
            let mut points = sampled(curve);
            let closed = points.len() > 2 && gap(points[0], points[points.len() - 1]) <= TOLERANCE;
            if closed {
                points.pop();
            }
            (points, closed)
        }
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
            .filter(|p| p.s0 <= mid && mid <= p.s1 && p.at(mid) > a[2] + TOLERANCE)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A slab over x 0..`to`, y -500..500, its underside at `z`, 300 mm thick.
    fn slab(to: f64, z: f64) -> Body {
        Body::cuboid([-1000.0, -500.0, z], [to + 1000.0, 1000.0, 300.0]).unwrap()
    }

    /// A closed profile in the plane y = -500, extruded 1000 mm along y, as a roof or slab.
    fn prism(points: Vec<Point>) -> Body {
        let profile = Curve::polyline(points, true).unwrap();
        Body::extruded(&[profile], [0.0, 1.0, 0.0], 1000.0, true).unwrap()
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
        assert!(
            (line.last().unwrap()[0] - 4.0).abs() < 1e-9,
            "ends at the wall end"
        );
        assert!((line[0][1] - 3.0).abs() < 1e-9, "at the underside, 3 m");
    }

    /// A gable: its underside rises from 2 m at each eave to 3 m at the ridge, over x 0..6000.
    fn gable() -> Body {
        prism(vec![
            [0.0, -500.0, 2000.0],
            [3000.0, -500.0, 3000.0],
            [6000.0, -500.0, 2000.0],
            [6000.0, -500.0, 2300.0],
            [3000.0, -500.0, 3300.0],
            [0.0, -500.0, 2300.0],
        ])
    }

    #[test]
    fn a_wall_under_a_gable_gets_a_point_at_the_ridge() {
        let line = top_line_under(&[gable()], [0.0, 0.0, 0.0], [6000.0, 0.0, 0.0], 2700.0)
            .expect("a line");
        // The ridge is at 3 m along the wall, 3 m high.
        assert!(
            line.iter()
                .any(|p| (p[0] - 3.0).abs() < 1e-6 && (p[1] - 3.0).abs() < 1e-6),
            "{line:?}"
        );
        assert!((height_at(&line, 0.0) - 2000.0).abs() < 1.0, "{line:?}");
    }

    #[test]
    fn a_wall_that_sticks_out_past_the_roof_keeps_its_own_height_there() {
        // The wall runs from x -1000 to 7000; the gable covers x 0..6000 only.
        let line = top_line_under(&[gable()], [-1000.0, 0.0, 0.0], [7000.0, 0.0, 0.0], 2700.0)
            .expect("a line");
        assert!((height_at(&line, 500.0) - 2700.0).abs() < 1.0, "{line:?}");
        assert!((height_at(&line, 7500.0) - 2700.0).abs() < 1.0, "{line:?}");
    }
}

#[cfg(test)]
mod base_and_arc_tests {
    use super::*;

    /// A slab over x 0..`to`, y -500..500, its underside at `z`, 300 mm thick.
    fn slab(to: f64, z: f64) -> Body {
        Body::cuboid([-1000.0, -500.0, z], [to + 1000.0, 1000.0, 300.0]).unwrap()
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

    #[test]
    fn a_ground_slab_under_the_base_does_not_set_the_top_to_zero() {
        // A ground slab from -300 to 0 mm, under a wall standing at 0, and a roof's underside at
        // 3000 mm over the same wall: the roof is the top, not the ground.
        let solids = [slab(5000.0, -300.0), slab(5000.0, 3000.0)];
        let line =
            top_line_under(&solids, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], 2700.0).expect("a line");
        assert!((height_at(&line, 2000.0) - 3000.0).abs() < 1.0, "{line:?}");
    }

    #[test]
    fn an_open_arc_is_not_closed_by_a_chord() {
        // A quarter arc, open: its last point is not its first, so no chord back is added.
        let arc = Curve::arc(
            [0.0, 0.0, 0.0],
            [1000.0, 0.0, 0.0],
            [0.0, 1000.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .expect("an arc");
        let (points, closed) = vertices(&arc);
        assert!(!closed, "{points:?}");
        assert!(
            gap(points[0], points[points.len() - 1]) > TOLERANCE,
            "{points:?}"
        );
    }
}
