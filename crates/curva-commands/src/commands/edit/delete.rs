//! `Delete`: removes objects.

use crate::commands::{ask_objects, objects_or_selection};
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct Delete;

impl Command for Delete {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(chosen) = objects_or_selection(doc, answer) else {
            return ask_objects("prompt.delete.objects");
        };
        // A wall takes the doors and windows hosted in it, as a wall in a building does: they are
        // removed in the same step, so undo brings them back with it.
        let mut removing = chosen.clone();
        for id in &chosen {
            removing.extend(doc.hosted_by(*id));
        }
        doc.remove(&removing);
        Step::Done(Some(Message::with(
            "done.delete",
            vec![removing.len().to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn deleting_a_wall_takes_the_doors_and_windows_in_it() {
        let mut doc = curva_document::Document::default();
        crate::commands::run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        crate::commands::run(&mut doc, &["door", "2000,300"]);
        let wall = doc.state().objects[0].id;
        doc.select(&[wall]);
        crate::commands::run(&mut doc, &["delete"]);
        assert!(
            doc.state().objects.is_empty(),
            "the wall and its door are gone"
        );
        doc.undo();
        assert_eq!(
            doc.state().objects.len(),
            2,
            "undo brings back the wall and its door"
        );
    }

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
}
