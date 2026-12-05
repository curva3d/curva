//! `ShowSelected`: shows the hidden objects picked, as Rhino 8 does (#851, measured 5 December
//! 2026). While it asks, the hidden objects are drawn alone and only they can be picked; those
//! picked are shown and end unselected, and a selection made beforehand is kept. Hidden objects
//! on a layer that is off or locked cannot be picked, and when every hidden object is on one,
//! Rhino says so and ends.

use crate::Message;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};
use curva_document::Document;

/// `ShowSelected`.
#[derive(Default)]
pub struct ShowSelected;

impl Recipe for ShowSelected {
    const NAME: &'static str = "ShowSelected";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if !any_to_show(cx.doc) {
            return Vec::new();
        }
        vec![
            StepDef::objects("prompt.showselected.objects")
                .hidden()
                .optional()
                .setting_selection_aside(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(answer) = cx.values.first() else {
            if cx.previewing {
                return Ok(Made::default());
            }
            // Nothing could be picked, so nothing was asked.
            return Ok(Made {
                message: Some(nothing_to_show(cx.doc)),
                ..Made::default()
            });
        };
        let picked = match answer {
            Value::Objects(ids) => ids.clone(),
            _ => Vec::new(),
        };
        Ok(Made {
            message: Some(Message::with("done.show", vec![picked.len().to_string()])),
            edits: vec![Edit::Show(picked), Edit::Select(cx.set_aside().to_vec())],
            ..Made::default()
        })
    }
}

/// Whether some hidden object can be shown.
fn any_to_show(doc: &Document) -> bool {
    doc.state()
        .objects
        .iter()
        .any(|object| doc.can_show(object))
}

/// What Rhino says when nothing can be picked: that every hidden object is on a layer that is off
/// or locked, or, with nothing hidden, that nothing was shown.
fn nothing_to_show(doc: &Document) -> Message {
    let behind_layers =
        doc.state().objects.iter().any(|object| {
            object.hidden && object.input_of.is_none() && object.space == doc.space()
        });
    if behind_layers {
        Message::new("error.showselected.layers")
    } else {
        Message::with("done.show", vec!["0".to_owned()])
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn line(doc: &mut Document, y: f64) -> u64 {
        doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap())
    }

    fn hidden(doc: &Document) -> Vec<u64> {
        let objects = &doc.state().objects;
        objects.iter().filter(|o| o.hidden).map(|o| o.id).collect()
    }

    #[test]
    fn the_hidden_objects_picked_are_shown_and_end_unselected_as_in_rhino() {
        let mut doc = Document::default();
        let a = line(&mut doc, 0.0);
        let b = line(&mut doc, 1.0);
        let c = line(&mut doc, 2.0);
        doc.hide(&[a, b, c]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ShowSelected");
        // Rhino 8: "Select objects to show", and only hidden objects can be picked meanwhile.
        let request = processor.current_request().unwrap();
        assert_eq!(request.prompt.key, "prompt.showselected.objects");
        assert!(request.hidden_only);
        doc.select(&[a, c]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(hidden(&doc), vec![b]);
        assert!(doc.selection().is_empty());
    }

    #[test]
    fn a_selection_made_beforehand_is_kept_as_in_rhino() {
        let mut doc = Document::default();
        let shown = line(&mut doc, 0.0);
        let a = line(&mut doc, 1.0);
        doc.hide(&[a]);
        doc.select(&[shown]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ShowSelected");
        // The visible object selected does not answer the prompt.
        assert!(processor.is_running());
        doc.select(&[a]);
        processor.submit(&mut doc, "");
        assert!(hidden(&doc).is_empty());
        assert_eq!(doc.selection(), vec![shown]);
    }

    #[test]
    fn enter_alone_shows_nothing_and_keeps_the_selection_as_in_rhino() {
        let mut doc = Document::default();
        let shown = line(&mut doc, 0.0);
        let a = line(&mut doc, 1.0);
        doc.hide(&[a]);
        doc.select(&[shown]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ShowSelected");
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(hidden(&doc), vec![a]);
        assert_eq!(doc.selection(), vec![shown]);
    }

    #[test]
    fn escape_gives_the_selection_back() {
        let mut doc = Document::default();
        let shown = line(&mut doc, 0.0);
        let a = line(&mut doc, 1.0);
        doc.hide(&[a]);
        doc.select(&[shown]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ShowSelected");
        processor.cancel(&mut doc);
        assert_eq!(hidden(&doc), vec![a]);
        assert_eq!(doc.selection(), vec![shown]);
    }

    #[test]
    fn a_visible_object_does_not_answer_it() {
        // Rhino 8: a visible object's id typed there added nothing, and it asked again.
        let mut doc = Document::default();
        let shown = line(&mut doc, 0.0);
        let a = line(&mut doc, 1.0);
        doc.hide(&[a]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ShowSelected");
        doc.select(&[shown]);
        processor.submit(&mut doc, "");
        assert!(processor.is_running());
        assert_eq!(hidden(&doc), vec![a]);
    }

    #[test]
    fn hidden_objects_on_a_layer_that_is_off_cannot_be_shown() {
        let mut doc = Document::default();
        let a = line(&mut doc, 0.0);
        let off = doc.add_layer("Off".to_owned());
        let b = line(&mut doc, 1.0);
        doc.move_to_layer(&[b], off);
        doc.hide(&[a, b]);
        doc.set_layer_visible(off, false);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ShowSelected");
        doc.select(&[a, b]);
        processor.submit(&mut doc, "");
        assert_eq!(hidden(&doc), vec![b]);
    }

    #[test]
    fn with_every_hidden_object_behind_its_layer_it_says_so_and_ends_as_in_rhino() {
        // Rhino 8: "All hidden objects are on layers that are off or locked."
        let mut doc = Document::default();
        let off = doc.add_layer("Off".to_owned());
        let b = line(&mut doc, 1.0);
        doc.move_to_layer(&[b], off);
        doc.hide(&[b]);
        doc.set_layer_visible(off, false);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ShowSelected");
        assert!(!processor.is_running());
        let said = processor.log().join("\n");
        assert!(said.contains("All hidden objects are on layers that are off or locked"));
        assert_eq!(hidden(&doc), vec![b]);
    }

    #[test]
    fn with_nothing_hidden_it_ends_at_once() {
        let mut doc = Document::default();
        let a = line(&mut doc, 0.0);
        doc.select(&[a]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ShowSelected");
        assert!(!processor.is_running());
        assert_eq!(doc.selection(), vec![a]);
    }

    #[test]
    fn undo_hides_them_again() {
        let mut doc = Document::default();
        let a = line(&mut doc, 0.0);
        doc.hide(&[a]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ShowSelected");
        doc.select(&[a]);
        processor.submit(&mut doc, "");
        assert!(hidden(&doc).is_empty());
        processor.submit(&mut doc, "Undo");
        assert_eq!(hidden(&doc), vec![a]);
    }
}
