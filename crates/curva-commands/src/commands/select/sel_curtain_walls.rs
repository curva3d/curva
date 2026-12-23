//! `SelCurtainWalls`: adds every curtain wall to the selection, as `SelRailings` adds the railings.
//! A curtain wall is an OPO curtain wall object; hidden and locked objects are left out, through the
//! document's own selectable list.

use crate::{Answer, Command, Message, Step};
use curva_architecture::curtain_walls::CURTAIN_TYPE;
use curva_document::Document;
use std::collections::HashSet;

/// The running command.
#[derive(Default)]
pub struct SelCurtainWalls;

impl Command for SelCurtainWalls {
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
                    .is_some_and(|opo| opo.opo_type == CURTAIN_TYPE)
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
    use curva_architecture::curtain_walls::CURTAIN_TYPE;
    use curva_document::Document;

    #[test]
    fn sel_curtain_walls_adds_the_curtain_walls_and_no_walls() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "6000,0", ""]);
        run(&mut doc, &["curtainwall", "0,3000", "6000,3000", ""]);
        let curtain = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == CURTAIN_TYPE)
            })
            .expect("a curtain wall");
        doc.select(&[]);
        run(&mut doc, &["SelCurtainWalls"]);
        assert_eq!(
            doc.selection(),
            vec![curtain],
            "the curtain wall is selected, the wall is not"
        );
    }
}
