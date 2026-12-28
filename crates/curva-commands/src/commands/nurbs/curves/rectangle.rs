//! `Rectangle`, as in Rhino: two opposite corners on the plane being drawn on. Option `Center`
//! takes the centre and a corner; `3Point` takes two corners along one side, then a point on the
//! opposite side, so the rectangle can lie at any angle. Option `Rounded` takes two corners, then
//! a radius (Enter takes the radius offered), and rounds every corner with a quarter arc, as Rhino 8
//! does (#514). Option `EdgeMidpoint` takes the midpoint of an edge, one end of it, then a point on
//! the opposite side. `Vertical` takes a base edge, then a height up the construction plane's
//! normal. `AroundCurve` takes a curve, a point on it (the centre), then a corner, the rectangle
//! standing perpendicular to the curve (Rhino 8 help wording, see `docs/commands/rhino-reference.md`).

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, Point, cross, dot, sub, unit};

/// Shortest side treated as real, in millimetres.
const SMALLEST_SIDE: f64 = 1e-9;
const CENTER: &str = "Center";
const THREE_POINT: &str = "3Point";
const ROUNDED: &str = "Rounded";
const EDGE_MIDPOINT: &str = "EdgeMidpoint";
const VERTICAL: &str = "Vertical";
const AROUND_CURVE: &str = "AroundCurve";

/// The recipe.
#[derive(Default)]
pub struct Rectangle;

fn plus(p: Point, direction: Point, amount: f64) -> Point {
    std::array::from_fn(|i| p[i] + direction[i] * amount)
}

/// The four corners on a plane from two opposite ones, or `None` if they are in line.
pub(crate) fn corners(first: Point, other: Point, x: Point, y: Point) -> Option<Vec<Point>> {
    let across = sub(other, first);
    let (wide, high) = (dot(across, x), dot(across, y));
    if wide.abs() < SMALLEST_SIDE || high.abs() < SMALLEST_SIDE {
        return None;
    }
    let side = plus(first, x, wide);
    Some(vec![first, side, plus(side, y, high), plus(first, y, high)])
}

/// The four corners from one side, `a` to `b`, and a point `c` on the opposite side, in the plane of
/// the three points whatever the construction plane, as in Rhino (#695).
pub(crate) fn from_side(a: Point, b: Point, c: Point, plane: [Point; 2]) -> Option<Vec<Point>> {
    let [x, y] = crate::commands::plane_through(a, b, c, plane);
    let along = unit(sub(b, a))?;
    let across = cross(cross(x, y), along);
    let high = dot(sub(c, a), across);
    (high.abs() >= SMALLEST_SIDE).then(|| vec![a, b, plus(b, across, high), plus(a, across, high)])
}

fn point(cx: &Context<'_>, index: usize) -> Option<Point> {
    cx.values.get(index).and_then(Value::point)
}

/// The point mirrored through `mid`: the far end of an edge whose midpoint and one end are given.
fn mirror(mid: Point, end: Point) -> Point {
    std::array::from_fn(|i| 2.0 * mid[i] - end[i])
}

/// `Vertical`: the base from the first two points, then the height up the plane's normal.
fn vertical_ring(cx: &Context<'_>) -> Option<Vec<Point>> {
    let (a, b) = (point(cx, 0)?, point(cx, 1)?);
    let [x, y] = cx.plane();
    let up = cross(x, y);
    let Some(Value::Number(height)) = cx.values.get(2) else {
        return None;
    };
    unit(sub(b, a))?;
    (height.abs() >= SMALLEST_SIDE).then(|| vec![a, b, plus(b, up, *height), plus(a, up, *height)])
}

/// `AroundCurve`: the curve, a point on it as the centre, then a corner; the rectangle lies
/// perpendicular to the curve there, centred on the point.
fn around_ring(cx: &Context<'_>) -> Option<Vec<Point>> {
    let curve = picked(cx)?;
    let at = point(cx, 1)?;
    let (centre, [x, y]) = crate::commands::support::perpendicular_frame(&curve, at)?;
    let offset = sub(point(cx, 2)?, centre);
    let corner = plus(plus(centre, x, dot(offset, x)), y, dot(offset, y));
    corners(mirror(centre, corner), corner, x, y)
}

