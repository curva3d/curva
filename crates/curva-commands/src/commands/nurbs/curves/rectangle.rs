//! `Rectangle`, as in Rhino: two opposite corners on the plane being drawn on. Option `Center`
//! takes the centre and a corner; `3Point` takes two corners along one side, then a point on the
//! opposite side, so the rectangle can lie at any angle. Option `Rounded` takes two corners, then
//! a radius (Enter takes the radius offered), and rounds every corner with a quarter arc, as Rhino 8
//! does (#514). Rhino's `EdgeMidpoint`, `Vertical` and `AroundCurve` are still to come
//! (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, Point, cross, dot, sub, unit};

/// Shortest side treated as real, in millimetres.
const SMALLEST_SIDE: f64 = 1e-9;
const CENTER: &str = "Center";
const THREE_POINT: &str = "3Point";
const ROUNDED: &str = "Rounded";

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

fn ring(cx: &Context<'_>) -> Option<Vec<Point>> {
    let [x, y] = cx.plane();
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
        Some(CENTER) => corners(std::array::from_fn(|i| 2.0 * a[i] - b[i]), b, x, y),
        _ => corners(a, b, x, y),
    }
}

impl Recipe for Rectangle {
    const NAME: &'static str = "rectangle";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(CENTER),
        OptionDef::mode(THREE_POINT),
        OptionDef::mode(ROUNDED),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let first_prompt = match cx.mode {
            Some(CENTER) => "prompt.rectangle.centre",
            _ => "prompt.rectangle.first",
        };
        let mut steps = vec![StepDef::point(first_prompt)];
        if let Some(a) = point(cx, 0) {
            let other = if cx.mode == Some(THREE_POINT) {
                "prompt.rectangle.side_end"
            } else {
                "prompt.rectangle.other"
            };
            // Two opposite corners show width × depth; 3Point's side does not, and Rounded takes
            // two corners only (a typed length with it is not measured yet). The other corner
            // otherwise also takes a typed length, then asks for the width, as in Rhino.
            steps.push(if matches!(cx.mode, Some(THREE_POINT | ROUNDED)) {
                StepDef::point(other).from(a).offering(&[])
            } else {
                StepDef::point_or_number(other)
                    .from(a)
                    .offering(&[])
                    .corner()
            });
            if cx.mode != Some(THREE_POINT) && matches!(cx.values.get(1), Some(Value::Number(_))) {
                let [_, y] = cx.plane();
                steps.push(StepDef::along("prompt.rectangle.width", a, y).optional());
            }
            if cx.mode == Some(THREE_POINT)
                && let Some(b) = point(cx, 1)
            {
                steps.push(
                    StepDef::point("prompt.rectangle.opposite")
                        .from(b)
                        .offering(&[]),
                );
            }
            if cx.mode == Some(ROUNDED) && point(cx, 1).is_some() {
                steps.push(StepDef::number("prompt.rectangle.radius").remembered("Radius", 1.0));
            }
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        let typed_length = matches!(cx.values.get(1), Some(Value::Number(_)));
        let complete = if cx.mode == Some(THREE_POINT) || typed_length {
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
}
