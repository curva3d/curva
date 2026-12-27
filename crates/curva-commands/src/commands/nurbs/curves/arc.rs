//! `Arc`, as in Rhino. By default from its centre: centre, start, then the end point, or a typed
//! angle in degrees. Option `StartPoint`: start, end, then a point the arc passes through.
//! Option `ThroughPoint`: start, the point it passes through, then the end (the same arc, asked in
//! Rhino's order). Option `Direction`: start, a point that sets the direction it leaves in, then the
//! end. Option `Midpoint`: a point on the arc, then its start and end. Option `Length`: the centre
//! and start, then the length of the arc along itself (negative turns clockwise). Rhino's `Tangent`,
//! `Extension` and `Deformable` ways, and `Tilted`, are still to come
//! (`docs/commands/rhino-reference.md`).

use super::tangent_arc::tangent_arc;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, Point, cross, dot, gap, sub, unit};

const START_POINT: &str = "StartPoint";
const THROUGH_POINT: &str = "ThroughPoint";
const DIRECTION: &str = "Direction";
const MIDPOINT: &str = "Midpoint";
const LENGTH: &str = "Length";
const TILTED: &str = "Tilted";

/// The arc's plane: the construction plane, or with `Tilted` the plane through its three points.
fn tilted_or(
    cx: &Context<'_>,
    plane: [Point; 2],
    centre: Point,
    start: Point,
    end: &Value,
) -> Result<[Point; 2], Message> {
    if cx.mode != Some(TILTED) {
        return Ok(plane);
    }
    let Value::Point(p) = end else {
        return Err(Message::new("error.unexpected"));
    };
    tilted_plane(centre, start, *p).ok_or_else(|| Message::new("error.arc_points_in_line"))
}

/// The plane of an arc about `centre` from `start` to `end` when it is tilted: through all three,
/// with `start` along its first axis. `None` when they lie in a line.
fn tilted_plane(centre: Point, start: Point, end: Point) -> Option<[Point; 2]> {
    let across = sub(start, centre);
    let x = unit(across)?;
    let normal = unit(cross(across, sub(end, centre)))?;
    Some([x, cross(normal, x)])
}

/// The recipe.
#[derive(Default)]
pub struct Arc;

fn failed(error: &curva_kernel::KernelError) -> Message {
    Message::with("error.geometry", vec![error.to_string()])
}

/// Coordinates of `p` on the plane through `origin` with axes `x` and `y`.
fn on_plane(p: Point, origin: Point, [x, y]: [Point; 2]) -> [f64; 2] {
    let d = sub(p, origin);
    [dot(d, x), dot(d, y)]
}

/// The angle of `p` about `centre` on the plane, from 0 to a full turn.
fn angle_of(p: Point, centre: Point, plane: [Point; 2]) -> f64 {
    let [u, v] = on_plane(p, centre, plane);
    v.atan2(u).rem_euclid(std::f64::consts::TAU)
}

/// The arc from `start` through `through` to `end`: the circle through the three points, on the
/// plane, swept the way that passes `through`.
fn three_point(
    start: Point,
    through: Point,
    end: Point,
    plane: [Point; 2],
) -> Option<(Point, Point, Point)> {
    let (centre, _) = crate::commands::circle_through(start, through, end, plane)?;
    // Arcs run anticlockwise from start to end; if that misses `through`, go the other way.
    let (a0, a1, am) = (
        angle_of(start, centre, plane),
        angle_of(end, centre, plane),
        angle_of(through, centre, plane),
    );
    let span = (a1 - a0).rem_euclid(std::f64::consts::TAU);
    let passes = (am - a0).rem_euclid(std::f64::consts::TAU) < span;
    Some(if passes {
        (centre, start, end)
    } else {
        (centre, end, start)
    })
}

