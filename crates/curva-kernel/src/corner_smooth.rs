//! Fillets and chamfers with a NURBS curve on one side or both (#845, measured in Rhino 8). The
//! corner is where the two meet, each carried on towards it if it stops short: NURBS curves as
//! Rhino's `ExtendOtherCurvesBy` says, arcs as `ExtendArcsBy` says, lines straight on. The fillet's
//! arc is found by Newton's method, its centre lying on both curves moved out by the radius.

use crate::fillet::{end_segment, rebuilt};
use crate::{ArcReach, Chamfered, Curve, KernelError, Point, Spline};
use crate::{cross, crossings, dot, gap, sub, unit};

/// How a NURBS curve that stops short of the corner is carried on to it, as Rhino's
/// `ExtendOtherCurvesBy` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherReach {
    /// Straight along its end tangent: a line and the curve, joined.
    Line,
    /// As the polynomial of its end span goes on: still one curve.
    Smooth,
}

/// How curves that stop short of the corner are carried on to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    /// Arcs, as `ExtendArcsBy` says.
    pub arcs: ArcReach,
    /// NURBS curves and the other smooth kinds, as `ExtendOtherCurvesBy` says.
    pub others: OtherReach,
}

/// How near a point must be, in millimetres, to count as on a curve or on the curves' plane.
const ON: f64 = 1e-6;

fn bad(why: &str) -> KernelError {
    KernelError(why.to_owned())
}

fn plus(p: Point, direction: Point, amount: f64) -> Point {
    std::array::from_fn(|i| p[i] + direction[i] * amount)
}

fn length_of(v: Point) -> f64 {
    dot(v, v).sqrt()
}

/// Whether a curve is one of the smooth kinds worked with here rather than by its exact shape.
pub(crate) fn is_smooth(curve: &Curve) -> bool {
    matches!(curve, Curve::Nurbs { .. } | Curve::Interpolated { .. })
}

/// How far `p` is from `curve`.
fn off(curve: &Curve, p: Point) -> f64 {
    curve.closest_point(p).map_or(f64::INFINITY, |q| gap(p, q))
}

/// `curve` carried on by about `length` past its start or its end, as `reach` says for its kind.
fn carried_on(
    curve: &Curve,
    at_start: bool,
    length: f64,
    reach: Reach,
) -> Result<Curve, KernelError> {
    // Worked on running towards the end carried on, and turned back afterwards.
    let forward = if at_start {
        curve.reversed()
    } else {
        curve.clone()
    };
    let carried = match forward {
        Curve::Line { start, end } => {
            let along = unit(sub(end, start)).ok_or_else(|| bad("that line has no length"))?;
            Curve::line(start, plus(end, along, length))?
        }
        Curve::Arc {
            centre,
            radius,
            x,
            y,
            ..
        } if reach.arcs == ArcReach::Arc => Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep: std::f64::consts::TAU - 1e-6,
        },
        smooth if reach.others == OtherReach::Smooth && is_smooth(&smooth) => {
            let spline = Spline::of(&smooth)?;
            let (_, end) = spline.domain();
            let speed = length_of(spline.derivative(end));
            if speed <= ON {
                return Err(bad("that curve has no direction at its end"));
            }
            spline.extended_end(length / speed).to_curve()?
        }
        other => {
            let spline = Spline::of(&other)?;
            let (_, end) = spline.domain();
            let tip = spline.point(end);
            let along = unit(spline.derivative(end))
                .ok_or_else(|| bad("that curve has no direction at its end"))?;
            Curve::compound(vec![other, Curve::line(tip, plus(tip, along, length))?])?
        }
    };
    Ok(if at_start {
        carried.reversed()
    } else {
        carried
    })
}

/// The start and end of a curve.
fn ends(curve: &Curve) -> Result<(Point, Point), KernelError> {
    let path = curve.sample()?;
    match (path.first(), path.last()) {
        (Some(first), Some(last)) => Ok((*first, *last)),
        _ => Err(bad("an empty curve")),
    }
}

/// Whether `curve`'s start is nearer `other` than its end is.
fn start_nearer(curve: &Curve, other: &Curve) -> Result<bool, KernelError> {
    let (start, end) = ends(curve)?;
    Ok(off(other, start) < off(other, end))
}