/// The curve picked as the first answer, if it is one.
fn picked(cx: &Context<'_>) -> Option<Curve> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return None;
    };
    crate::commands::support::curves_of(cx.doc, ids)
        .into_iter()
        .next()
        .map(|(_, curve)| curve)
}

fn ring(cx: &Context<'_>) -> Option<Vec<Point>> {
    let [x, y] = cx.plane();
    if cx.mode == Some(AROUND_CURVE) {
        return around_ring(cx);
    }
    if cx.mode == Some(VERTICAL) {
        return vertical_ring(cx);
    }
    // A typed length, then the width (Enter: the length), as in Rhino (#526).
    if let (Some(a), Some(Value::Number(length))) = (point(cx, 0), cx.values.get(1)) {
        let width = match cx.values.get(2) {
            Some(Value::Number(width)) => *width,
            _ => *length,
        };
        let first = if cx.mode == Some(CENTER) {
            plus(plus(a, x, -length / 2.0), y, -width / 2.0)
        } else {
            a
        };
        return corners(first, plus(plus(first, x, *length), y, width), x, y);
    }
    let (a, b) = (point(cx, 0)?, point(cx, 1)?);
    match cx.mode {
        Some(THREE_POINT) => from_side(a, b, point(cx, 2)?, [x, y]),
        // The first point is the midpoint of the edge, the second its end.
        Some(EDGE_MIDPOINT) => from_side(mirror(a, b), b, point(cx, 2)?, [x, y]),
        Some(CENTER) => corners(mirror(a, b), b, x, y),
        _ => corners(a, b, x, y),
    }
}

/// AroundCurve: the curve, a point on it as the centre, then the corner.
fn around_steps(cx: &Context<'_>) -> Vec<StepDef> {
    let mut steps = vec![StepDef::objects("prompt.rectangle.around").curves().one()];
    let Some(curve) = picked(cx) else {
        return steps;
    };
    steps.push(StepDef::point("prompt.rectangle.around_point"));
    if let Some(at) = point(cx, 1) {
        let centre = crate::commands::support::perpendicular_frame(&curve, at)
            .map_or(at, |(centre, _)| centre);
        steps.push(
            StepDef::point("prompt.rectangle.other")
                .from(centre)
                .offering(&[]),
        );
    }
    steps
}

