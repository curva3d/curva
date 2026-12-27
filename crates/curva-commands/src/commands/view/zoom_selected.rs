//! `ZoomSelected`: fits the selection in every viewport.

use crate::{Answer, Command, Message, Step, ViewRequest};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct ZoomSelected;

impl Command for ZoomSelected {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        // With nothing selected there is nothing to fit: say so, rather than do nothing.
        if doc.selection().is_empty() {
            return Step::Done(Some(Message::new("note.nothing_selected")));
        }
        Step::View(ViewRequest::ZoomSelected)
    }
}

#[cfg(test)]
mod tests {
    use crate::ViewRequest;
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn with_nothing_selected_it_asks_for_no_view() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["zs"]);
        assert_eq!(processor.take_view_request(), None);
    }

    #[test]
    fn asks_for_the_view() {
        let mut doc = Document::default();
        let id = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let mut processor = run(&mut doc, &["zs"]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::ZoomSelected)
        );
    }
}
