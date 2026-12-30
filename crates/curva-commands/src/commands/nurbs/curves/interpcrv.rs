//! `InterpCrv`: a smooth curve through points, as in Rhino. Enter ends it, or `Close` once there
//! are three; `Undo` takes back the last point. `AutoClose` closes it when the last point is picked
//! back on the first, and `Sharp` closes it with a corner there (not periodic), from three points.
//! `Knots` spaces the points `Uniform`, by `Chord` (the default), or by `SqrtChord`; not confirmed in
//! Rhino. `StartTangent` and `EndTangent` take a point the curve points toward at that end (Chord
//! knots only; an open curve through three points or more). Rhino's `Degree` and `PersistentClose`
//! are still to come (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_document::Shape;
use curva_kernel::{Curve, Point, Spacing};

const CLOSE: &str = "Close";
const SHARP: &str = "Sharp";
const AUTO_CLOSE: &str = "AutoClose";
const KNOTS: &str = "Knots";
const UNIFORM: &str = "Uniform";
const CHORD: &str = "Chord";
const SQRT_CHORD: &str = "SqrtChord";
const START_TANGENT: &str = "StartTangent";
const END_TANGENT: &str = "EndTangent";

/// The direction from `from` toward `to`, as the tangent at that end is given.
fn toward(from: Point, to: Point) -> Point {
    [to[0] - from[0], to[1] - from[1], to[2] - from[2]]
}

/// The spacing the typed `Knots` choice gives the points.
fn spacing(cx: &Context<'_>) -> Spacing {
    match cx.name(KNOTS) {
        name if name.eq_ignore_ascii_case(UNIFORM) => Spacing::Uniform,
        name if name.eq_ignore_ascii_case(SQRT_CHORD) => Spacing::SquareRoot,
        _ => Spacing::Chord,
    }
}

/// The recipe.
#[derive(Default)]
pub struct InterpCrv;

