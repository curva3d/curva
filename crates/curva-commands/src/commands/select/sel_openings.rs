//! `SelOpenings`: adds every opening to the selection. In Curva an opening is a door or a window
//! that stands in a wall's hole, the only openings there are yet; the ones that are not in a wall,
//! and hidden or locked objects, are left out. Not confirmed in VisualARQ, whose openings are
//! objects of their own: this takes doors and windows, the plainest meaning for an architect.

use crate::{Answer, Command, Message, Step};
use curva_architecture::doors::is_opening;
use curva_document::Document;
use std::collections::HashSet;

/// The running command.
#[derive(Default)]
pub struct SelOpenings;

impl Command for SelOpenings {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let open: HashSet<u64> = doc.selectable().into_iter().collect();
        let found: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|id| open.contains(id))
            .filter(|&id| {
                doc.opo_object(id)
                    .is_some_and(|opo| is_opening(&opo.opo_type) && opo.host.is_some())
            })
            .collect();
        let mut selection = doc.selection();
        let added: Vec<u64> = found
            .into_iter()
            .filter(|id| !selection.contains(id))
            .collect();
        let count = added.len();
        selection.extend(added);
        doc.select(&selection);
        Step::Done(Some(Message::with("done.select", vec![count.to_string()])))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_document::Document;

    #[test]
    fn select_openings_adds_the_doors_in_walls_and_no_walls() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "6000,0", ""]);
        run(&mut doc, &["door", "1500,0"]);
        let door = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == DOOR_TYPE))
            .expect("a door");
        doc.select(&[]);
        run(&mut doc, &["SelOpenings"]);
        assert_eq!(
            doc.selection(),
            vec![door],
            "the door is selected, the wall is not"
        );
    }
}