/// `Direction`: the arc from `start` to `end` leaves `start` along the line towards the second
/// point, in the construction plane's normal. `None` when a point is missing; an error when the
/// direction is not a direction or no arc fits.
fn direction_arc(points: &[Option<Point>], plane: [Point; 2]) -> Result<Option<Curve>, Message> {
    let (Some(start), Some(toward), Some(end)) = (
        points.first().copied().flatten(),
        points.get(1).copied().flatten(),
        points.get(2).copied().flatten(),
    ) else {
        return Ok(None);
    };
    let tangent =
        unit(sub(toward, start)).ok_or_else(|| Message::new("error.arc_points_in_line"))?;
    let normal = cross(plane[0], plane[1]);
    let arc = tangent_arc(start, end, tangent, normal)
        .ok_or_else(|| Message::new("error.arc_points_in_line"))?;
    Curve::arc(arc.centre, start, end, arc.x, arc.y)
        .map(Some)
        .map_err(|e| failed(&e))
}

/// The arc of the tools that begin from a centre: centre, start, then an end point or a typed
/// angle. A centre and start alone draw only the guide.
fn centre_arc(
    cx: &Context<'_>,
    plane: [Point; 2],
    points: &[Option<Point>],
    made: &mut Made,
) -> Result<Option<Curve>, Message> {
    let guide = |a: Point, b: Point| Curve::line(a, b).ok();
    let centre = points.first().copied().flatten();
    let start = points.get(1).copied().flatten();
    Ok(match (centre, start, cx.values.get(2)) {
        (Some(centre), Some(start), Some(end)) => {
            let plane = tilted_or(cx, plane, centre, start, end)?;
            let end = match end {
                Value::Point(p) => *p,
                // A typed angle: the end turned that far from the start, anticlockwise.
                Value::Number(amount) => {
                    let normal = cross(plane[0], plane[1]);
                    let r = sub(start, centre);
                    let side = cross(normal, r);
                    // A typed length turns the end by that length over the radius.
                    let radians = if cx.mode == Some(LENGTH) {
                        *amount / gap(start, centre)
                    } else {
                        amount.to_radians()
                    };
                    let (sin, cos) = radians.sin_cos();
                    std::array::from_fn(|i| centre[i] + cos * r[i] + sin * side[i])
                }
                _ => return Err(Message::new("error.unexpected")),
            };
            let turning_back = matches!(cx.values.get(2), Some(Value::Number(d)) if *d < 0.0);
            made.guides.extend(guide(centre, start));
            made.guides.extend(guide(centre, end));
            let (a, b) = if turning_back {
                (end, start)
            } else {
                (start, end)
            };
            Some(Curve::arc(centre, a, b, plane[0], plane[1]).map_err(|e| failed(&e))?)
        }
        (Some(centre), Some(start), None) => {
            made.guides.extend(guide(centre, start));
            None
        }
        _ => None,
    })
}

