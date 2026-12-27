//! `Revolve`, as in Rhino: spins curves about an axis into surfaces. Enter at the angle, or
//! `FullCircle`, makes a whole turn; `DeleteInput` takes the curves away. A closed curve turned
//! part of the way is closed at its ends. With `AskForStartAngle` the turn starts that far round the
//! axis from the curves, and the angle that follows is turned from there, as in Rhino 8 (measured).
//! Rhino's `Deformable`, `PointCount`
//! and `SplitAtTangents`, and Enter for the plane's Z axis, are still to come
//! (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Body, Curve, Similarity, gap, sub, unit};

/// A whole turn, in degrees.
const FULL_TURN: f64 = 360.0;
/// Shortest axis treated as real, in millimetres.
const SHORTEST_AXIS: f64 = 1e-9;
/// Copies of the curves shown turned about the axis in the preview.
const PREVIEW_STEPS: u32 = 8;
const FULL_CIRCLE: &str = "FullCircle";
const DELETE_INPUT: &str = "DeleteInput";
const ASK_FOR_START_ANGLE: &str = "AskForStartAngle";
/// The name the last start angle is remembered under.
const START_ANGLE: &str = "StartAngle";

/// Where the angle to turn through is among the answers: after the start angle, when asked.
fn angle_at(cx: &Context<'_>) -> usize {
    if cx.toggle(ASK_FOR_START_ANGLE) { 4 } else { 3 }
}

/// The recipe.
#[derive(Default)]
pub struct Revolve;

