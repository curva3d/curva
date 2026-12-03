//! Moving where a closed curve starts, as Rhino's `CrvSeam` does (#846, measured): the shape stays,
//! and so does the way it runs.

use crate::periodic::Periodic;
use crate::{Curve, KernelError, Point, Spline, cross, dot, gap, sub, unit};

/// How near a corner or joint a new start may be, in millimetres, and be that corner.
const AT_CORNER: f64 = 1e-6;
/// The same for a knot, against the whole turn.
const AT_KNOT: f64 = 1e-9;

fn not_closed() -> KernelError {
    KernelError("only a closed curve's seam can be moved".to_owned())
}

impl Curve {
    /// A closed curve starting at the point on it nearest `at`. A polyline or joined curve is cut
    /// there, its old start staying a corner or joint. A smooth one stays smooth: it starts at the
    /// nearest knot when `to_knots`, else it gets a knot there.
    pub fn with_seam_at(&self, at: Point, to_knots: bool) -> Result<Self, KernelError> {
        if !self.is_closed()? {
            return Err(not_closed());
        }
        match self {
            Self::Circle {
                centre,
                radius,
                x,
                y,
            } => {
                let normal = cross(*x, *y);
                let x = unit(sub(self.closest_point(at)?, *centre)).ok_or_else(not_closed)?;
                Ok(Self::Circle {
                    centre: *centre,
                    radius: *radius,
                    x,
                    y: cross(normal, x),
                })
            }
            Self::Polyline { points, .. } => {
                let on = self.closest_point(at)?;
                let mut points = points.clone();
                if points.len() > 1 && gap(points[0], points[points.len() - 1]) <= AT_CORNER {
                    points.pop();
                }
                if let Some(corner) = points.iter().position(|p| gap(*p, on) <= AT_CORNER) {
                    points.rotate_left(corner);
                } else {
                    let count = points.len();
                    let mut best = (f64::INFINITY, 0);
                    for index in 0..count {
                        let side = Self::line(points[index], points[(index + 1) % count])?;
                        let away = gap(side.closest_point(on)?, on);
                        if away < best.0 {
                            best = (away, index + 1);
                        }
                    }
                    points.insert(best.1, on);
                    points.rotate_left(best.1);
                }
                Self::polyline(points, true)
            }
            Self::Compound { segments } => joined_from(segments, self.closest_point(at)?),
            Self::Nurbs { .. } => smooth_from(self, at, to_knots),
            Self::Interpolated { .. } | Self::Arc { .. } => {
                smooth_from(&Spline::of(self)?.to_curve()?, at, to_knots)
            }
            Self::Line { .. } | Self::Point { .. } => Err(not_closed()),
        }
    }

    /// A closed curve run the other way, starting where it did.
    pub fn reversed_in_place(&self) -> Result<Self, KernelError> {
        let start = *self.sample()?.first().ok_or_else(not_closed)?;
        self.reversed().with_seam_at(start, false)
    }

    /// A closed curve lined up with another, as `CrvSeam` does with two: running the same way
    /// round, from the point nearest the other's start.
    pub fn seam_aligned_to(&self, other: &Self, to_knots: bool) -> Result<Self, KernelError> {
        let opposite = dot(turning(self)?, turning(other)?) < 0.0;
        let start = *other.sample()?.first().ok_or_else(not_closed)?;
        if opposite {
            self.reversed().with_seam_at(start, to_knots)
        } else {
            self.with_seam_at(start, to_knots)
        }
    }
}

/// The way a closed curve runs round: the normal it turns counterclockwise about, by its area.
fn turning(curve: &Curve) -> Result<Point, KernelError> {
    let path = curve.sample()?;
    let mut sum = [0.0; 3];
    for pair in path.windows(2) {
        let part = cross(sub(pair[0], path[0]), sub(pair[1], path[0]));
        sum = std::array::from_fn(|k| sum[k] + part[k]);
    }
    Ok(sum)
}