impl Recipe for InterpCrv {
    const NAME: &'static str = "interpcrv";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::finish(CLOSE),
        OptionDef::finish(SHARP),
        OptionDef::undo(),
        OptionDef::toggle(AUTO_CLOSE, false),
        OptionDef::name(KNOTS, CHORD),
        OptionDef::aim(START_TANGENT, "prompt.interpcrv.start_tangent"),
        OptionDef::aim(END_TANGENT, "prompt.interpcrv.end_tangent"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == KNOTS).then(|| vec![UNIFORM.to_owned(), CHORD.to_owned(), SQRT_CHORD.to_owned()])
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = point_run(cx, "prompt.interpcrv.start", "prompt.interpcrv.next", 2);
        let mut offered: Vec<&'static str> = match run_points(cx).len() {
            0 => vec![KNOTS],
            1 | 2 => vec![KNOTS, "Undo"],
            _ => vec![KNOTS, CLOSE, SHARP, AUTO_CLOSE, "Undo"],
        };
        // A tangent is offered until it is given; at least two points are needed first.
        if run_points(cx).len() >= 2 {
            for name in [START_TANGENT, END_TANGENT] {
                if cx.aim(name).is_none() {
                    offered.push(name);
                }
            }
        }
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(&offered);
        }
        steps
    }

    /// Ends only with enough points: the command stays open and asks again otherwise.
    fn finish_check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if run_points(cx).len() < 2 {
            return Err(Message::new("error.interpcrv_two_points"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut points = run_points(cx);
        if points.len() < 2 {
            return Ok(Made::default());
        }
        // AutoClose: a last point picked back on the first closes the curve, and that point is
        // not kept twice.
        let auto = cx.toggle(AUTO_CLOSE)
            && points.len() >= 3
            && curva_kernel::gap(points[0], points[points.len() - 1]) < 1e-9;
        if auto {
            points.pop();
        }
        let count = points.len();
        let closed = cx.mode == Some(CLOSE) || auto;
        if cx.mode == Some(SHARP) {
            // Sharp: the curve ends where it starts, with a corner there, so it is not periodic.
            if count < 3 {
                return Err(Message::new("error.curve_sharp"));
            }
            points.push(points[0]);
        }
        let (start, end) = (
            cx.aim(START_TANGENT).map(|at| toward(points[0], at)),
            cx.aim(END_TANGENT)
                .map(|at| toward(points[points.len() - 1], at)),
        );
        let curve = match spacing(cx) {
            Spacing::Chord => Curve::interpolated_with(points, closed, start, end),
            _ if start.is_some() || end.is_some() => Err(curva_kernel::KernelError(
                "tangents go with Chord knots".to_owned(),
            )),
            knots => Curve::fitted(points, closed, None, None, knots),
        }
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        Ok(Made {
            add: vec![Shape::Curve(curve)],
            message: Some(Message::with("done.interpcrv", vec![count.to_string()])),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn makes_a_curve_from_its_first_to_its_last_point() {
        let mut doc = Document::default();
        run(&mut doc, &["interpcrv", "0,0", "10,5", "20,-3", "30,4", ""]);
        let drawn = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert!(drawn[0][0].abs() < 1e-6);
        assert!((drawn[drawn.len() - 1][0] - 30.0).abs() < 1e-6);
    }

    #[test]
    fn sharp_ends_where_it_starts() {
        let mut doc = Document::default();
        run(&mut doc, &["interpcrv", "0,0", "10,0", "5,8", "sharp"]);
        let drawn = doc.state().objects[0].curve().unwrap().sample().unwrap();
        let last = drawn[drawn.len() - 1];
        assert!(last[0].abs() < 1e-6 && last[1].abs() < 1e-6);
    }

    #[test]
    fn sharp_with_two_points_makes_nothing() {
        let mut doc = Document::default();
        run(&mut doc, &["interpcrv", "0,0", "10,0", "sharp"]);
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn autoclose_closes_when_the_last_point_is_back_on_the_first() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["interpcrv", "autoclose", "0,0", "10,0", "10,10", "0,0", ""],
        );
        let drawn = doc.state().objects[0].curve().unwrap().sample().unwrap();
        let last = drawn[drawn.len() - 1];
        assert!(last[0].abs() < 1e-6 && last[1].abs() < 1e-6);
    }

    #[test]
    fn knots_uniform_spaces_the_points_differently_from_chord() {
        let points = ["0,0", "10,5", "20,-3", "30,4", ""];
        let mut chord = Document::default();
        run(&mut chord, &[&["interpcrv"][..], &points].concat());
        let mut uniform = Document::default();
        run(
            &mut uniform,
            &[&["interpcrv", "Knots=Uniform"][..], &points].concat(),
        );
        let a = chord.state().objects[0].curve().unwrap().sample().unwrap();
        let b = uniform.state().objects[0]
            .curve()
            .unwrap()
            .sample()
            .unwrap();
        let last = b[b.len() - 1];
        assert!((last[0] - 30.0).abs() < 1e-6);
        assert!(a.iter().zip(&b).any(|(p, q)| (p[1] - q[1]).abs() > 1e-6));
    }

    #[test]
    fn close_joins_it_back_to_its_start() {
        let mut doc = Document::default();
        run(&mut doc, &["interpcrv", "0,0", "10,0", "10,10", "close"]);
        let drawn = doc.state().objects[0].curve().unwrap().sample().unwrap();
        let last = drawn[drawn.len() - 1];
        assert!(last[0].abs() < 1e-6 && last[1].abs() < 1e-6);
    }
}

#[cfg(test)]
mod finish_tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn one_point_then_enter_stays_open_with_the_reason() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["interpcrv", "0,0", ""]);
        assert!(processor.prompt().unwrap().contains("two points"));
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn enter_with_no_point_ends_with_one_line() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["interpcrv", ""]);
        assert!(processor.prompt().is_none());
        assert!(processor.log().last().is_some());
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn starttangent_makes_the_curve_leave_toward_the_point_given() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "interpcrv",
                "0,0",
                "1000,0",
                "2000,1000",
                "StartTangent",
                "0,1000",
                "",
            ],
        );
        let drawn = doc.state().objects[0].curve().unwrap().sample().unwrap();
        let (dx, dy) = (drawn[1][0] - drawn[0][0], drawn[1][1] - drawn[0][1]);
        assert!(
            dy > 0.0 && dx.abs() < 0.2 * dy,
            "leaves toward +Y, got ({dx}, {dy})"
        );
    }

    #[test]
    fn a_tangent_with_two_points_makes_nothing() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["interpcrv", "0,0", "1000,0", "StartTangent", "0,1000", ""],
        );
        assert!(doc.state().objects.is_empty());
    }
}