impl Recipe for Revolve {
    const NAME: &'static str = "revolve";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::finish(FULL_CIRCLE),
        OptionDef::toggle(DELETE_INPUT, false),
        OptionDef::toggle(ASK_FOR_START_ANGLE, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.revolve.objects")
                .curves()
                .offering(&[DELETE_INPUT, ASK_FOR_START_ANGLE]),
        ];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::point("prompt.revolve.axis_start")
                    .offering(&[DELETE_INPUT, ASK_FOR_START_ANGLE]),
            );
        }
        if let Some(start) = cx.values.get(1).and_then(Value::point) {
            steps.push(
                StepDef::point("prompt.revolve.axis_end")
                    .from(start)
                    .offering(&[DELETE_INPUT, ASK_FOR_START_ANGLE]),
            );
        }
        if cx.values.len() >= 3 && cx.toggle(ASK_FOR_START_ANGLE) {
            steps.push(StepDef::number("prompt.revolve.start_angle").remembered(START_ANGLE, 0.0));
        }
        if cx.values.len() >= angle_at(cx) {
            steps.push(StepDef::number("prompt.revolve.angle").remembered("Angle", FULL_TURN));
        }
        steps
    }

    /// An axis with no length, or an angle outside a whole turn, is refused with its reason, and
    /// asked again.
    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        let axis_ok = match (
            cx.values.get(1).and_then(Value::point),
            cx.values.get(2).and_then(Value::point),
        ) {
            (Some(start), Some(end)) => gap(start, end) >= SHORTEST_AXIS,
            _ => true,
        };
        if !axis_ok {
            return Err(Message::new("error.revolve.axis"));
        }
        Ok(())
    }

    /// An angle outside a whole turn is refused with its reason, and asked again.
    fn accepts(&self, cx: &Context<'_>) -> Result<(), Message> {
        let angle_ok = cx
            .values
            .get(angle_at(cx))
            .and_then(Value::number)
            .is_none_or(|degrees| degrees > 0.0 && degrees <= FULL_TURN);
        if !angle_ok {
            return Err(Message::new("error.revolve.angle"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(ids)), Some(start)) =
            (cx.values.first(), cx.values.get(1).and_then(Value::point))
        else {
            return Ok(Made::default());
        };
        let Some(end) = cx.values.get(2).and_then(Value::point) else {
            return Ok(Made::default());
        };
        let axis_line: Vec<Curve> = Curve::line(start, end).ok().into_iter().collect();
        // While the axis is being placed, only the axis shows, as turning is heavy.
        if cx.answered < 3 || gap(start, end) < SHORTEST_AXIS {
            return Ok(Made {
                guides: axis_line,
                ..Made::default()
            });
        }
        // Until an angle is given, and with Enter or FullCircle, a whole turn.
        let degrees = match (cx.mode, cx.values.get(angle_at(cx)).and_then(Value::number)) {
            (Some(FULL_CIRCLE), _) | (_, None) => FULL_TURN,
            (_, Some(degrees)) => degrees.clamp(f64::EPSILON, FULL_TURN),
        };
        let start_angle = cx
            .values
            .get(3)
            .filter(|_| cx.toggle(ASK_FOR_START_ANGLE))
            .and_then(Value::number)
            .unwrap_or(0.0);
        let turned: Vec<(u64, Curve)> = match unit(sub(end, start)) {
            Some(axis) if start_angle != 0.0 => {
                let turn = Similarity::rotation(start, axis, start_angle.to_radians());
                curves_of(cx.doc, ids)
                    .into_iter()
                    .map(|(id, curve)| (id, curve.mapped(&turn)))
                    .collect()
            }
            _ => curves_of(cx.doc, ids),
        };
        let mut made = Made {
            guides: axis_line,
            ..Made::default()
        };
        if cx.previewing {
            made.guides
                .extend(preview_steps(&turned, start, end, degrees));
        }
        for (id, curve) in turned {
            if matches!(curve, Curve::Point { .. }) {
                continue;
            }
            let cap = degrees < FULL_TURN && curve.is_closed().unwrap_or(false);
            let body = Body::revolved(&[curve], start, sub(end, start), degrees.to_radians(), cap)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            let options = curva_document::RevolveOptions {
                start,
                end,
                start_angle,
                degrees,
            };
            made.derived.push(Derived {
                shape: Shape::Body(body),
                from: id,
                history: Some(curva_document::Recipe::revolve(id, &options)),
            });
            if cx.toggle(DELETE_INPUT) {
                made.remove.push(id);
            }
        }
        made.message = Some(Message::with(
            "done.revolve",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

/// The curves turned step by step round the axis, so the preview shows the way round.
fn preview_steps(
    turned: &[(u64, Curve)],
    start: curva_kernel::Point,
    end: curva_kernel::Point,
    degrees: f64,
) -> Vec<Curve> {
    let Some(axis) = unit(sub(end, start)) else {
        return Vec::new();
    };
    (1..=PREVIEW_STEPS)
        .flat_map(|step| {
            let angle = degrees * f64::from(step) / f64::from(PREVIEW_STEPS);
            let turn = Similarity::rotation(start, axis, angle.to_radians());
            turned
                .iter()
                .map(|(_, curve)| curve.mapped(&turn))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;
    use std::f64::consts::PI;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-6 * b.abs().max(1.0)
    }

    fn selected_profile(doc: &mut Document) {
        let id = doc.add(
            Curve::polyline(
                vec![
                    [3.0, 0.0, 0.0],
                    [4.0, 0.0, 0.0],
                    [4.0, 0.0, 2.0],
                    [3.0, 0.0, 2.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.select(&[id]);
    }

    #[test]
    fn a_full_turn_about_an_axis_makes_a_ring() {
        let mut doc = Document::default();
        selected_profile(&mut doc);
        let mut processor = run(&mut doc, &["revolve", "0,0,0", "0,0,1"]);
        assert!(processor.preview(&doc, None, "").len() > 8);
        processor.submit(&mut doc, "");
        let body = doc.state().objects[1].shape.body().unwrap();
        assert!(close(body.volume().unwrap(), PI * 7.0 * 2.0));
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn the_angle_prompt_offers_the_last_angle_as_rhino_does() {
        let mut doc = Document::default();
        selected_profile(&mut doc);
        let processor = run(&mut doc, &["revolve", "0,0,0", "0,0,1"]);
        let prompt = processor.prompt().unwrap();
        assert!(prompt.contains("<360>"), "{prompt}");
    }

    #[test]
    fn part_of_a_turn_closes_the_ends() {
        let mut doc = Document::default();
        selected_profile(&mut doc);
        run(&mut doc, &["revolve", "0,0,0", "0,0,1", "90"]);
        let body = doc.state().objects[1].shape.body().unwrap();
        assert!(close(body.volume().unwrap(), PI * 7.0 * 2.0 / 4.0));
    }

    #[test]
    fn an_angle_over_a_turn_is_asked_again() {
        let mut doc = Document::default();
        selected_profile(&mut doc);
        let processor = run(&mut doc, &["revolve", "0,0,0", "0,0,1", "400"]);
        assert!(processor.is_running());
    }

    /// As Rhino 8: the turn starts the start angle round from the curves.
    #[test]
    fn ask_for_start_angle_starts_the_turn_round_from_the_curves() {
        let mut doc = Document::default();
        selected_profile(&mut doc);
        run(
            &mut doc,
            &["revolve", "askforstartangle", "0,0,0", "0,0,1", "90", "90"],
        );
        let body = doc.state().objects[1].shape.body().unwrap();
        assert!(close(body.volume().unwrap(), PI * 7.0 * 2.0 / 4.0));
        let (low, high) = body.bounds().unwrap();
        // From 90 to 180 degrees: towards -X and +Y.
        assert!(
            close(low[0], -4.0) && close(high[1], 4.0),
            "{low:?} {high:?}"
        );
        assert!(
            high[0].abs() < 1e-6 && low[1].abs() < 1e-6,
            "{low:?} {high:?}"
        );
    }

    #[test]
    fn full_circle_makes_a_whole_turn_at_once() {
        let mut doc = Document::default();
        selected_profile(&mut doc);
        run(&mut doc, &["revolve", "0,0,0", "0,0,1", "fullcircle"]);
        let body = doc.state().objects[1].shape.body().unwrap();
        assert!(close(body.volume().unwrap(), PI * 7.0 * 2.0));
    }
}