impl Recipe for Arc {
    const NAME: &'static str = "arc";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(START_POINT),
        OptionDef::mode(THROUGH_POINT),
        OptionDef::mode(DIRECTION),
        OptionDef::mode(MIDPOINT),
        OptionDef::mode(LENGTH),
        OptionDef::mode(TILTED),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let first = cx.values.first().and_then(Value::point);
        if cx.mode == Some(THROUGH_POINT) {
            let mut steps = vec![StepDef::point("prompt.arc.through_start").offering(&[])];
            if let Some(start) = first {
                steps.push(
                    StepDef::point("prompt.arc.through_through")
                        .from(start)
                        .offering(&[]),
                );
                if let Some(through) = cx.values.get(1).and_then(Value::point) {
                    steps.push(
                        StepDef::point("prompt.arc.through_end")
                            .from(through)
                            .offering(&[]),
                    );
                }
            }
            return steps;
        }
        if cx.mode == Some(DIRECTION) {
            let mut steps = vec![StepDef::point("prompt.arc.dir_start").offering(&[])];
            if let Some(start) = first {
                steps.push(
                    StepDef::point("prompt.arc.dir_toward")
                        .from(start)
                        .offering(&[]),
                );
                if let Some(toward) = cx.values.get(1).and_then(Value::point) {
                    steps.push(
                        StepDef::point("prompt.arc.dir_end")
                            .from(toward)
                            .offering(&[]),
                    );
                }
            }
            return steps;
        }
        if cx.mode == Some(MIDPOINT) {
            let mut steps = vec![StepDef::point("prompt.arc.midpoint").offering(&[])];
            if let Some(mid) = first {
                steps.push(
                    StepDef::point("prompt.arc.mid_start")
                        .from(mid)
                        .offering(&[]),
                );
                if let Some(start) = cx.values.get(1).and_then(Value::point) {
                    steps.push(
                        StepDef::point("prompt.arc.mid_end")
                            .from(start)
                            .offering(&[]),
                    );
                }
            }
            return steps;
        }
        if cx.mode == Some(START_POINT) {
            let mut steps = vec![StepDef::point("prompt.arc.start_first").offering(&[])];
            if let Some(start) = first {
                steps.push(StepDef::point("prompt.arc.end_point").from(start));
                if let Some(end) = cx.values.get(1).and_then(Value::point) {
                    steps.push(StepDef::point("prompt.arc.through").from(end));
                }
            }
            return steps;
        }
        let mut steps = vec![StepDef::point("prompt.arc.centre")];
        if let Some(centre) = first {
            steps.push(
                StepDef::point("prompt.arc.start")
                    .from(centre)
                    .offering(&[]),
            );
            if cx.values.len() >= 2 {
                let end = if cx.mode == Some(LENGTH) {
                    StepDef::number("prompt.arc.length")
                } else {
                    StepDef::point_or_number("prompt.arc.end").from(centre)
                };
                steps.push(end.offering(&[]));
            }
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let plane = cx.plane();
        let points: Vec<Option<Point>> = cx.values.iter().map(Value::point).collect();
        let mut made = Made::default();
        let guide = |a: Point, b: Point| Curve::line(a, b).ok();
        if cx.mode == Some(DIRECTION) {
            if let Some(curve) = direction_arc(&points, plane)? {
                made.add.push(Shape::Curve(curve));
                made.message = Some(Message::new("done.arc"));
            }
            return Ok(made);
        }
        // Midpoint asks the point on the arc first, then its start and end; ThroughPoint asks the
        // start, the point it passes through, then the end.
        let (start_at, end_at, through_at) = match cx.mode {
            Some(MIDPOINT) => (1, 2, 0),
            Some(THROUGH_POINT) => (0, 2, 1),
            _ => (0, 1, 2),
        };
        let arc = if matches!(cx.mode, Some(START_POINT | THROUGH_POINT | MIDPOINT)) {
            match (
                points.get(start_at).copied().flatten(),
                points.get(end_at).copied().flatten(),
                points.get(through_at).copied().flatten(),
            ) {
                (Some(start), Some(end), Some(through)) => {
                    // In the plane of the three points, as in Rhino (#695).
                    let plane = crate::commands::plane_through(start, through, end, plane);
                    let Some((centre, a, b)) = three_point(start, through, end, plane) else {
                        return Err(Message::new("error.arc_points_in_line"));
                    };
                    Some(Curve::arc(centre, a, b, plane[0], plane[1]).map_err(|e| failed(&e))?)
                }
                (Some(start), Some(end), None) => {
                    made.guides.extend(guide(start, end));
                    None
                }
                _ => None,
            }
        } else {
            centre_arc(cx, plane, &points, &mut made)?
        };
        if let Some(arc) = arc {
            made.add.push(Shape::Curve(arc));
            made.message = Some(Message::new("done.arc"));
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use std::f64::consts::{FRAC_PI_2, PI};

    fn length(doc: &Document) -> f64 {
        doc.state().objects[0].curve().unwrap().length().unwrap()
    }

    #[test]
    fn makes_an_arc_of_the_right_length() {
        let mut doc = Document::default();
        run(&mut doc, &["arc", "0,0", "4,0", "0,9"]);
        assert!((length(&doc) - 4.0 * FRAC_PI_2).abs() < 1e-9);
    }

    #[test]
    fn it_goes_on_the_plane_being_drawn_on() {
        let mut doc = Document::default();
        doc.set_work_plane([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        run(&mut doc, &["arc", "0,0,0", "4,0,0", "0,4,0"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| p[1].abs() < 1e-9));
    }

    #[test]
    fn points_that_make_no_arc_make_nothing() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["arc", "0,0", "0,0", "1,0"]);
        assert!(doc.state().objects.is_empty());
        assert!(!processor.is_running());
    }

    #[test]
    fn a_typed_angle_ends_the_arc() {
        let mut doc = Document::default();
        run(&mut doc, &["arc", "0,0", "5,0", "180"]);
        assert!((length(&doc) - 5.0 * PI).abs() < 1e-9);
        let mut doc = Document::default();
        run(&mut doc, &["arc", "0,0", "5,0", "-90"]);
        assert!((length(&doc) - 5.0 * FRAC_PI_2).abs() < 1e-9);
        let end = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(
            end.iter().all(|p| p[1] <= 1e-9),
            "turned clockwise, below the start"
        );
    }

    #[test]
    fn tilted_arc_lies_in_the_plane_of_its_three_points() {
        // Centre at the origin, from (5,0,0) to (0,0,5): a quarter turn in the XZ plane, which the
        // construction plane (XY) does not contain.
        let mut doc = Document::default();
        run(&mut doc, &["arc", "tilted", "0,0,0", "5,0,0", "0,0,5"]);
        assert!((length(&doc) - 5.0 * FRAC_PI_2).abs() < 1e-9);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| p[1].abs() < 1e-9));
    }

