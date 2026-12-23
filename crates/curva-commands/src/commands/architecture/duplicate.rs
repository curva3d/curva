//! `Duplicate`: copies the selected objects in place and selects the copies. A copy with no move keeps
//! the object's whole shape, its OPO memory included, so a copied window is still a window. All the
//! copies are one undo step.

use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct Duplicate;

impl Command for Duplicate {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let ids = doc.selection();
        if ids.is_empty() {
            return Step::Done(None);
        }
        let mark = doc.undo_mark();
        let before = doc.state().clone();
        let copies = doc.copy(&ids, [0.0, 0.0, 0.0]);
        doc.squash_undo(mark, before);
        let count = copies.len();
        doc.select(&copies);
        Step::Done(Some(Message::with("done.select", vec![count.to_string()])))
    }
}

#[cfg(test)]
mod tests {
    use super::Duplicate;
    use crate::Command;
    use curva_architecture::windows::WINDOW_TYPE;
    use curva_document::opo::{Host, OpoObject};
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    #[test]
    fn duplicate_copies_a_window_in_place_as_one_undo_step() {
        let mut doc = Document::default();
        let wall = doc.add_shape(Shape::Curve(Curve::Point {
            at: [0.0, 0.0, 0.0],
        }));
        let window = doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 1000.0)));
        doc.select(&[window]);
        let mut cmd = Duplicate;
        cmd.step(&mut doc, None);
        let copy = doc.selection()[0];
        assert_ne!(copy, window);
        assert_eq!(
            doc.opo_object(copy).map(|o| o.opo_type.clone()),
            Some(WINDOW_TYPE.to_owned())
        );
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 2, "one undo takes the copy back");
    }
}
