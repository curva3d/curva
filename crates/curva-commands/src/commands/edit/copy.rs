//! `Copy`, as in Rhino: places copies of objects at each point given, until Enter. Enter for the
//! point to copy from takes the middle of the box around them, as in Rhino 8. `InPlace` adds a
//! copy where the objects are and ends; `Vertical` places copies straight up or down from the
//! plane being drawn on. Rhino's `FromLastPoint`, `UseLastDistance` and `UseLastDirection` are
//! still to come (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::edit::move_objects::{end, end_step, start};
use crate::commands::{Change, changed};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::sub;

const VERTICAL: &str = "Vertical";
const IN_PLACE: &str = "InPlace";

/// The recipe.
#[derive(Default)]
pub struct CopyObjects;

impl Recipe for CopyObjects {
    const NAME: &'static str = "copy";
    const PLACES_AS_IT_GOES: bool = true;
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(VERTICAL, false),
        OptionDef::finish(IN_PLACE),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.copy.objects").offering(&[])];
        if cx.values.is_empty() {
            return steps;
        }
        steps.push(
            StepDef::point("prompt.copy.from")
                .offering(&[IN_PLACE])
                .optional(),
        );
        let Some(from) = start(cx, 1) else {
            return steps;
        };
        // One step per copy placed, then one more, which Enter answers to end.
        for _ in 2..cx.values.len() {
            steps.push(end_step(cx, "prompt.copy.to", from).offering(&[VERTICAL]));
        }
        // Enter for the point to copy from does not end the copies.
        if cx.values.len() == 2 || cx.values.last() != Some(&Value::Empty) {
            steps.push(
                end_step(cx, "prompt.copy.to", from)
                    .offering(&[VERTICAL])
                    .optional(),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let mut changes: Vec<Change> = Vec::new();
        let mut guides = Vec::new();
        if let Some(from) = start(cx, 1) {
            for value in &cx.values[2..] {
                if let Some(to) = end(cx, from, Some(value)) {
                    changes.push(Change::Move(sub(to, from)));
                    guides.extend(curva_kernel::Curve::line(from, to).ok());
                }
            }
        }
        if cx.mode == Some(IN_PLACE) {
            changes.push(Change::Move([0.0; 3]));
        }
        let mut made = changed(cx, ids, &changes, true, |_, _| None);
        let count = made.derived.len();
        made.guides.extend(guides);
        made.message = Some(Message::with("done.copy", vec![count.to_string()]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn one_selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    #[test]
    fn enter_copies_from_the_middle_of_the_box_and_goes_on_placing() {
        let mut doc = one_selected_line();
        let processor = run(&mut doc, &["copy"]);
        assert!(
            processor
                .prompt()
                .unwrap()
                .starts_with("Point to copy from. Press Enter to use bounding box center")
        );
        let processor = run(&mut doc, &["copy", "", "5,0", "0,5"]);
        assert!(processor.is_running(), "Enter for the start ends nothing");
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3);
        assert_eq!(
            *objects[1].curve().unwrap(),
            Curve::line([4.5, 0.0, 0.0], [5.5, 0.0, 0.0]).unwrap()
        );
        assert_eq!(
            *objects[2].curve().unwrap(),
            Curve::line([-0.5, 5.0, 0.0], [0.5, 5.0, 0.0]).unwrap()
        );
    }

    #[test]
    fn places_a_copy_at_each_point_and_keeps_the_original() {
        let mut doc = one_selected_line();
        run(&mut doc, &["copy", "0,0", "5,0", "0,5", ""]);
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3);
        assert_eq!(
            *objects[0].curve().unwrap(),
            Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap()
        );
        assert_eq!(
            *objects[1].curve().unwrap(),
            Curve::line([5.0, 0.0, 0.0], [6.0, 0.0, 0.0]).unwrap()
        );
        assert_eq!(
            *objects[2].curve().unwrap(),
            Curve::line([0.0, 5.0, 0.0], [1.0, 5.0, 0.0]).unwrap()
        );
    }

    #[test]
    fn a_solid_being_copied_shows_where_the_copy_goes() {
        let mut doc = Document::default();
        let id = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["copy", "0,0"]);
        let bodies = processor.preview_bodies(&doc, Some([5.0, 0.0, 0.0]), "");
        assert_eq!(bodies.len(), 1, "the copy follows the pointer");
        let (low, _) = bodies[0].bounds().unwrap();
        assert!((low[0] - 5.0).abs() < 1e-9, "{low:?}");
    }

    #[test]
    fn a_block_being_copied_shows_its_lines_and_solids() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let cube = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        let (_, instance) = doc.define_block("Chair".to_owned(), [0.0; 3], &[line, cube]);
        doc.select(&[instance]);
        let processor = run(&mut doc, &["copy", "0,0"]);
        let at = Some([5.0, 0.0, 0.0]);
        assert_eq!(processor.preview_bodies(&doc, at, "").len(), 1, "its solid");
        assert!(processor.preview(&doc, at, "").len() > 1, "its lines");
    }

    #[test]
    fn undo_removes_all_the_copies_at_once() {
        let mut doc = one_selected_line();
        let before = doc.state().clone();
        run(&mut doc, &["cp", "0,0", "5,0", "9,0", "", "undo"]);
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn in_place_adds_a_copy_where_the_objects_are() {
        let mut doc = one_selected_line();
        run(&mut doc, &["copy", "inplace"]);
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 2);
        assert_eq!(objects[0].shape, objects[1].shape);
    }
}
