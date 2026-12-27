//! `Rotate3D`, as in Rhino: turns objects about the line through two points, by an angle typed.
//! `Copy` makes a copy for each angle instead, asking again until Enter; each copy turns the
//! objects as they were, not the copy before (measured in Rhino 8, 14 December). `UseLastAxis`
//! turns about the line of the last rotation that finished.

use crate::Message;
use crate::commands::{Change, changed};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Curve, Similarity, sub, unit};

const COPY: &str = "Copy";
const USE_LAST_AXIS: &str = "UseLastAxis";

/// The recipe.
#[derive(Default)]
pub struct Rotate3D;

/// The angles answered so far, in degrees: the answers after the objects and the two axis points.
/// Whether the chosen objects include a wall and the axis from `start` to `end` is not vertical.
fn tilts_a_wall(cx: &Context<'_>, start: curva_kernel::Point, end: curva_kernel::Point) -> bool {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return false;
    };
    let Some(axis) = unit(sub(end, start)) else {
        return false;
    };
    if axis[2].abs() > 0.999 {
        return false;
    }
    ids.iter().any(|id| {
        cx.doc
            .opo_object(*id)
            .is_some_and(|object| object.opo_type.starts_with("IfcWall"))
    })
}

fn angles(cx: &Context<'_>) -> Vec<f64> {
    cx.values
        .iter()
        .skip(3)
        .filter_map(|value| match value {
            Value::Number(degrees) => Some(*degrees),
            _ => None,
        })
        .collect()
}

