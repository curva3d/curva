//! `SelNaked`: selects the open objects, those with a naked edge (an edge only one face uses), such
//! as a polysurface with a face taken off, or an open surface.

use super::support::add_to_selection;
use crate::{Answer, Command, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct SelNaked;

impl Command for SelNaked {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let open = doc.selectable();
        let found: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .filter(|object| open.contains(&object.id))
            .filter(|object| {
                object
                    .shape
                    .body()
                    .is_some_and(|body| body.naked_edges().is_ok_and(|naked| !naked.is_empty()))
            })
            .map(|object| object.id)
            .collect();
        add_to_selection(doc, found)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Body;

    #[test]
    fn a_closed_solid_has_no_naked_edges_and_an_open_one_is_selected() {
        let mut doc = Document::default();
        let cube = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        run(&mut doc, &["selnaked"]);
        assert!(doc.selection().is_empty(), "a closed solid is not naked");
        doc.select_faces(&[(cube, 0)]);
        run(&mut doc, &["delete"]);
        run(&mut doc, &["selnaked"]);
        assert_eq!(doc.selection().len(), 1, "the open solid is selected");
    }
}
