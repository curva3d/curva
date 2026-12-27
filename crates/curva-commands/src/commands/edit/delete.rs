//! `Delete`: removes objects, or picked faces of solids. A face taken off leaves the solid open,
//! as in Rhino; the last face of an object takes the object with it.

use crate::commands::{ask_objects, objects_or_selection};
use crate::{Answer, Command, Message, Step};
use curva_document::{Document, Shape};

/// The running command.
#[derive(Default)]
pub struct Delete;

impl Command for Delete {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(chosen) = objects_or_selection(doc, answer.clone()) else {
            if doc.has_picked_parts() && answer.is_none() {
                return delete_picked_faces(doc);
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

/// Takes the picked faces off their solids in one step. Edges, corners and points picked with
/// them are not deleted; those are refused with a reason, as there is nothing to take off.
fn delete_picked_faces(doc: &mut Document) -> Step {
    let picked = doc.face_selection();
    if picked.is_empty() {
        return Step::Failed(Message::new("error.delete_parts"));
    }
    let mut owners: Vec<u64> = picked.iter().map(|(id, _)| *id).collect();
    owners.sort_unstable();
    owners.dedup();
    let mut deleted = 0;
    let mut opened = false;
    for id in owners {
        let Some(body) = doc
            .state()
            .objects
            .iter()
            .find(|object| object.id == id)
            .and_then(|object| object.shape.body().cloned())
        else {
            continue;
        };
        let (Ok(count), Ok(was_naked)) = (body.face_count(), body.naked_edges()) else {
            return Step::Failed(Message::new("error.delete_faces_failed"));
        };
        let gone: Vec<usize> = picked
            .iter()
            .filter(|(owner, _)| *owner == id)
            .map(|(_, face)| *face)
            .collect();
        deleted += gone.len();
        let keep: Vec<usize> = (0..count).filter(|face| !gone.contains(face)).collect();
        if keep.is_empty() {
            doc.remove(&[id]);
            continue;
        }
        let Ok(left) = body.faces_only(&keep) else {
            return Step::Failed(Message::new("error.delete_faces_failed"));
        };
        // A solid that was closed and now has an edge with one face is open.
        if was_naked.is_empty() && left.naked_edges().is_ok_and(|naked| !naked.is_empty()) {
            opened = true;
        }
        doc.replace_shape(id, Shape::Body(left));
    }
    doc.clear_picked_parts();
    let key = if opened {
        "done.deletefaces_open"
    } else {
        "done.deletefaces"
    };
    Step::Done(Some(Message::with(key, vec![deleted.to_string()])))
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
    fn a_picked_face_comes_off_and_the_solid_is_open() {
        let mut doc = Document::default();
        let cube = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.select_faces(&[(cube, 0)]);
        let before = doc.state().clone();
        let processor = run(&mut doc, &["delete"]);
        let last = processor.log().len() - 1;
        assert!(
            !processor.is_error_line(last),
            "the result is not a refusal"
        );
        assert_eq!(doc.state().objects.len(), 1, "the other five faces stay");
        let body = doc.state().objects[0].shape.body().unwrap();
        assert_eq!(body.face_count().unwrap(), 5);
        assert!(
            !body.naked_edges().unwrap().is_empty(),
            "the solid is now open"
        );
        let mut processor = processor;
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state(), &before, "one undo step puts the face back");
    }

    #[test]
    fn the_last_face_takes_the_object_with_it() {
        let mut doc = Document::default();
        let cube = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        let all: Vec<(u64, usize)> = (0..6).map(|face| (cube, face)).collect();
        doc.select_faces(&all);
        run(&mut doc, &["delete"]);
        assert!(doc.state().objects.is_empty());
    }
}
