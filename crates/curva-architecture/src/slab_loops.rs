//! A slab's outline and holes as OPO curve values (the `IfcSlab-newer` object takes them), so its
//! solid has true curved sides rather than the sides of its sampled points.

use crate::convert::MM;
use curva_document::opo::{CURVE_SAMPLES, Edge};
use curva_kernel::{Curve, Point};
use serde_json::{Value, json};

/// How close two ends must be to join, in the model's unit.
const JOIN: f64 = 1e-6;

/// A plan point of a loop, in the model's unit, as OPO's metres.
fn at(p: Point, unit: f64) -> Value {
    json!([p[0] * unit / MM, p[1] * unit / MM])
}

/// The point at `t` radians round a circle or arc in the plane of `x` and `y`.
fn on(centre: Point, radius: f64, x: Point, y: Point, t: f64) -> Point {
    // A point on an axis is exact: cos and sin leave dust of about 1e-13 there, which
    // would make a circle's ends miss each other by that much.
    let snap = |v: f64| if v.abs() < radius * 1e-12 { 0.0 } else { v };
    let (c, s) = (snap(t.cos() * radius), snap(t.sin() * radius));
    std::array::from_fn(|i| centre[i] + c * x[i] + s * y[i])
}

fn near(a: Point, b: Point) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= JOIN)
}

/// Whether `x` and `y` lie in plan and `y` is `x` turned a quarter turn, either way round: an arc
/// that turns anticlockwise has `y` anticlockwise of `x`, one that turns clockwise has it clockwise.
fn plan_frame(x: Point, y: Point) -> bool {
    let eps = 1e-9;
    let anticlockwise = (y[0] + x[1]).abs() < eps && (y[1] - x[0]).abs() < eps;
    let clockwise = (y[0] - x[1]).abs() < eps && (y[1] + x[0]).abs() < eps;
    x[2].abs() < eps && y[2].abs() < eps && (anticlockwise || clockwise)
}

/// The pieces of a loop as OPO takes them: straight sides, and arcs through a middle point.
#[derive(Default)]
struct Walk {
    start: Option<Point>,
    here: Option<Point>,
    segments: Vec<Value>,
}

impl Walk {
    /// Joins a piece that starts at `from` and ends at `to`, or `false` when it does not join.
    fn join(&mut self, from: Point, to: Point) -> bool {
        if let Some(end) = self.here
            && !near(end, from)
        {
            return false;
        }
        self.start.get_or_insert(from);
        self.here = Some(to);
        true
    }
}

/// The OPO curve value of a closed loop of edges, or `None` when the loop has a curve OPO's curve
/// value cannot take (a curve not in plan, or ends that do not join), so the caller samples it.
/// `unit` is the model's unit in millimetres.
#[must_use]
pub fn loop_value(edges: &[Edge], unit: f64) -> Option<Value> {
    let mut walk = Walk::default();
    for edge in edges {
        match edge {
            Edge::Line(a, b) | Edge::Curve(Curve::Line { start: a, end: b }) => {
                if !walk.join(*a, *b) {
                    return None;
                }
                walk.segments.push(json!({"line": {"to": at(*b, unit)}}));
            }
            Edge::Curve(Curve::Arc {
                centre,
                radius,
                x,
                y,
                sweep,
            }) => {
                arc(&mut walk, *centre, *radius, *x, *y, (0.0, *sweep), unit)?;
            }
            Edge::Curve(Curve::Circle {
                centre,
                radius,
                x,
                y,
            }) => {
                let half = std::f64::consts::PI;
                arc(&mut walk, *centre, *radius, *x, *y, (0.0, half), unit)?;
                arc(&mut walk, *centre, *radius, *x, *y, (half, half), unit)?;
            }
            Edge::Curve(_) => return None,
        }
    }
    let start = walk.start?;
    if !walk.here.is_some_and(|end| near(end, start)) {
        return None;
    }
    // A last straight side that returns to the start is what `closed` already says.
    if walk
        .segments
        .last()
        .is_some_and(|last| last.get("line").is_some())
    {
        walk.segments.pop();
    }
    Some(json!({"start": at(start, unit), "segments": walk.segments, "closed": true}))
}

/// One arc of a loop, from its start turning `sweep` radians in the plane of `x` and `y`.
fn arc(
    walk: &mut Walk,
    centre: Point,
    radius: f64,
    x: Point,
    y: Point,
    (start, sweep): (f64, f64),
    unit: f64,
) -> Option<()> {
    if !plan_frame(x, y) || sweep.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let from = on(centre, radius, x, y, start);
    let through = on(centre, radius, x, y, start + sweep / 2.0);
    let to = on(centre, radius, x, y, start + sweep);
    if !walk.join(from, to) {
        return None;
    }
    walk.segments
        .push(json!({"arc": {"through": at(through, unit), "to": at(to, unit)}}));
    Some(())
}

/// The points of a loop of edges, for the readers and the fallback: a line's start, and a curve's
/// samples without its end (the next edge starts there).
#[must_use]
pub fn edge_points(edges: &[Edge]) -> Vec<Point> {
    let mut points = Vec::new();
    for edge in edges {
        match edge {
            Edge::Line(a, _) => points.push(*a),
            Edge::Curve(curve) => {
                if let Ok(mut samples) = curve.divided(CURVE_SAMPLES) {
                    // A closed curve does not repeat its start, so only an open one has an end to drop.
                    if !matches!(curve, Curve::Circle { .. }) {
                        samples.pop();
                    }
                    points.extend(samples);
                }
            }
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_loop_is_lines_and_a_round_one_is_two_arcs() {
        let square = [
            Edge::Line([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]),
            Edge::Line([1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]),
            Edge::Line([1000.0, 1000.0, 0.0], [0.0, 1000.0, 0.0]),
            Edge::Line([0.0, 1000.0, 0.0], [0.0, 0.0, 0.0]),
        ];
        let value = loop_value(&square, MM).expect("a square");
        assert_eq!(value["segments"].as_array().map(Vec::len), Some(3));
        let circle = [Edge::Curve(Curve::Circle {
            centre: [0.0, 0.0, 0.0],
            radius: 1000.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        })];
        let value = loop_value(&circle, MM).expect("a circle");
        assert_eq!(value["segments"].as_array().map(Vec::len), Some(2));
        assert_eq!(value["start"], json!([1000.0, 0.0]));
        assert_eq!(value["closed"], json!(true));
    }

    #[test]
    fn a_curve_out_of_plan_is_not_encoded() {
        let tilted = [Edge::Curve(Curve::Circle {
            centre: [0.0, 0.0, 0.0],
            radius: 1000.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 0.0, 1.0],
        })];
        assert!(loop_value(&tilted, MM).is_none());
    }
}