/// How far a curve may need carrying on: across both curves and then some.
fn reach_length(a: &Curve, b: &Curve, radius: f64) -> Result<f64, KernelError> {
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in a.sample()?.into_iter().chain(b.sample()?) {
        for i in 0..3 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    Ok(gap(low, high) + 4.0 * radius)
}

/// Where the two meet: of the points where they cross, each carried on towards the other, the one
/// nearest both as they are.
fn corner_of(a: &Curve, b: &Curve, length: f64, reach: Reach) -> Result<Point, KernelError> {
    let carried_a = carried_on(a, start_nearer(a, b)?, length, reach)?;
    let carried_b = carried_on(b, start_nearer(b, a)?, length, reach)?;
    crossings(&carried_a, &carried_b)?
        .into_iter()
        .min_by(|p, q| (off(a, *p) + off(b, *p)).total_cmp(&(off(a, *q) + off(b, *q))))
        .ok_or_else(|| bad("those curves do not meet"))
}

/// One side of the corner: the curve, carried on to the corner if it stops short of it, with the
/// parameters of the corner on it and which way along it the side picked lies.
struct Side {
    curve: Curve,
    spline: Spline,
    corner: f64,
    way: f64,
    pick: Point,
}

impl Side {
    fn new(
        original: &Curve,
        pick: Point,
        corner: Point,
        length: f64,
        reach: Reach,
    ) -> Result<Self, KernelError> {
        let curve = if off(original, corner) <= ON {
            original.clone()
        } else {
            let (start, end) = ends(original)?;
            carried_on(
                original,
                gap(start, corner) < gap(end, corner),
                length,
                reach,
            )?
        };
        let spline = Spline::of(&curve)?;
        let at = spline.closest(corner);
        let way = if spline.closest(pick) >= at {
            1.0
        } else {
            -1.0
        };
        Ok(Self {
            curve,
            spline,
            corner: at,
            way,
            pick,
        })
    }

    fn point(&self, u: f64) -> Point {
        self.spline.point(u)
    }

    fn tangent(&self, u: f64) -> Result<Point, KernelError> {
        unit(self.spline.derivative(u)).ok_or_else(|| bad("that curve has no direction there"))
    }

    /// The direction from the corner along the side picked.
    fn leaving(&self) -> Result<Point, KernelError> {
        Ok(self.tangent(self.corner)?.map(|v| v * self.way))
    }

    /// The parameter `reach` along the side picked from the corner, kept within the curve.
    fn ahead(&self, reach: f64) -> f64 {
        let speed = length_of(self.spline.derivative(self.corner)).max(ON);
        let (low, high) = self.spline.domain();
        (self.corner + self.way * reach / speed).clamp(low, high)
    }

    /// Whether `u` lies on the side picked, past the corner.
    fn beyond_corner(&self, u: f64) -> bool {
        (u - self.corner) * self.way > 0.0
    }

    /// What is kept: the curve cut at `at`, the piece the pick is on.
    fn kept(&self, at: Point) -> Result<Curve, KernelError> {
        let pieces = self.curve.cut_at(&[at])?;
        pieces
            .into_iter()
            .map(|piece| (off(&piece, self.pick), piece))
            .min_by(|(x, _), (y, _)| x.total_cmp(y))
            .map(|(_, piece)| piece)
            .ok_or_else(|| bad("nothing is left of that curve"))
    }
}

/// The plane the two sides lie on, as its normal, turning from the first side to the second;
/// refused unless both curves lie on it.
fn shared_plane(a: &Side, b: &Side, corner: Point) -> Result<Point, KernelError> {
    let normal = unit(cross(a.leaving()?, b.leaving()?))
        .ok_or_else(|| bad("those curves meet without a corner"))?;
    for side in [a, b] {
        if side
            .curve
            .sample()?
            .into_iter()
            .any(|p| dot(sub(p, corner), normal).abs() > ON)
        {
            return Err(bad("those curves share no plane"));
        }
    }
    Ok(normal)
}

/// Solves the two-by-two system `[a b] x = r` by Cramer's rule.
fn solved(a: [f64; 2], b: [f64; 2], r: [f64; 2]) -> Option<[f64; 2]> {
    let det = a[0] * b[1] - a[1] * b[0];
    if det.abs() < 1e-300 {
        return None;
    }
    Some([
        (r[0] * b[1] - r[1] * b[0]) / det,
        (a[0] * r[1] - a[1] * r[0]) / det,
    ])
}

/// Where a circle of `radius` touches both sides, on the side of each that the other leaves
/// towards: the parameters on each, found by Newton's method from where it would touch two lines
/// leaving the corner.
fn touching(a: &Side, b: &Side, radius: f64, normal: Point) -> Result<(f64, f64), KernelError> {
    let (la, lb) = (a.leaving()?, b.leaving()?);
    let toward_b = dot(cross(normal, a.tangent(a.corner)?), lb).signum();
    let toward_a = dot(cross(normal, b.tangent(b.corner)?), la).signum();
    let axes = (la, cross(normal, la));
    // The gap between the centres each side gives, in the plane.
    let miss = |u: f64, v: f64| -> Result<[f64; 2], KernelError> {
        let ca = plus(a.point(u), cross(normal, a.tangent(u)?), toward_b * radius);
        let cb = plus(b.point(v), cross(normal, b.tangent(v)?), toward_a * radius);
        let d = sub(ca, cb);
        Ok([dot(d, axes.0), dot(d, axes.1)])
    };
    let half = dot(la, lb).clamp(-1.0, 1.0).acos() / 2.0;
    let start = radius / half.tan();
    let (mut u, mut v) = (a.ahead(start), b.ahead(start));
    let size = |m: [f64; 2]| m[0].hypot(m[1]);
    let step_of = |side: &Side| {
        let (low, high) = side.spline.domain();
        (high - low) * 1e-7
    };
    let (hu, hv) = (step_of(a), step_of(b));
    let mut now = miss(u, v)?;
    for _ in 0..100 {
        if size(now) <= 1e-11 {
            break;
        }
        let (u0, u1, v0, v1) = (
            miss(u + hu, v)?,
            miss(u - hu, v)?,
            miss(u, v + hv)?,
            miss(u, v - hv)?,
        );
        let du = [(u0[0] - u1[0]) / (2.0 * hu), (u0[1] - u1[1]) / (2.0 * hu)];
        let dv = [(v0[0] - v1[0]) / (2.0 * hv), (v0[1] - v1[1]) / (2.0 * hv)];
        let Some([su, sv]) = solved(du, dv, [-now[0], -now[1]]) else {
            break;
        };
        // Halved until it helps, so a long first step cannot run off the curves.
        let mut scale = 1.0;
        loop {
            let (nu, nv) = (u + scale * su, v + scale * sv);
            let next = miss(nu, nv)?;
            if size(next) < size(now) || scale < 1e-6 {
                (u, v, now) = (nu, nv, next);
                break;
            }
            scale /= 2.0;
        }
    }
    if size(now) > 1e-8 || !a.beyond_corner(u) || !b.beyond_corner(v) {
        return Err(bad("those curves cannot be rounded at that radius"));
    }
    Ok((u, v))
}

/// Both sides of the corner between two curves, at least one of them NURBS, with the polyline
/// each came from, if any, to put back afterwards.
fn sides(
    (first, first_pick): (&Curve, Point),
    (second, second_pick): (&Curve, Point),
    radius: f64,
    reach: Reach,
) -> Result<(Side, Side, Point), KernelError> {
    let length = reach_length(first, second, radius)?;
    let corner = corner_of(first, second, length, reach)?;
    let a = Side::new(first, first_pick, corner, length, reach)?;
    let b = Side::new(second, second_pick, corner, length, reach)?;
    Ok((a, b, corner))
}

/// Rounds the corner between two curves, at least one of them NURBS, as Rhino's Fillet does
/// (#845): the two kept parts, then the arc unless `radius` is zero, when both are carried to the
/// corner itself.
pub(crate) fn fillet_smooth(
    (first, first_pick): (&Curve, Point),
    (second, second_pick): (&Curve, Point),
    radius: f64,
    reach: Reach,
) -> Result<Vec<Curve>, KernelError> {
    let (line_a, rest_a) = end_segment(first, first_pick)?;
    let (line_b, rest_b) = end_segment(second, second_pick)?;
    let (a, b, corner) = sides((&line_a, first_pick), (&line_b, second_pick), radius, reach)?;
    let normal = shared_plane(&a, &b, corner)?;
    if radius == 0.0 {
        return Ok(vec![
            rebuilt(a.kept(corner)?, rest_a)?,
            rebuilt(b.kept(corner)?, rest_b)?,
        ]);
    }
    let (u, v) = touching(&a, &b, radius, normal)?;
    let (touch_a, touch_b) = (a.point(u), b.point(v));
    let toward_b = dot(cross(normal, a.tangent(u)?), b.leaving()?).signum();
    let centre = plus(touch_a, cross(normal, a.tangent(u)?), toward_b * radius);
    let x = unit(sub(touch_a, centre)).ok_or_else(|| bad("that radius is too small"))?;
    let turn = unit(cross(sub(touch_a, centre), sub(touch_b, centre))).unwrap_or(normal);
    let arc = Curve::arc(centre, touch_a, touch_b, x, cross(turn, x))?;
    Ok(vec![
        rebuilt(a.kept(touch_a)?, rest_a)?,
        rebuilt(b.kept(touch_b)?, rest_b)?,
        arc,
    ])
}

/// The point on a side `distance` from the corner in a straight line: the first such point along
/// the side picked.
fn at_distance(side: &Side, corner: Point, distance: f64) -> Result<Point, KernelError> {
    let (low, high) = side.spline.domain();
    let end = if side.way > 0.0 { high } else { low };
    let far = |u: f64| gap(side.point(u), corner) >= distance;
    const STEPS: usize = 512;
    let mut before = side.corner;
    for i in 1..=STEPS {
        let u = side.corner + (end - side.corner) * i as f64 / STEPS as f64;
        if far(u) {
            let (mut near, mut past) = (before, u);
            for _ in 0..100 {
                let middle = (near + past) / 2.0;
                if far(middle) {
                    past = middle;
                } else {
                    near = middle;
                }
            }
            return Ok(side.point(past));
        }
        before = u;
    }
    Err(bad("that distance is too large for those curves"))
}

/// Cuts the corner between two curves, at least one of them NURBS, with a straight line, each
/// distance measured in a straight line from the corner as Rhino's Chamfer does (#845).
pub(crate) fn chamfer_smooth(
    (first, first_pick, first_distance): (&Curve, Point, f64),
    (second, second_pick, second_distance): (&Curve, Point, f64),
    reach: Reach,
) -> Result<Chamfered, KernelError> {
    if !(first_distance > 0.0 && second_distance > 0.0) {
        return Err(bad("the distances must be more than zero"));
    }
    let (line_a, rest_a) = end_segment(first, first_pick)?;
    let (line_b, rest_b) = end_segment(second, second_pick)?;
    let most = first_distance.max(second_distance);
    let (a, b, corner) = sides((&line_a, first_pick), (&line_b, second_pick), most, reach)?;
    shared_plane(&a, &b, corner)?;
    let cut_a = at_distance(&a, corner, first_distance)?;
    let cut_b = at_distance(&b, corner, second_distance)?;
    Ok(Chamfered {
        first: rebuilt(a.kept(cut_a)?, rest_a)?,
        second: rebuilt(b.kept(cut_b)?, rest_b)?,
        across: Curve::line(cut_a, cut_b)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE_TO_CORNER: Reach = Reach {
        arcs: ArcReach::Arc,
        others: OtherReach::Line,
    };
    const SMOOTHLY: Reach = Reach {
        arcs: ArcReach::Arc,
        others: OtherReach::Smooth,
    };

    fn nurbs(points: &[[f64; 2]]) -> Curve {
        let points: Vec<Point> = points.iter().map(|p| [p[0], p[1], 0.0]).collect();
        Curve::nurbs(
            3,
            vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            points,
            Vec::new(),
        )
        .unwrap()
    }

    /// Rhino's example: the cubic through the control points 0,0 1,3 4,5 8,6.
    fn bend() -> Curve {
        nurbs(&[[0.0, 0.0], [1.0, 3.0], [4.0, 5.0], [8.0, 6.0]])
    }

    /// The point at `t` of a single cubic span.
    fn on_bend(t: f64) -> Point {
        Spline::of(&bend()).unwrap().point(t)
    }

    fn line() -> Curve {
        Curve::line([-10.0, 0.0, 0.0], [0.0, 0.0, 0.0]).unwrap()
    }

    /// The bend from a fifth of the way along its parameter: it stops short of the line.
    fn short_bend() -> Curve {
        bend().cut_at(&[on_bend(0.2)]).unwrap().pop().unwrap()
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 2e-6
    }

    /// Each curve's length, start and end, rounded as Rhino prints them.
    fn summary(curves: &[Curve]) -> Vec<(f64, [f64; 2], [f64; 2])> {
        curves
            .iter()
            .map(|c| {
                let (s, e) = ends(c).unwrap();
                (c.length().unwrap(), [s[0], s[1]], [e[0], e[1]])
            })
            .collect()
    }

    fn assert_lengths(curves: &[Curve], expected: &[f64]) {
        let got: Vec<f64> = curves.iter().map(|c| c.length().unwrap()).collect();
        assert_eq!(got.len(), expected.len(), "{got:?}");
        for (g, e) in got.iter().zip(expected) {
            assert!(near(*g, *e), "{got:?} against {expected:?}");
        }
    }

    #[test]
    fn a_line_and_a_nurbs_curve_round_as_in_rhino() {
        // Rhino 8 (#845): Radius=1, the line clicked at -5,0 and the bend half way along.
        let made = fillet_smooth(
            (&line(), [-5.0, 0.0, 0.0]),
            (&bend(), on_bend(0.5)),
            1.0,
            LINE_TO_CORNER,
        )
        .unwrap();
        assert_lengths(&made, &[9.315_729, 9.795_852, 1.154_574]);
        assert!(
            matches!(made[0], Curve::Line { .. }),
            "{:?}",
            summary(&made)
        );
        assert!(
            matches!(made[1], Curve::Nurbs { .. }),
            "{:?}",
            summary(&made)
        );
        let (_, line_end) = ends(&made[0]).unwrap();
        let (bend_start, _) = ends(&made[1]).unwrap();
        assert!(near(line_end[0], -0.684_27) && near(bend_start[1], 0.595_69));
        // Clicked the other way round, the same.
        let turned = fillet_smooth(
            (&bend(), on_bend(0.5)),
            (&line(), [-5.0, 0.0, 0.0]),
            1.0,
            LINE_TO_CORNER,
        )
        .unwrap();
        assert_lengths(&turned, &[9.795_852, 9.315_729, 1.154_574]);
        // Radius=2.
        let two = fillet_smooth(
            (&line(), [-5.0, 0.0, 0.0]),
            (&bend(), on_bend(0.5)),
            2.0,
            LINE_TO_CORNER,
        )
        .unwrap();
        assert_lengths(&two, &[8.691_709, 9.283_189, 2.158_859]);
    }

    #[test]
    fn a_line_and_a_nurbs_curve_are_chamfered_as_in_rhino() {
        let done = chamfer_smooth(
            (&line(), [-5.0, 0.0, 0.0], 1.0),
            (&bend(), on_bend(0.5), 1.0),
            LINE_TO_CORNER,
        )
        .unwrap();
        assert_lengths(
            &[done.first, done.second, done.across],
            &[9.0, 9.433_858, 1.664_607],
        );
    }

    #[test]
    fn a_nurbs_curve_that_stops_short_is_carried_on_as_in_rhino() {
        // ExtendOtherCurvesBy=Line: a line along its start tangent, and the curve: one compound.
        let made = fillet_smooth(
            (&line(), [-5.0, 0.0, 0.0]),
            (&short_bend(), [5.0, 5.6, 0.0]),
            1.0,
            LINE_TO_CORNER,
        )
        .unwrap();
        assert_lengths(&made, &[9.164_122, 10.052_222, 0.975_727]);
        assert!(
            matches!(made[1], Curve::Compound { .. }),
            "{:?}",
            summary(&made)
        );
        let done = chamfer_smooth(
            (&line(), [-5.0, 0.0, 0.0], 1.0),
            (&short_bend(), [5.0, 5.6, 0.0], 1.0),
            LINE_TO_CORNER,
        )
        .unwrap();
        assert_lengths(
            &[done.first, done.second, done.across],
            &[8.694_769, 9.582_869, 1.766_673],
        );
        // Radius=0 carries both to the corner itself.
        let sharp = fillet_smooth(
            (&line(), [-5.0, 0.0, 0.0]),
            (&short_bend(), [5.0, 5.6, 0.0]),
            0.0,
            LINE_TO_CORNER,
        )
        .unwrap();
        assert_lengths(&sharp, &[9.694_769, 10.582_869]);
        // ExtendOtherCurvesBy=Smooth carries it on as its own polynomial: as the whole bend.
        let smooth = fillet_smooth(
            (&line(), [-5.0, 0.0, 0.0]),
            (&short_bend(), [5.0, 5.6, 0.0]),
            1.0,
            SMOOTHLY,
        )
        .unwrap();
        assert_lengths(&smooth, &[9.315_729, 9.795_852, 1.154_574]);
        assert!(
            matches!(smooth[1], Curve::Nurbs { .. }),
            "{:?}",
            summary(&smooth)
        );
        let done = chamfer_smooth(
            (&line(), [-5.0, 0.0, 0.0], 1.0),
            (&short_bend(), [5.0, 5.6, 0.0], 1.0),
            SMOOTHLY,
        )
        .unwrap();
        assert_lengths(
            &[done.first, done.second, done.across],
            &[9.0, 9.433_858, 1.664_607],
        );
    }

    #[test]
    fn two_nurbs_curves_that_cross_round_as_in_rhino() {
        let wave = nurbs(&[[-2.0, 4.0], [1.0, 1.0], [4.0, 3.0], [7.0, 0.0]]);
        let on_wave = Spline::of(&wave).unwrap().point(0.1);
        let made = fillet_smooth(
            (&bend(), on_bend(0.8)),
            (&wave, on_wave),
            1.0,
            LINE_TO_CORNER,
        )
        .unwrap();
        assert_lengths(&made, &[7.277_646, 3.090_313, 1.112_788]);
        let (wave_start, _) = ends(&made[1]).unwrap();
        assert!(near(wave_start[0], -2.0) && near(wave_start[1], 4.0));
    }

    #[test]
    fn a_line_held_as_a_nurbs_curve_rounds_into_an_arc_as_in_rhino() {
        let held = Curve::nurbs(
            1,
            vec![0.0, 0.0, 1.0, 1.0],
            vec![[-10.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
            Vec::new(),
        )
        .unwrap();
        let half = 0.5_f64.sqrt();
        let arc = Curve::arc(
            [5.0, 0.0, 0.0],
            [5.0, 5.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0],
        )
        .unwrap();
        let made = fillet_smooth(
            (&held, [-5.0, 0.0, 0.0]),
            (&arc, [5.0 - 5.0 * half, 5.0 * half, 0.0]),
            1.0,
            LINE_TO_CORNER,
        )
        .unwrap();
        assert_lengths(&made, &[9.083_92, 7.016_741, 1.403_348]);
        assert!(
            matches!(made[0], Curve::Nurbs { .. }),
            "{:?}",
            summary(&made)
        );
    }

    #[test]
    fn curves_on_different_planes_are_refused() {
        let lifted = Curve::line([-10.0, 0.0, 1.0], [0.0, 0.0, 0.0]).unwrap();
        let tilted = nurbs(&[[0.0, 0.0], [1.0, 3.0], [4.0, 5.0], [8.0, 6.0]]);
        assert!(
            fillet_smooth(
                (&lifted, [-5.0, 0.0, 0.5]),
                (&tilted, on_bend(0.5)),
                1.0,
                LINE_TO_CORNER
            )
            .is_err()
        );
    }
}
