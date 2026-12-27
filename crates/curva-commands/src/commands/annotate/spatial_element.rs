//! `SpatialElementSet` and `SpatialElementUnset` (VisualARQ's behaviour notes 16, "What closes off a
//! room"): a picked object of any kind closes off rooms as a wall does, until it is unset. The
//! mark is user text on the object, which the room finder reads (`curva_document::rooms`).

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::rooms::SPATIAL_KEY;

/// Asks for objects the first time, then writes `value` on the ones picked. An empty `value`
/// removes the mark.
fn mark(
    doc: &mut Document,
    answer: Option<Answer>,
    asked: &mut bool,
    value: &str,
    prompt: &'static str,
    done: &'static str,
) -> Step {
    match answer {
        None if !*asked => {
            *asked = true;
            Step::Ask(Request::new(prompt, Kind::Objects))
        }
        Some(Answer::Objects(ids)) => {
            doc.set_user_text(&ids, SPATIAL_KEY, value);
            Step::Done(Some(Message::with(done, vec![ids.len().to_string()])))
        }
        _ => unexpected(),
    }
}

/// `SpatialElementSet`: makes the picked objects close off rooms.
#[derive(Default)]
pub struct SpatialElementSet {
    asked: bool,
}

impl Command for SpatialElementSet {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        mark(
            doc,
            answer,
            &mut self.asked,
            "1",
            "prompt.spatialelementset.objects",
            "done.spatialelementset",
        )
    }
}

/// `SpatialElementUnset`: makes the picked objects stop closing off rooms.
#[derive(Default)]
pub struct SpatialElementUnset {
    asked: bool,
}

impl Command for SpatialElementUnset {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        mark(
            doc,
            answer,
            &mut self.asked,
            "",
            "prompt.spatialelementunset.objects",
            "done.spatialelementunset",
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::rooms::{SPATIAL_KEY, spatial_curves};
    use curva_kernel::Curve;

    #[test]
    fn set_marks_the_picked_curve_and_unset_takes_the_mark_away() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]).unwrap());
        let mut processor = run(&mut doc, &["SpatialElementSet"]);
        doc.select(&[line]);
        processor.submit(&mut doc, "");
        let marked = doc.state().objects.iter().find(|o| o.id == line).unwrap();
        assert!(marked.user_text.contains_key(SPATIAL_KEY));
        let mut processor = run(&mut doc, &["SpatialElementUnset"]);
        doc.select(&[line]);
        processor.submit(&mut doc, "");
        let unmarked = doc.state().objects.iter().find(|o| o.id == line).unwrap();
        assert!(!unmarked.user_text.contains_key(SPATIAL_KEY));
    }

    #[test]
    fn spatial_curves_are_none_without_a_level() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]).unwrap());
        doc.set_user_text(&[line], SPATIAL_KEY, "1");
        assert!(spatial_curves(&doc, None).is_empty());
    }
}
