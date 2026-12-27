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
        // A door or window goes with its wall, as in Revit and ArchiCAD: a wall's openings are
        // removed with it, so no opening is left standing in no wall.
        let mut gone = chosen.clone();
        for &id in &chosen {
            gone.extend(doc.hosted_by(id));
        }
        gone.sort_unstable();
        gone.dedup();
        doc.remove(&gone);
        Step::Done(Some(Message::with(
            "done.delete",
            vec![gone.len().to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::{Host, OpoObject, PATH};
    use curva_kernel::Curve;

    #[test]
    fn deleting_a_wall_takes_its_doors_with_it_and_undo_brings_them_back() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 2000.0)));
        let before = doc.state().clone();
        doc.select(&[wall]);
        let mut processor = run(&mut doc, &["delete"]);
        assert!(doc.opo_object(wall).is_none());
        assert!(doc.opo_object(door).is_none(), "the door goes with its wall");
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state(), &before);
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