impl Recipe for Rectangle {
    const NAME: &'static str = "rectangle";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(CENTER),
        OptionDef::mode(THREE_POINT),
        OptionDef::mode(ROUNDED),
        OptionDef::mode(EDGE_MIDPOINT),
        OptionDef::mode(VERTICAL),
        OptionDef::mode(AROUND_CURVE),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(AROUND_CURVE) {
            return around_steps(cx);
        }
        let first_prompt = match cx.mode {
            Some(CENTER) => "prompt.rectangle.centre",
            Some(EDGE_MIDPOINT) => "prompt.rectangle.edge_mid",
            _ => "prompt.rectangle.first",
        };
        let mut steps = vec![StepDef::point(first_prompt)];
        if let Some(a) = point(cx, 0) {
            let other = match cx.mode {
                Some(THREE_POINT | VERTICAL) => "prompt.rectangle.side_end",
                Some(EDGE_MIDPOINT) => "prompt.rectangle.edge_end",
                _ => "prompt.rectangle.other",
            };
            // Two opposite corners show width × depth; 3Point's side does not, and Rounded takes
            // two corners only (a typed length with it is not measured yet). The other corner
            // otherwise also takes a typed length, then asks for the width, as in Rhino.
            steps.push(
                if matches!(
                    cx.mode,
                    Some(THREE_POINT | ROUNDED | EDGE_MIDPOINT | VERTICAL)
                ) {
                    StepDef::point(other).from(a).offering(&[])
                } else {
                    StepDef::point_or_number(other)
                        .from(a)
                        .offering(&[])
                        .corner()
                },
            );
            if cx.mode != Some(THREE_POINT) && matches!(cx.values.get(1), Some(Value::Number(_))) {
                let [_, y] = cx.plane();
                steps.push(StepDef::along("prompt.rectangle.width", a, y).optional());
            }
            if let Some(b) = point(cx, 1) {
                match cx.mode {
                    Some(THREE_POINT) => steps.push(
                        StepDef::point("prompt.rectangle.opposite")
                            .from(b)
                            .offering(&[]),
                    ),
                    Some(EDGE_MIDPOINT) => steps.push(
                        StepDef::point("prompt.rectangle.side_point")
                            .from(b)
                            .offering(&[]),
                    ),
                    Some(VERTICAL) => {
                        let [x, y] = cx.plane();
                        steps.push(StepDef::along("prompt.rectangle.height", b, cross(x, y)));
                    }
                    _ => {}
                }
            }
            if cx.mode == Some(ROUNDED) && point(cx, 1).is_some() {
                steps.push(
                    StepDef::number("prompt.rectangle.radius").remembered_length("Radius", 1.0),
                );
            }
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        let typed_length = matches!(cx.values.get(1), Some(Value::Number(_)));
        let complete = if matches!(
            cx.mode,
            Some(THREE_POINT | EDGE_MIDPOINT | VERTICAL | AROUND_CURVE)
        ) || typed_length
        {
            3
        } else {
            2
        };
        if cx.values.len() >= complete && ring(cx).is_none() {
            return Err(Message::new("error.flat_rectangle"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(corners) = ring(cx) else {
            // While picking the third point of `3Point`, show the first side.
            let side = match (point(cx, 0), point(cx, 1)) {
                (Some(a), Some(b)) if cx.mode == Some(THREE_POINT) => Curve::line(a, b).ok(),
                (Some(a), Some(b)) if cx.mode == Some(EDGE_MIDPOINT) => {
                    Curve::line(mirror(a, b), b).ok()
                }
                (Some(a), Some(b)) if cx.mode == Some(VERTICAL) => Curve::line(a, b).ok(),
                _ => None,
            };
            return Ok(Made {
                guides: side.into_iter().collect(),
                ..Made::default()
            });
        };
        let rectangle = Curve::polyline(corners, true)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        // Rounded: each corner becomes a quarter arc of the radius answered last. Until that is
        // answered, the plain rectangle shows only as a guide.
        let rectangle = match (cx.mode, cx.values.get(2)) {
            (Some(ROUNDED), Some(Value::Number(radius))) => rectangle
                .fillet_corners(*radius)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?,
            (Some(ROUNDED), _) => {
                return Ok(Made {
                    guides: vec![rectangle],
                    ..Made::default()
                });
            }
            _ => rectangle,
        };
        Ok(Made {
            add: vec![Shape::Curve(rectangle)],
            message: Some(Message::new("done.rectangle")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn makes_a_closed_rectangle_of_the_right_size() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "1,1", "4,5"]);
        let curve = &doc.state().objects[0].curve().unwrap();
        assert!((curve.length().unwrap() - 14.0).abs() < 1e-9);
        let points = curve.sample().unwrap();
        assert_eq!(points.len(), 5);
        assert_eq!(points[0], points[4]);
        assert_eq!(points[2], [4.0, 5.0, 0.0]);
    }

    #[test]
    fn a_typed_length_then_a_width_as_in_rhino() {
        // Measured in Rhino 8 (#526): 10, Enter gives 10 x 10; 10, 3 gives 10 x 3.
        for (typed, [wide, high]) in [("", [10.0, 10.0]), ("3", [10.0, 3.0])] {
            let mut doc = Document::default();
            run(&mut doc, &["rectangle", "0,0", "10", typed]);
            let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
            assert_eq!(points[2], [wide, high, 0.0], "10 then {typed:?}");
        }
    }

    #[test]
    fn it_goes_on_the_plane_being_drawn_on() {
        let mut doc = Document::default();
        doc.set_work_plane([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        run(&mut doc, &["rectangle", "0,0,0", "3,2,0"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(points[2], [3.0, 0.0, 2.0]);
        assert!(points.iter().all(|p| p[1] == 0.0));
    }

    #[test]
    fn corners_in_line_make_nothing() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["rectangle", "0,0", "5,0"]);
        assert!(doc.state().objects.is_empty());
        assert!(!processor.is_running());
    }

    #[test]
    fn center_takes_the_middle_first() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "center", "0,0", "3,2"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(points[0], [-3.0, -2.0, 0.0]);
        assert_eq!(points[2], [3.0, 2.0, 0.0]);
    }

    #[test]
    fn three_point_lies_at_any_angle() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "3point", "0,0", "3,4", "-4,3"]);
        let curve = doc.state().objects[0].curve().unwrap();
        // A side of 5 and a side of 5, turned to follow the first side.
        assert!((curve.length().unwrap() - 20.0).abs() < 1e-9);
        let points = curve.sample().unwrap();
        assert!(
            curva_kernel::gap(points[2], [-1.0, 7.0, 0.0]) < 1e-9,
            "{points:?}"
        );
    }

    #[test]
    fn rounded_corners_are_quarter_arcs_of_the_typed_radius_as_in_rhino() {
        // Measured in Rhino 8 (#514): 10 by 5 with radius 2 gives one closed curve of length
        // 26.566370614359172, made of sides 6, 1, 6 and 1 and four quarter arcs of radius 2.
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "rounded", "0,0", "10,5", "2"]);
        let curve = doc.state().objects[0].curve().unwrap();
        assert!((curve.length().unwrap() - 26.566_370_614_359_172).abs() < 1e-9);
        let Curve::Compound { segments } = curve else {
            panic!("the rounded rectangle is not a joined curve");
        };
        assert_eq!(segments.len(), 8);
        let arcs = segments
            .iter()
            .filter(|s| matches!(s, Curve::Arc { .. }))
            .count();
        assert_eq!(arcs, 4);
    }

