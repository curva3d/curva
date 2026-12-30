//! `OffsetSrf`, as in Rhino: a copy of surfaces or solids at a distance; Enter uses the last one.
//! `Solid` thickens an open surface into a solid between where it was and the copy;
//! `DeleteInput` takes the originals away; `FlipAll` offsets to the other side; `BothSides`
//! makes a copy on each side. Rhino's `Corner`, `ThroughPoint`, `Loose` and `Tolerance` are still
//! to come (`docs/commands/rhino-reference.md`). `BothSides` and `FlipAll` are built from the
//! option names, unconfirmed against Rhino's results.

use crate::Message;
use crate::commands::bodies_of;
use crate::recipe::{Background, Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;

/// Shortest offset treated as real, in millimetres.
const SHORTEST: f64 = 1e-9;
const SOLID: &str = "Solid";
const DELETE_INPUT: &str = "DeleteInput";
const FLIP_ALL: &str = "FlipAll";
const BOTH_SIDES: &str = "BothSides";

/// The recipe.
#[derive(Default)]
pub struct OffsetSrf;

impl Recipe for OffsetSrf {
    const NAME: &'static str = "offsetsrf";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(SOLID, false),
        OptionDef::toggle(DELETE_INPUT, false),
        OptionDef::toggle(FLIP_ALL, false),
        OptionDef::toggle(BOTH_SIDES, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.offsetsrf.objects")
                .bodies()
                .offering(&[]),
        ];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::number("prompt.offsetsrf.distance").remembered_length("Distance", 1.0),
            );
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if let Some(distance) = cx.values.get(1).and_then(Value::number)
            && distance.abs() <= SHORTEST
        {
            return Err(Message::new("error.bad_distance"));
        }
        // A closed solid has no open surface to thicken: refuse before the engine is called.
        if cx.toggle(SOLID)
            && let Some(Value::Objects(ids)) = cx.values.first()
            && bodies_of(cx.doc, ids)
                .iter()
                .any(|(_, body)| body.is_solid())
        {
            return Err(Message::new("error.offset_closed_solid"));
        }
        Ok(())
    }

    /// The offset runs on its own thread against a copy of the model (see [`Background`]): a
    /// large solid takes a while.
    fn background(&self, _cx: &Context<'_>) -> Option<Background> {
        // A single engine call per solid, so it cannot stop between faces; a stopped result is
        // dropped anyway.
        Some(Box::new(
            |cx: &Context<'_>, _stopping: &dyn Fn() -> bool| OffsetSrf.make(cx),
        ))
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(ids)), Some(distance)) =
            (cx.values.first(), cx.values.get(1).and_then(Value::number))
        else {
            return Ok(Made::default());
        };
        if distance.abs() <= SHORTEST {
            return Ok(Made::default());
        }
        // FlipAll offsets to the other side; BothSides makes a copy on each side.
        let toward = if cx.toggle(FLIP_ALL) {
            -distance
        } else {
            distance
        };
        let sides: &[f64] = if cx.toggle(BOTH_SIDES) {
            &[toward, -toward]
        } else {
            &[toward]
        };
        let mut made = Made::default();
        for (id, body) in bodies_of(cx.doc, ids) {
            for &side in sides {
                let copy = body
                    .offset(side, cx.toggle(SOLID))
                    .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
                made.derived.push(Derived {
                    shape: Shape::Body(copy),
                    from: id,
                    history: None,
                });
            }
            if cx.toggle(DELETE_INPUT) {
                made.remove.push(id);
            }
        }
        made.message = Some(Message::with(
            "done.offsetsrf",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    fn selected_sheet(doc: &mut Document) {
        let square = Curve::polyline(
            vec![
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let id = doc.add_body(Body::planar(&[square]).unwrap());
        doc.select(&[id]);
    }

    #[test]
    fn a_surface_is_copied_at_the_distance() {
        let mut doc = Document::default();
        selected_sheet(&mut doc);
        let mut processor = run(&mut doc, &["offsetsrf"]);
        assert!(!processor.preview(&doc, None, "3").is_empty());
        processor.submit(&mut doc, "3");
        assert_eq!(doc.state().objects.len(), 2);
        let (low, _) = doc.state().objects[1]
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        assert!((low[2].abs() - 3.0).abs() < 1e-6);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn solid_thickens_the_surface() {
        let mut doc = Document::default();
        selected_sheet(&mut doc);
        run(&mut doc, &["offsetsrf", "Solid", "2"]);
        let volume = doc.state().objects[1]
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 200.0).abs() < 1e-3);
    }

    #[test]
    fn solid_on_a_closed_solid_is_refused_and_nothing_is_added() {
        let mut doc = Document::default();
        let cube = doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap());
        doc.select(&[cube]);
        run(&mut doc, &["offsetsrf", "Solid", "2"]);
        assert_eq!(doc.state().objects.len(), 1, "the box was changed");
        let volume = doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 1000.0).abs() < 1e-6);
    }

    #[test]
    fn delete_input_takes_the_original_away() {
        let mut doc = Document::default();
        selected_sheet(&mut doc);
        run(&mut doc, &["offsetsrf", "deleteinput", "2"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn flip_all_offsets_to_the_other_side() {
        let mut doc = Document::default();
        selected_sheet(&mut doc);
        run(&mut doc, &["offsetsrf", "FlipAll", "1"]);
        let copy = doc.state().objects.last().unwrap().shape.body().unwrap();
        let (lo, _) = copy.bounds().unwrap();
        assert!((lo[2] + 1.0).abs() < 1e-6, "{lo:?}");
    }

    #[test]
    fn both_sides_makes_a_copy_on_each_side() {
        let mut doc = Document::default();
        selected_sheet(&mut doc);
        run(&mut doc, &["offsetsrf", "BothSides", "1"]);
        // The sheet, then one copy on each side.
        assert_eq!(doc.state().objects.len(), 3);
        let heights: Vec<f64> = doc.state().objects[1..]
            .iter()
            .map(|o| o.shape.body().unwrap().bounds().unwrap().0[2])
            .collect();
        assert!(
            heights.iter().any(|z| (z - 1.0).abs() < 1e-6),
            "{heights:?}"
        );
        assert!(
            heights.iter().any(|z| (z + 1.0).abs() < 1e-6),
            "{heights:?}"
        );
    }
}

/// The background path: the offset is worked out on its own thread, and the result is only put
/// in if the model is still the one it was worked out from.
#[cfg(test)]
mod background_tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    fn selected_sheet(doc: &mut Document) {
        let square = Curve::polyline(
            vec![
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let id = doc.add_body(Body::planar(&[square]).unwrap());
        doc.select(&[id]);
    }

    /// A processor that shows its work, as the interface does: the offset is left running until
    /// it is polled.
    fn offset_running(doc: &mut Document) -> Processor {
        doc.set_formats(curva_formats::all());
        let mut processor = Processor::default();
        processor.use_file_dialogs(true);
        processor.submit(doc, "offsetsrf");
        processor.submit(doc, "3");
        processor
    }

    #[test]
    fn escape_leaves_the_model_unchanged_while_it_runs() {
        let mut doc = Document::default();
        selected_sheet(&mut doc);
        let before = doc.state().clone();
        let mut processor = offset_running(&mut doc);
        assert!(processor.working().is_some(), "the offset is running");
        assert_eq!(doc.state(), &before, "nothing is put in while it runs");
        processor.cancel(&mut doc);
        assert!(processor.working().is_none());
        assert_eq!(doc.state(), &before, "Escape leaves the model as it was");
        assert!(!processor.poll(&mut doc), "nothing is left to finish");
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn typing_waits_while_it_runs_and_is_not_taken_as_an_answer() {
        let mut doc = Document::default();
        selected_sheet(&mut doc);
        let mut processor = offset_running(&mut doc);
        let lines = processor.log().len();
        processor.submit(&mut doc, "7");
        assert!(processor.working().is_some(), "still running");
        assert_eq!(processor.log().len(), lines + 1, "one note, no answer");
        while processor.poll(&mut doc) {}
        let (low, _) = doc.state().objects[1]
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        assert!(
            (low[2].abs() - 3.0).abs() < 1e-6,
            "the offset is at 3, not 7"
        );
    }

    #[test]
    fn a_result_is_dropped_when_the_model_changed_while_it_ran() {
        let mut doc = Document::default();
        selected_sheet(&mut doc);
        let mut processor = offset_running(&mut doc);
        doc.add_shape(curva_document::Shape::Curve(
            Curve::line([50.0, 0.0, 0.0], [51.0, 0.0, 0.0]).unwrap(),
        ));
        while processor.poll(&mut doc) {}
        assert_eq!(
            doc.state().objects.len(),
            2,
            "the sheet and the line added meanwhile; no offset copy"
        );
        assert!(
            processor
                .log()
                .last()
                .is_some_and(|line| line.contains("changed while"))
        );
    }

    #[test]
    fn a_background_offset_is_one_undo_step() {
        let mut doc = Document::default();
        selected_sheet(&mut doc);
        let mut processor = offset_running(&mut doc);
        while processor.poll(&mut doc) {}
        assert_eq!(doc.state().objects.len(), 2);
        processor.submit(&mut doc, "undo");
        assert_eq!(
            doc.state().objects.len(),
            1,
            "one undo takes the whole offset"
        );
    }
}
