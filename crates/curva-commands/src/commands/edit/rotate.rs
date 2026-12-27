//! `Rotate`, as in Rhino: turns objects about a centre on the plane being drawn on, by an angle
//! typed or between two reference points. `Copy` turns copies instead, asking again until Enter:
//! each copy turns the objects as they were, not the copy before, and Escape keeps the copies made
//! (measured in Rhino 8, 14 December). Once a rotation has finished, `UseLastCenter` turns about
//! its centre again; a rotation cancelled leaves it as it was (measured in Rhino 8).

use crate::Message;
use crate::commands::edit::parts::changed_or_parts;
use crate::commands::edit::repeat::{Next, Unit, walk};
use crate::commands::{Change, changed};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Curve, Point, Similarity, cross, dot, flattened, sub, unit};

const COPY: &str = "Copy";
const USE_LAST_CENTER: &str = "UseLastCenter";

/// The recipe.
#[derive(Default)]
pub struct Rotate;

/// The signed turn from one reference point to another about `centre`, seen along `axis`.
fn turn(axis: Point, centre: Point, first: Point, second: Point) -> Option<f64> {
    let across = |p: Point| unit(flattened(sub(p, centre), axis));
    let (from, to) = (across(first)?, across(second)?);
    Some(dot(axis, cross(from, to)).atan2(dot(from, to)))
}

/// The turn each copy makes, in radians, for the answers after the centre: each typed angle, and
/// the turn between each pair of reference points. None if a pair is no turn at all.
fn turns(cx: &Context<'_>, centre: Point, copy: bool) -> Option<Vec<f64>> {
    let [x, y] = cx.plane();
    let walked = walk(cx.values.get(2..).unwrap_or_default(), copy);
    walked
        .units
        .into_iter()
        .map(|answer| match answer {
            Unit::Number(degrees) => Some(degrees.to_radians()),
            Unit::Pair(first, second) => turn(cross(x, y), centre, first, second),
        })
        .collect()
}

