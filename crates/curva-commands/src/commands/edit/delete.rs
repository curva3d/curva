//! `Delete`: removes objects.

use crate::commands::{ask_objects, objects_or_selection};
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct Delete;

impl Command for Delete {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(chosen) = objects_or_selection(doc, answer.clone()) else {
            // Picked faces, edges or points are not objects: deleting them is not built yet, so
            // say so rather than ask for whole objects as if nothing were picked.
            if doc.has_picked_parts() && answer.is_none() {
                return Step::Failed(Message::new("error.delete_parts"));
            }
            return ask_objects("prompt.delete.objects");
        };
        doc.remove(&chosen);
        Step::Done(Some(Message::with(
            "done.delete",
            vec![chosen.len().to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    #[test]
    fn removes_the_selection_and_undo_restores_it() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let before = doc.state().clone();
        let mut processor = run(&mut doc, &["delete"]);
        assert!(doc.state().objects.is_empty());
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn a_picked_face_is_not_deleted_with_its_whole_object() {
        let mut doc = Document::default();
        let plane = Body::ruled(
            &Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap(),
            &Curve::line([0.0, 10.0, 0.0], [10.0, 10.0, 0.0]).unwrap(),
            false,
        )
        .unwrap();
        let id = doc.add_body(plane);
        doc.select_faces(&[(id, 0)]);
        let processor = run(&mut doc, &["delete"]);
        let last = processor.log().len() - 1;
        assert!(processor.is_error_line(last), "the refusal says why");
        assert_eq!(doc.state().objects.len(), 1, "the object is kept");
    }
}
