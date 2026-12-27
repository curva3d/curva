//! `SelRailings`: adds every railing to the selection, as `SelOpenings` adds the openings. A railing
//! is an OPO railing object; hidden and locked objects are left out, as the other selections leave
//! them out, through the document's own selectable list.

use crate::{Answer, Command, Message, Step};
use curva_architecture::railings::RAILING_TYPE;
use curva_document::Document;
use std::collections::HashSet;

/// The running command.
#[derive(Default)]
pub struct SelRailings;

impl Command for SelRailings {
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
                    .is_some_and(|opo| opo.opo_type == RAILING_TYPE)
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
    use curva_architecture::railings::RAILING_TYPE;
    use curva_document::Document;

    #[test]
    fn select_railings_adds_the_railings_and_no_walls() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "6000,0", ""]);
        run(&mut doc, &["railing", "0,1000", "3000,1000", ""]);
        let railing = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == RAILING_TYPE)
            })
            .expect("a railing");
        doc.select(&[]);
        run(&mut doc, &["SelRailings"]);
        assert_eq!(
            doc.selection(),
            vec![railing],
            "the railing is selected, the wall is not"
        );
    }
}
