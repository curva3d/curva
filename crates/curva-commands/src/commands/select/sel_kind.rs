//! `SelKind`: adds every object of the same kind as the selected ones. Two objects are of one kind
//! when they are both the same object type, or, for plain geometry, both the same kind of shape
//! (curves, surfaces and solids, meshes). Only the objects that can be selected are added: visible
//! and unlocked ones, as `Document::selectable` gives them; what is already selected stays selected.

use crate::{Answer, Command, Message, Step};
use curva_document::{Document, Shape};

/// The running command.
#[derive(Default)]
pub struct SelKind;

impl Command for SelKind {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let mut selection = doc.selection();
        let chosen = selection.clone();
        let added: Vec<u64> = doc
            .selectable()
            .into_iter()
            .filter(|id| !selection.contains(id))
            .filter(|&id| chosen.iter().any(|&kind| same_kind(doc, kind, id)))
            .collect();
        let count = added.len();
        selection.extend(added);
        doc.select(&selection);
        Step::Done(Some(Message::with("done.select", vec![count.to_string()])))
    }
}

/// Whether two objects are of one kind: the same object type when both are objects, or the same
/// kind of plain geometry when neither is. An object and a plain one are not.
fn same_kind(doc: &Document, a: u64, b: u64) -> bool {
    match (doc.opo_object(a), doc.opo_object(b)) {
        (Some(x), Some(y)) => x.opo_type == y.opo_type,
        (None, None) => match (shape_kind(doc, a), shape_kind(doc, b)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        },
        _ => false,
    }
}

/// The kind of plain geometry an object is, as its shape's variant; none for an object that is
/// not there.
fn shape_kind(doc: &Document, id: u64) -> Option<std::mem::Discriminant<Shape>> {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .map(|o| std::mem::discriminant(&o.shape))
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;

    #[test]
    fn sel_kind_adds_the_walls_and_no_other_kind() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "6000,0", ""]);
        run(
            &mut doc,
            &["wall", "height", "3000", "0,3000", "6000,3000", ""],
        );
        run(&mut doc, &["door", "1500,0"]);
        let walls: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == WALL_TYPE))
            .collect();
        assert_eq!(walls.len(), 2, "two walls were made");
        doc.select(&walls[..1]);
        run(&mut doc, &["SelKind"]);
        let mut selected = doc.selection();
        selected.sort_unstable();
        let mut expected = walls.clone();
        expected.sort_unstable();
        assert_eq!(
            selected, expected,
            "both walls are selected, the door is not"
        );
    }
}