    #[test]
    fn rounded_defaults_to_radius_one_and_remembers_the_last_radius() {
        // Rhino 8 showed this in a scripted run (#514), not yet checked by hand: Enter at the radius
        // takes 1.000, and after a typed 2 the next radius is offered as <2.000>.
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "rounded", "0,0", "10,5", ""]);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - 28.283_185_307_179_586).abs() < 1e-9);
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "rounded", "0,0", "10,5", "2"]);
        run(&mut doc, &["rectangle", "rounded", "20,0", "30,5", ""]);
        let length = doc.state().objects[1].curve().unwrap().length().unwrap();
        assert!((length - 26.566_370_614_359_172).abs() < 1e-9);
    }

    #[test]
    fn edge_midpoint_takes_the_midpoint_of_the_first_edge() {
        // the edge runs from 0 to 10 along X (its midpoint 5, its end 10); the opposite side is
        // at height 4, so the rectangle is 10 by 4
        let mut doc = Document::default();
        run(
            &mut doc,
            &["rectangle", "edgemidpoint", "5,0", "10,0", "5,4"],
        );
        let curve = doc.state().objects[0].curve().unwrap();
        assert!((curve.length().unwrap() - 28.0).abs() < 1e-9);
        let points = curve.sample().unwrap();
        assert_eq!(points[0], [0.0, 0.0, 0.0]);
        assert_eq!(points[2], [10.0, 4.0, 0.0]);
    }

    #[test]
    fn vertical_stands_up_the_construction_plane() {
        // base from 0 to 10 along X, then a height of 4 up Z
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "vertical", "0,0", "10,0", "4"]);
        let curve = doc.state().objects[0].curve().unwrap();
        assert!((curve.length().unwrap() - 28.0).abs() < 1e-9);
        let points = curve.sample().unwrap();
        assert_eq!(points[2], [10.0, 0.0, 4.0]);
    }

    #[test]
    fn around_a_curve_stands_perpendicular_with_its_centre_on_it() {
        // a circle of radius 5 in XY: at (5,0,0) it runs along Y, so the rectangle lies in the XZ
        // plane, centred there, with its corner at (6,0,2): 2 by 4, length 12
        let mut doc = Document::default();
        let ring = doc.add(
            curva_kernel::Curve::circle_on([0.0; 3], 5.0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
                .unwrap(),
        );
        doc.select(&[ring]);
        run(
            &mut doc,
            &["rectangle", "AroundCurve", "", "5,0,0", "6,0,2"],
        );
        let curve = doc.state().objects.last().unwrap().curve().unwrap();
        assert!((curve.length().unwrap() - 12.0).abs() < 1e-6);
        assert!(curve.sample().unwrap().iter().all(|p| p[1].abs() < 1e-3));
    }
}