    #[test]
    fn midpoint_takes_the_point_on_the_arc_first() {
        // Through (0,5), from (-5,0) to (5,0): the upper half of a circle of radius 5.
        let mut doc = Document::default();
        run(&mut doc, &["arc", "midpoint", "0,5", "-5,0", "5,0"]);
        assert!((length(&doc) - 5.0 * PI).abs() < 1e-9);
    }

    #[test]
    fn through_point_asks_start_then_the_point_it_passes_then_the_end() {
        // The same semicircle as midpoint: from (-5,0) through (0,5) to (5,0).
        let mut doc = Document::default();
        run(&mut doc, &["arc", "throughpoint", "-5,0", "0,5", "5,0"]);
        assert!((length(&doc) - 5.0 * PI).abs() < 1e-9);
    }

    #[test]
    fn direction_leaves_the_start_along_the_line_to_the_second_point() {
        // From (5,0) leaving along +y, ending at (0,5): the circle about the origin, a quarter turn.
        let mut doc = Document::default();
        run(&mut doc, &["arc", "direction", "5,0", "5,5", "0,5"]);
        assert!((length(&doc) - 5.0 * FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn length_turns_the_end_by_that_length_along_the_arc() {
        // Radius 5 and a length of 5 pi / 2: a quarter turn anticlockwise, ending at (0,5).
        let mut doc = Document::default();
        run(
            &mut doc,
            &["arc", "length", "0,0", "5,0", "7.853981633974483"],
        );
        assert!((length(&doc) - 5.0 * FRAC_PI_2).abs() < 1e-9);
        let end = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(
            end.last()
                .is_some_and(|p| p[0].abs() < 1e-6 && (p[1] - 5.0).abs() < 1e-6)
        );
        // Negative turns clockwise, below the start.
        let mut doc = Document::default();
        run(
            &mut doc,
            &["arc", "length", "0,0", "5,0", "-7.853981633974483"],
        );
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| p[1] <= 1e-9));
    }

    #[test]
    fn start_point_makes_the_arc_through_three_points() {
        let mut doc = Document::default();
        run(&mut doc, &["arc", "startpoint", "-5,0", "5,0", "0,5"]);
        // The upper half of a circle of radius 5.
        assert!((length(&doc) - 5.0 * PI).abs() < 1e-9);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| p[1] >= -1e-9));
        // Through a point below, it goes the other way round.
        let mut doc = Document::default();
        run(&mut doc, &["arc", "startpoint", "-5,0", "5,0", "0,-5"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(points.iter().all(|p| p[1] <= 1e-9));
    }
}