impl Recipe for Rotate {
    const NAME: &'static str = "rotate";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(COPY, false),
        OptionDef::last(USE_LAST_CENTER),
    ];
    // Each copy goes in as its angle or second point is given, as Rhino's do, so Escape keeps them.
    const PLACES_AS_IT_GOES: bool = true;

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.rotate.objects")
                .offering(&[])
                .taking_parts(),
        ];
        if !cx.values.is_empty() {
            steps.push(StepDef::point("prompt.rotate.centre").offering(&[COPY, USE_LAST_CENTER]));
        }
        if let Some(centre) = cx.values.get(1).and_then(Value::point) {
            let answers = cx.values.get(2..).unwrap_or_default();
            // One question for each answer given, then the one due: with Copy, the angle or first
            // point comes again after each copy, and the second points after each pair, until Enter.
            let walked = walk(answers, cx.toggle(COPY));
            for state in walked.asked.iter().copied().chain([walked.next]) {
                let step = match state {
                    Next::Anchor => {
                        let angle = StepDef::point_or_number("prompt.rotate.angle")
                            .from(centre)
                            .offering(&[COPY]);
                        if answers.is_empty() {
                            angle
                        } else {
                            angle.optional()
                        }
                    }
                    Next::Second => StepDef::point("prompt.rotate.second")
                        .from(centre)
                        .offering(&[COPY]),
                    Next::Again => StepDef::point("prompt.rotate.second.again")
                        .from(centre)
                        .offering(&[COPY])
                        .optional(),
                    Next::Done => break,
                };
                steps.push(step);
            }
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        match cx.values.get(1).and_then(Value::point) {
            Some(centre)
                if cx.values.get(3).is_some() && turns(cx, centre, cx.toggle(COPY)).is_none() =>
            {
                Err(Message::new("error.reference_point"))
            }
            _ => Ok(()),
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(ids)), Some(centre)) =
            (cx.values.first(), cx.values.get(1).and_then(Value::point))
        else {
            return Ok(Made::default());
        };
        let mut guides: Vec<Curve> = cx.values[2..]
            .iter()
            .filter_map(Value::point)
            .filter_map(|p| Curve::line(centre, p).ok())
            .collect();
        let copy = cx.toggle(COPY);
        let Some(angles) = turns(cx, centre, copy).filter(|angles| !angles.is_empty()) else {
            // Still asking for the angle: nothing to make yet. Enter at the angle step itself, with
            // no angle, is the only ending that is an error; Enter at the centre takes its default.
            if cx.previewing || cx.values.len() < 3 || cx.values.last() != Some(&Value::Empty) {
                return Ok(Made {
                    guides,
                    ..Made::default()
                });
            }
            return Err(Message::new("error.rotate.angle"));
        };
        let [x, y] = cx.plane();
        let changes: Vec<Change> = angles
            .into_iter()
            .map(|angle| Change::Map(Similarity::rotation(centre, cross(x, y), angle)))
            .collect();
        let mut made = if copy {
            changed(cx, ids, &changes, true, |_, _| None)
        } else {
            changed_or_parts(cx, ids, changes[0], false, |_, _| None)?
        };
        made.guides.append(&mut guides);
        made.message = Some(if copy {
            Message::with(
                "done.rotate_copies",
                vec![(ids.len() * changes.len()).to_string()],
            )
        } else {
            Message::with("done.rotate", vec![ids.len().to_string()])
        });
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, Point};

    fn selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    fn start_of_first(doc: &Document) -> Point {
        doc.state().objects[0].curve().unwrap().sample().unwrap()[0]
    }

    fn close(a: Point, b: Point) -> bool {
        (0..3).all(|axis| (a[axis] - b[axis]).abs() < 1e-9)
    }

    #[test]
    fn a_typed_angle_turns_counterclockwise_in_degrees() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate", "0,0", "90"]);
        assert!(close(start_of_first(&doc), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn two_reference_points_give_the_angle_between_them() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate", "0,0", "5,0", "0,-3"]);
        assert!(close(start_of_first(&doc), [0.0, -1.0, 0.0]));
    }

    #[test]
    fn it_turns_about_the_plane_being_drawn_on() {
        let mut doc = selected_line();
        doc.set_work_plane([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        run(&mut doc, &["rotate", "0,0,0", "90"]);
        assert!(close(start_of_first(&doc), [0.0, 0.0, 1.0]));
    }

    #[test]
    fn a_reference_point_on_the_centre_changes_nothing() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["rotate", "0,0", "0,0", "1,0"]);
        assert!(close(start_of_first(&doc), [1.0, 0.0, 0.0]));
        assert!(!processor.is_running());
    }

    #[test]
    fn it_is_one_undo_step() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate", "0,0", "90", "undo"]);
        assert!(close(start_of_first(&doc), [1.0, 0.0, 0.0]));
    }

    #[test]
    fn copy_turns_a_copy_and_keeps_the_original() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate", "copy", "0,0", "90"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert!(close(start_of_first(&doc), [1.0, 0.0, 0.0]));
    }

    fn starts(doc: &Document) -> Vec<Point> {
        doc.state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().sample().unwrap()[0])
            .collect()
    }

    /// As Rhino 8 does (measured): with Copy, each typed angle makes a copy turned from the object
    /// as it was, and Enter ends the copies.
    #[test]
    fn copy_repeats_each_angle_from_the_original_until_enter() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate", "copy", "0,0", "30", "60", ""]);
        let starts = starts(&doc);
        assert_eq!(starts.len(), 3, "{starts:?}");
        let root3 = 3f64.sqrt() / 2.0;
        for wanted in [[root3, 0.5, 0.0], [0.5, root3, 0.0]] {
            assert!(
                starts.iter().any(|p| close(*p, wanted)),
                "{wanted:?} not in {starts:?}"
            );
        }
    }

    #[test]
    fn escape_keeps_the_copies_and_one_undo_takes_them_back() {
        let mut doc = selected_line();
        let mut processor = run(&mut doc, &["rotate", "copy", "0,0", "30", "60"]);
        processor.cancel(&mut doc);
        assert_eq!(doc.state().objects.len(), 3);
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 1);
    }

    /// As Rhino 8 does (measured): after an angle copy, a point starts a pair of reference points.
    #[test]
    fn a_point_after_an_angle_copy_starts_a_pair() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate", "copy", "0,0", "30", "1,0", "0,1", ""]);
        let starts = starts(&doc);
        assert_eq!(starts.len(), 3, "{starts:?}");
        assert!(
            starts.iter().any(|p| close(*p, [0.0, 1.0, 0.0])),
            "{starts:?}"
        );
    }

    /// As Rhino 8 does (measured): later second points turn from the same first reference point.
    #[test]
    fn second_points_repeat_from_the_first_as_rhino_does() {
        let mut doc = selected_line();
        run(
            &mut doc,
            &["rotate", "copy", "0,0", "1,0", "0,1", "0,-1", ""],
        );
        let starts = starts(&doc);
        assert_eq!(starts.len(), 3, "{starts:?}");
        for wanted in [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]] {
            assert!(
                starts.iter().any(|p| close(*p, wanted)),
                "{wanted:?} not in {starts:?}"
            );
        }
    }

    #[test]
    fn use_last_center_turns_about_the_last_rotation_s_centre() {
        // Measured in Rhino 8: about (5,0,0) by 90, then UseLastCenter by 90 again:
        // (6,0)-(7,0) goes to (5,1)-(5,2), then to (4,0)-(3,0).
        let mut doc = Document::default();
        let id = doc.add(Curve::line([6.0, 0.0, 0.0], [7.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["rotate"]);
        assert!(!processor.prompt().unwrap().contains("UseLastCenter"));
        run(&mut doc, &["rotate", "5,0,0", "90"]);
        assert!(close(start_of_first(&doc), [5.0, 1.0, 0.0]));
        let processor = run(&mut doc, &["rotate"]);
        assert!(processor.prompt().unwrap().contains("UseLastCenter"));
        let processor = run(&mut doc, &["rotate", "1,1"]);
        assert!(!processor.prompt().unwrap().contains("UseLastCenter"));
        run(&mut doc, &["rotate", "uselastcenter", "90"]);
        assert!(close(start_of_first(&doc), [4.0, 0.0, 0.0]));
    }

    #[test]
    fn a_rotation_cancelled_leaves_the_last_centre() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate", "5,0,0", "90"]);
        let mut processor = run(&mut doc, &["rotate", "0,0"]);
        processor.cancel(&mut doc);
        let before = start_of_first(&doc);
        run(&mut doc, &["rotate", "uselastcenter", "180"]);
        // A half turn about (5,0,0).
        assert!(close(
            start_of_first(&doc),
            [10.0 - before[0], -before[1], 0.0]
        ));
    }
}