impl Recipe for Rotate3D {
    const NAME: &'static str = "rotate3d";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(COPY, false),
        OptionDef::last_line(USE_LAST_AXIS),
    ];
    // Each copy goes in as its angle is given, so Escape keeps those made, as Rhino's do.
    const PLACES_AS_IT_GOES: bool = true;

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.rotate.objects").offering(&[])];
        if cx.values.is_empty() {
            return steps;
        }
        steps.push(StepDef::point("prompt.rotate3d.start").offering(&[USE_LAST_AXIS]));
        let Some(start) = cx.values.get(1).and_then(Value::point) else {
            return steps;
        };
        steps.push(
            StepDef::point("prompt.rotate3d.end")
                .from(start)
                .offering(&[]),
        );
        if cx.values.get(2).and_then(Value::point).is_none() {
            return steps;
        }
        // The first angle is asked. With Copy, each answer is followed by one more, until an empty
        // answer (Enter) ends them, as in copy.rs.
        let answered = cx.values.get(3..).unwrap_or_default();
        let more =
            answered.is_empty() || (cx.toggle(COPY) && answered.last() != Some(&Value::Empty));
        let count = if more {
            answered.len() + 1
        } else {
            answered.len()
        };
        for index in 0..count {
            let angle = StepDef::number("prompt.rotate3d.angle").offering(&[COPY]);
            steps.push(if index == 0 { angle } else { angle.optional() });
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        match (
            cx.values.get(1).and_then(Value::point),
            cx.values.get(2).and_then(Value::point),
        ) {
            (Some(start), Some(end)) if unit(sub(end, start)).is_none() => {
                Err(Message::new("error.reference_point"))
            }
            // A wall stands upright: turning it about a horizontal axis would tilt it.
            (Some(start), Some(end)) if tilts_a_wall(cx, start, end) => {
                Err(Message::new("error.tilt_wall"))
            }
            _ => Ok(()),
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(ids)), Some(start), Some(end)) = (
            cx.values.first(),
            cx.values.get(1).and_then(Value::point),
            cx.values.get(2).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        let Some(axis) = unit(sub(end, start)) else {
            return Ok(Made::default());
        };
        let changes: Vec<Change> = angles(cx)
            .into_iter()
            .map(|degrees| Change::Map(Similarity::rotation(start, axis, degrees.to_radians())))
            .collect();
        if changes.is_empty() {
            // Until an angle is typed, the axis alone shows where the objects will turn.
            return Ok(Made {
                guides: Curve::line(start, end).into_iter().collect(),
                ..Made::default()
            });
        }
        let mut made = changed(cx, ids, &changes, cx.toggle(COPY), |_, _| None);
        made.message = Some(if cx.toggle(COPY) {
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
    use curva_kernel::Curve;

    fn selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0, 1.0, 0.0], [0.0, 2.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    #[test]
    fn objects_turn_about_the_line_right_handed() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate3d", "0,0,0", "1,0,0", "90"]);
        let start = doc.state().objects[0].curve().unwrap().sample().unwrap()[0];
        assert!(
            start[1].abs() < 1e-9 && (start[2] - 1.0).abs() < 1e-9,
            "{start:?}"
        );
    }

    #[test]
    fn a_line_with_no_length_changes_nothing() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["rotate3d", "1,1,1", "1,1,1"]);
        assert!(!processor.is_running());
        assert_eq!(
            doc.state().objects[0].curve().unwrap().sample().unwrap()[0],
            [0.0, 1.0, 0.0]
        );
    }

    #[test]
    fn the_preview_follows_a_typed_angle() {
        let mut doc = selected_line();
        let mut processor = crate::Processor::default();
        for typed in ["rotate3d", "0,0,0", "1,0,0"] {
            processor.submit(&mut doc, typed);
        }
        assert_eq!(processor.preview(&doc, None, "90").len(), 1);
    }

    fn starts(doc: &Document) -> Vec<[f64; 3]> {
        doc.state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().sample().unwrap()[0])
            .collect()
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|axis| (a[axis] - b[axis]).abs() < 1e-9)
    }

    #[test]
    fn copy_turns_a_copy_for_each_angle_and_keeps_the_original() {
        let mut doc = selected_line();
        run(
            &mut doc,
            &["rotate3d", "0,0,0", "1,0,0", "copy", "30", "60", ""],
        );
        let starts = starts(&doc);
        assert_eq!(starts.len(), 3, "{starts:?}");
        // Each copy turns the original: the 60 copy is not the 30 copy turned again.
        let root3 = 3f64.sqrt() / 2.0;
        for wanted in [[0.0, 1.0, 0.0], [0.0, root3, 0.5], [0.0, 0.5, root3]] {
            assert!(
                starts.iter().any(|p| close(*p, wanted)),
                "{wanted:?} not in {starts:?}"
            );
        }
    }

    #[test]
    fn one_undo_takes_back_the_whole_copy_run() {
        let mut doc = selected_line();
        run(
            &mut doc,
            &["rotate3d", "0,0,0", "1,0,0", "copy", "30", "60", ""],
        );
        assert_eq!(starts(&doc).len(), 3);
        assert!(doc.undo());
        assert_eq!(starts(&doc), vec![[0.0, 1.0, 0.0]]);
    }

    #[test]
    fn escape_keeps_the_copies_made_as_rhino_does() {
        let mut doc = selected_line();
        let mut processor = run(
            &mut doc,
            &["rotate3d", "0,0,0", "1,0,0", "copy", "30", "60"],
        );
        processor.cancel(&mut doc);
        assert_eq!(starts(&doc).len(), 3);
    }

    #[test]
    fn copy_is_remembered_for_the_next_run() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0, 1.0, 0.0], [0.0, 2.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["rotate3d", "0,0,0", "1,0,0", "copy", "90", ""]);
        assert_eq!(doc.state().objects.len(), 2);
        doc.select(&[id]);
        run(&mut doc, &["rotate3d", "0,0,0", "1,0,0", "90", ""]);
        assert_eq!(doc.state().objects.len(), 3);
    }

    /// A wall turned about a horizontal axis would tilt, so it is refused and nothing moves.
    #[test]
    fn a_wall_is_refused_a_tilting_turn_with_a_reason() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        doc.select(&[wall]);
        let before = doc.state().clone();
        let processor = run(&mut doc, &["rotate3d", "0,0,0", "1000,0,0", "90"]);
        let last = processor.log().len() - 1;
        assert!(processor.is_error_line(last), "{:?}", processor.log());
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn use_last_axis_is_offered_once_there_is_an_axis() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["rotate3d"]);
        assert!(!processor.prompt().unwrap().contains("UseLastAxis"));
        run(&mut doc, &["rotate3d", "0,0,0", "1,0,0", "90"]);
        let processor = run(&mut doc, &["rotate3d"]);
        assert!(processor.prompt().unwrap().contains("UseLastAxis"));
    }

    #[test]
    fn use_last_axis_turns_about_the_last_axis() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate3d", "0,0,0", "1,0,0", "90"]);
        run(&mut doc, &["rotate3d", "uselastaxis", "90"]);
        assert!(
            close(starts(&doc)[0], [0.0, -1.0, 0.0]),
            "{:?}",
            starts(&doc)
        );
    }

    #[test]
    fn a_rotation_cancelled_leaves_the_last_axis() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate3d", "0,0,0", "1,0,0", "90"]);
        let mut processor = run(&mut doc, &["rotate3d", "0,0,0", "0,0,1"]);
        processor.cancel(&mut doc);
        run(&mut doc, &["rotate3d", "uselastaxis", "90"]);
        assert!(
            close(starts(&doc)[0], [0.0, -1.0, 0.0]),
            "{:?}",
            starts(&doc)
        );
    }

    #[test]
    fn new_forgets_the_last_axis() {
        let mut doc = selected_line();
        run(&mut doc, &["rotate3d", "0,0,0", "1,0,0", "90"]);
        run(&mut doc, &["new", "no"]);
        let id = doc.add(Curve::line([0.0, 1.0, 0.0], [0.0, 2.0, 0.0]).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["rotate3d"]);
        assert!(!processor.prompt().unwrap().contains("UseLastAxis"));
    }

    /// Curva reads its own files into a fresh model, which forgets the remembered options as New
    /// does. The other formats keep them (see `through_the_list` in `open.rs`).
    #[test]
    fn open_forgets_the_last_axis_as_new_does() {
        let folder =
            std::env::temp_dir().join(format!("curva-rotate3d-open-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let typed = folder.join("model.curva").display().to_string();
        run(&mut selected_line(), &["save", &typed]);
        let mut doc = selected_line();
        run(&mut doc, &["rotate3d", "0,0,0", "1,0,0", "90"]);
        run(&mut doc, &["open", "no", &typed]);
        let id = doc.add(Curve::line([0.0, 1.0, 0.0], [0.0, 2.0, 0.0]).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["rotate3d"]);
        assert!(!processor.prompt().unwrap().contains("UseLastAxis"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
