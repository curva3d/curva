//! Closed curves that are smooth all the way round, by their periodic control points (#887). Curva
//! keeps them clamped at their seam, as any NURBS curve; their points are shown and moved as Rhino's
//! periodic curves have them, one for each span and none of them special, and going either way
//! leaves the shape as it is.

use crate::measure::clamp_span;
use crate::{Curve, KernelError, Point, Spline, gap};

/// How far apart the two sides of the seam may put a point, against the curve's size, and still
/// be one smooth curve; and against how far from the origin it lies, for what numbers can hold.
const SMOOTH: f64 = 1e-8;
const HELD: f64 = 1e-13;

/// A closed curve's periodic form.
pub(crate) struct Periodic {
    pub(crate) degree: usize,
    /// The knots of its whole turn, the first and last of them its seam.
    knots: Vec<f64>,
    /// Its control points, the first the one whose reach ends soonest after the seam.
    pub(crate) points: Vec<Point>,
}

/// The control point that the piece of `spline` over the knots `span` and `span + 1` has for the
/// knots `at`, one for each degree (its polar form).
fn polar(spline: &Spline, span: usize, at: &[f64]) -> Point {
    let p = spline.degree;
    let mut d: Vec<Point> = spline.points[span - p..=span]
        .iter()
        .map(|q| [q[0] / q[3], q[1] / q[3], q[2] / q[3]])
        .collect();
    for (done, u) in at.iter().enumerate() {
        for j in (done + 1..=p).rev() {
            let low = spline.knots[j + span - p];
            let high = spline.knots[j + span - done];
            let a = (u - low) / (high - low);
            d[j] = std::array::from_fn(|k| (1.0 - a) * d[j - 1][k] + a * d[j][k]);
        }
    }
    d[p]
}

impl Periodic {
    /// The periodic form of a closed curve, if it has one: not weighted, and as smooth across its
    /// seam as at any knot.
    pub(crate) fn of(curve: &Curve) -> Option<Self> {
        let Curve::Nurbs {
            degree, weights, ..
        } = curve
        else {
            return None;
        };
        if *degree < 2 || weights.iter().any(|w| (w - weights[0]).abs() > 1e-12) {
            return None;
        }
        let spline = Spline::of(curve).ok()?.clamped().ok()?;
        let (p, held) = (*degree, spline.points.len());
        // One point for each span of the turn, `p` fewer than the clamped curve has.
        let count = held.checked_sub(p)?;
        if count <= p {
            return None;
        }
        let (from, to) = (spline.knots[p], spline.knots[held]);
        let knots: Vec<f64> = spline.knots[p..=held]
            .iter()
            .map(|u| (u - from) / (to - from))
            .collect();
        let spline = spline.reparameterized(0.0, 1.0);
        let flat = |q: [f64; 4]| [q[0] / q[3], q[1] / q[3], q[2] / q[3]];
        let corner = flat(spline.points[0]);
        let size = spline.points.iter().map(|q| gap(flat(*q), corner));
        let away = gap(corner, [0.0; 3]);
        let near = SMOOTH * size.fold(0.0, f64::max) + HELD * away;
        if gap(corner, flat(spline.points[held - 1])) > near {
            return None;
        }
        let round = Round { knots: &knots };
        let mut points = Vec::with_capacity(count);
        // Those whose knots reach over the seam, as its two sides give them, then the rest.
        for first in -(p as i64) + 1..=0 {
            let before: Vec<f64> = (0..p as i64).map(|k| round.knot(first + k)).collect();
            let after: Vec<f64> = before.iter().map(|u| u + round.turn()).collect();
            let point = polar(&spline, p, &before);
            if gap(point, polar(&spline, held - 1, &after)) > near {
                return None;
            }
            points.push(point);
        }
        points.extend((p..count).map(|index| flat(spline.points[index])));
        Some(Self {
            degree: p,
            knots,
            points,
        })
    }

    /// The same curve starting at the knot nearest `u`, of a turn from 0 to 1.
    pub(crate) fn turned_to_knot(&self, u: f64) -> Result<Curve, KernelError> {
        let away = |index: &usize| (self.knots[*index] - u).abs();
        let first = (0..self.points.len())
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .unwrap_or(0);
        let round = Round { knots: &self.knots };
        let mut points = self.points.clone();
        points.rotate_left(first);
        let turned = Self {
            degree: self.degree,
            knots: (0..self.knots.len())
                .map(|k| round.knot((first + k) as i64))
                .collect(),
            points: Vec::new(),
        };
        turned.with_points(points)
    }