/// A joined closed curve's parts from `on`, the one it lies in cut in two.
fn joined_from(segments: &[Curve], on: Point) -> Result<Curve, KernelError> {
    let mut parts = segments.to_vec();
    let mut best = (f64::INFINITY, 0);
    for (index, part) in parts.iter().enumerate() {
        let path = part.sample()?;
        if path.first().is_some_and(|p| gap(*p, on) <= AT_CORNER) {
            parts.rotate_left(index);
            return Curve::compound(parts);
        }
        let away = gap(part.closest_point(on)?, on);
        if away < best.0 {
            best = (away, index);
        }
    }
    let halves = parts[best.1].cut_at(&[on])?;
    if halves.len() != 2 {
        return Err(KernelError("the curve could not be cut there".to_owned()));
    }
    parts.splice(best.1..=best.1, halves);
    parts.rotate_left(best.1 + 1);
    Curve::compound(parts)
}

/// A closed NURBS curve from the point nearest `at`.
fn smooth_from(curve: &Curve, at: Point, to_knots: bool) -> Result<Curve, KernelError> {
    let spline = Spline::of(curve)?.clamped()?.reparameterized(0.0, 1.0);
    let mut u = spline.closest(at);
    let nearest = spline
        .knots
        .iter()
        .copied()
        .min_by(|a, b| (a - u).abs().total_cmp(&(b - u).abs()))
        .ok_or_else(not_closed)?;
    let on_knot = to_knots || (nearest - u).abs() <= AT_KNOT;
    if on_knot {
        u = nearest;
    }
    if u <= AT_KNOT || u >= 1.0 - AT_KNOT {
        return Ok(curve.clone());
    }
    if Periodic::of(curve).is_some() {
        let holding = if on_knot {
            curve.clone()
        } else {
            spline.inserted(u, 1).to_curve()?
        };
        let periodic = Periodic::of(&holding).ok_or_else(not_closed)?;
        return periodic.turned_to_knot(u);
    }
    let (before, after) = spline.split(u).ok_or_else(not_closed)?;
    Spline::joined(&[after, before])?.to_curve()
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: Point = [0.0, 0.0, 1.0];

    fn start(curve: &Curve) -> Point {
        curve.sample().unwrap()[0]
    }

    fn at(curve: &Curve, want: Point) {
        let got = start(curve);
        assert!(gap(got, want) < 1e-4, "{got:?} against {want:?}");
    }

    fn rectangle() -> Curve {
        let corners = vec![
            [0.0; 3],
            [10.0, 0.0, 0.0],
            [10.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ];
        Curve::polyline(corners, true).unwrap()
    }

    fn corners(curve: &Curve) -> Vec<Point> {
        let Curve::Polyline {
            points,
            closed: true,
        } = curve
        else {
            panic!("{curve:?}");
        };
        points.clone()
    }

    // All as Rhino 8's CrvSeam, 3 December 2026 (#846).

    #[test]
    fn a_circle_stays_one_and_a_polyline_is_cut_where_needed() {
        let circle = Curve::circle([0.0; 3], 5.0).unwrap();
        let moved = circle.with_seam_at([0.0, 5.0, 0.0], true).unwrap();
        assert!(matches!(moved, Curve::Circle { .. }));
        at(&moved, [0.0, 5.0, 0.0]);
        assert!(dot(turning(&moved).unwrap(), UP) > 0.0);
        let turned = rectangle().with_seam_at([10.0, 0.0, 0.0], true).unwrap();
        assert_eq!(
            corners(&turned),
            [
                [10.0, 0.0, 0.0],
                [10.0, 6.0, 0.0],
                [0.0, 6.0, 0.0],
                [0.0; 3]
            ]
        );
        let cut = rectangle().with_seam_at([10.0, 3.0, 0.0], true).unwrap();
        assert_eq!(
            corners(&cut),
            [
                [10.0, 3.0, 0.0],
                [10.0, 6.0, 0.0],
                [0.0, 6.0, 0.0],
                [0.0; 3],
                [10.0, 0.0, 0.0]
            ]
        );
        assert_eq!(
            corners(&rectangle().reversed_in_place().unwrap()),
            [
                [0.0; 3],
                [0.0, 6.0, 0.0],
                [10.0, 6.0, 0.0],
                [10.0, 0.0, 0.0]
            ]
        );
    }

    /// Rhino's `_Curve 0,0 10,0 12,6 5,9 -2,5 _Close`, whose points begin one before the first.
    fn smooth() -> Curve {
        let points = vec![
            [-2.0, 5.0, 0.0],
            [0.0; 3],
            [10.0, 0.0, 0.0],
            [12.0, 6.0, 0.0],
            [5.0, 9.0, 0.0],
        ];
        Curve::control_point(points, 3, true).unwrap()
    }

    #[test]
    fn a_smooth_curve_stays_smooth_at_a_knot_and_between_knots() {
        let curve = smooth();
        at(&curve, [1.3333, 0.8333, 0.0]);
        let same = |moved: &Curve, count: usize| {
            let length = moved.length().unwrap();
            assert!((length - 30.763_757).abs() < 1e-3, "{length}");
            assert_eq!(moved.control_points().unwrap().len(), count);
        };
        let turned = curve.with_seam_at([10.5, 5.5, 0.0], true).unwrap();
        at(&turned, [10.5, 5.5, 0.0]);
        same(&turned, 5);
        let points = turned.control_points().unwrap();
        for (got, want) in points.iter().zip([[10.0, 0.0], [12.0, 6.0], [5.0, 9.0]]) {
            assert!(gap(*got, [want[0], want[1], 0.0]) < 1e-9, "{got:?}");
        }
        let between = [10.6316, 3.0261, 0.0];
        let cut = curve.with_seam_at(between, false).unwrap();
        at(&cut, between);
        same(&cut, 6);
        let points = cut.control_points().unwrap();
        let rhino = [
            [8.3084, 0.0],
            [10.995, 2.985],
            [10.8508, 6.4925],
            [5.0, 9.0],
            [-2.0, 5.0],
            [0.0, 0.0],
        ];
        for (got, want) in points.iter().zip(rhino) {
            assert!(gap(*got, [want[0], want[1], 0.0]) < 1e-3, "{points:?}");
        }
        // Just past the start it goes back to the knot there.
        let near = Spline::of(&curve).unwrap().reparameterized(0.0, 1.0);
        let near = near.point(0.04);
        at(&curve.with_seam_at(near, true).unwrap(), start(&curve));
    }

    #[test]
    fn a_joined_curve_turns_at_a_joint_and_is_cut_inside_a_part() {
        let line =
            |a: [f64; 2], b: [f64; 2]| Curve::line([a[0], a[1], 0.0], [b[0], b[1], 0.0]).unwrap();
        let slot = Curve::compound(vec![
            line([0.0, 0.0], [10.0, 0.0]),
            Curve::Arc {
                centre: [10.0, 3.0, 0.0],
                radius: 3.0,
                x: [0.0, -1.0, 0.0],
                y: [1.0, 0.0, 0.0],
                sweep: std::f64::consts::PI,
            },
            line([10.0, 6.0], [0.0, 6.0]),
            line([0.0, 6.0], [0.0, 0.0]),
        ])
        .unwrap();
        let whole = slot.length().unwrap();
        for (place, parts) in [([10.0, 6.0, 0.0], 4), ([13.0, 3.0, 0.0], 5)] {
            let moved = slot.with_seam_at(place, true).unwrap();
            at(&moved, place);
            assert!((moved.length().unwrap() - whole).abs() < 1e-6);
            let Curve::Compound { segments } = &moved else {
                panic!("{moved:?}");
            };
            assert_eq!(segments.len(), parts);
        }
    }

    #[test]
    fn two_curves_line_up_by_direction_and_nearest_start() {
        let inner = vec![
            [8.0, 5.0, 0.0],
            [8.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
            [2.0, 5.0, 0.0],
        ];
        let inner = Curve::polyline(inner, true).unwrap();
        let made = inner.seam_aligned_to(&rectangle(), true).unwrap();
        at(&made, [2.0, 1.0, 0.0]);
        assert!(dot(turning(&made).unwrap(), UP) > 0.0);
        let circle = Curve::circle([0.0; 3], 5.0).unwrap();
        let other = Curve::circle([0.0; 3], 3.0).unwrap().reversed();
        let other = other.with_seam_at([-0.9271, -2.8532, 0.0], true).unwrap();
        at(&other, [-0.9271, -2.8532, 0.0]);
        assert!(dot(turning(&other).unwrap(), UP) < 0.0, "it runs clockwise");
        let made = other.seam_aligned_to(&circle, true).unwrap();
        at(&made, [3.0, 0.0, 0.0]);
        assert!(dot(turning(&made).unwrap(), UP) > 0.0);
    }

    #[test]
    fn an_open_curve_has_no_seam() {
        let line = Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap();
        assert!(line.with_seam_at([0.0; 3], true).is_err());
    }
}