    /// The same curve with other control points, as many as it has.
    pub(crate) fn with_points(&self, mut points: Vec<Point>) -> Result<Curve, KernelError> {
        let (p, count) = (self.degree as i64, points.len() as i64);
        points.extend_from_within(..self.degree);
        let round = Round { knots: &self.knots };
        let knots = (-p..=count + p).map(|k| round.knot(k)).collect();
        let (start, end) = (round.knot(0), round.knot(count));
        let (knots, points) = clamp_span(self.degree, knots, points, start, end);
        Curve::nurbs(self.degree, knots, points, Vec::new())
    }
}

/// Knots going round and round.
struct Round<'a> {
    knots: &'a [f64],
}

impl Round<'_> {
    fn turn(&self) -> f64 {
        self.knots[self.knots.len() - 1] - self.knots[0]
    }

    fn knot(&self, index: i64) -> f64 {
        let count = self.knots.len() as i64 - 1;
        self.knots[index.rem_euclid(count) as usize] + index.div_euclid(count) as f64 * self.turn()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Point, b: Point) {
        assert!(gap(a, b) < 1e-3, "{a:?} against {b:?}");
    }

    /// Rhino 8, -Rebuild of a circle of radius 5 to 8 points at degree 3 (#887).
    #[test]
    fn a_rebuilt_circle_has_rhinos_points_and_stays_smooth_when_one_moves() {
        let circle = Curve::circle([0.0; 3], 5.0).unwrap();
        let made = circle.rebuilt(8, 3, false).unwrap();
        let mut points = made.control_points().unwrap();
        let (a, b) = (3.918, 5.541);
        let rhino = [
            [a, -a],
            [b, 0.0],
            [a, a],
            [0.0, b],
            [-a, a],
            [-b, 0.0],
            [-a, -a],
            [0.0, -b],
        ];
        assert_eq!(points.len(), 8);
        for (point, [x, y]) in points.iter().zip(rhino) {
            near(*point, [x, y, 0.0]);
        }
        points[1][0] += 2.0;
        let moved = made.with_control_points(points.clone()).unwrap();
        let length = moved.length().unwrap();
        assert!((length - 33.023_025).abs() < 1e-3, "{length}");
        for (held, moved) in points.iter().zip(moved.control_points().unwrap()) {
            assert!(gap(*held, moved) < 1e-9);
        }
        let spline = Spline::of(&moved).unwrap();
        let (from, to) = spline.domain();
        // `derivative` is a difference to one side at the ends, so only about so exact.
        assert!(gap(spline.derivative(from), spline.derivative(to)) < 1e-2);
    }

    #[test]
    fn going_either_way_keeps_the_shape_with_uneven_knots_too() {
        let points: Vec<Point> = (0..7)
            .map(|i| {
                let turn = std::f64::consts::TAU * f64::from(i) / 7.0;
                let reach = 4.0 + f64::from(i % 3);
                [reach * turn.cos(), reach * turn.sin(), f64::from(i % 2)]
            })
            .collect();
        for degree in 2..=5 {
            let even = Curve::control_point(points.clone(), degree, true).unwrap();
            let periodic = Periodic {
                degree,
                knots: vec![0.0, 1.0, 1.5, 3.0, 4.0, 4.2, 5.0, 7.0],
                points: points.clone(),
            };
            let uneven = periodic.with_points(points.clone()).unwrap();
            for curve in [even, uneven] {
                let found = curve.control_points().unwrap();
                assert_eq!(found.len(), points.len(), "degree {degree}");
                for (a, b) in found.iter().zip(&points) {
                    assert!(gap(*a, *b) < 1e-9, "degree {degree}");
                }
                let again = curve.with_control_points(found).unwrap();
                let (one, two) = (curve.sample().unwrap(), again.sample().unwrap());
                assert!(one.iter().zip(&two).all(|(a, b)| gap(*a, *b) < 1e-9));
            }
        }
    }

    #[test]
    fn a_closed_curve_with_a_corner_keeps_its_own_points() {
        let points = vec![
            [0.0; 3],
            [4.0, 0.0, 0.0],
            [4.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
            [-2.0, 2.0, 0.0],
            [0.0; 3],
        ];
        let drop = Curve::control_point(points, 3, false).unwrap();
        assert!(Periodic::of(&drop).is_none());
        assert_eq!(drop.control_points().unwrap().len(), 5);
        // A circle's own points are weighted, and stay as they are.
        assert!(Periodic::of(&Curve::circle([0.0; 3], 2.0).unwrap()).is_none());
    }
}
