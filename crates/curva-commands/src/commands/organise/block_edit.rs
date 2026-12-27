//! The `BlockEdit` command.

use super::support::*;
use crate::commands::ask_objects;
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// `BlockEdit`: edits a block definition in place through one of its instances; run again to
/// save it, every instance following.
#[derive(Default)]
pub struct BlockEdit;

impl Command for BlockEdit {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if doc.block_editing().is_some() {
            // Saving a block that now holds itself would draw it inside itself: the edit stays
            // open, so the instance can be taken out.
            if doc.block_edit_would_contain_itself() {
                return Step::Failed(Message::new("error.block_contains_itself"));
            }
            doc.finish_block_edit();
            return Step::Done(Some(Message::new("done.blockedit_saved")));
        }
        let chosen = crate::commands::support::chosen(doc, &answer);
        let Some(&instance) = instances_among(doc, &chosen).first() else {
            if chosen.is_empty() {
                return ask_objects("prompt.blockedit.instance");
            }
            return Step::Failed(Message::new("error.not_instance"));
        };
        match doc.start_block_edit(instance) {
            Some(editing) => {
                doc.select(&editing);
                Step::Done(Some(Message::new("done.blockedit_started")))
            }
            None => Step::Failed(Message::new("error.not_instance")),
        }
    }
}

/// `CancelBlockEdit`: cancels a block edit in place: the model goes back to how it was before
/// the edit began, and nothing of the edit is left in the undo history.
#[derive(Default)]
pub struct CancelBlockEdit;

impl Command for CancelBlockEdit {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        if doc.cancel_block_edit() {
            Step::Done(Some(Message::new("done.blockedit_cancelled")))
        } else {
            Step::Failed(Message::new("error.no_block_edit"))
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_kernel::{Body, Curve};

    fn chair() -> Document {
        let mut doc = Document::default();
        let ids = vec![
            doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 0.2]).unwrap()),
            doc.add(Curve::line([0.0; 3], [0.0, 0.0, -1.0]).unwrap()),
        ];
        doc.select(&ids);
        run(&mut doc, &["block", "0,0,0", "Chair"]);
        run(&mut doc, &["insert", "Chair", "5,0,0", "", ""]);
        doc
    }

    fn instance_of_chair(doc: &Document) -> u64 {
        doc.state()
            .objects
            .iter()
            .find(|o| matches!(o.shape, Shape::Instance(_)))
            .unwrap()
            .id
    }

    #[test]
    fn saving_an_edit_is_one_undo_step() {
        let mut doc = chair();
        let before_edit = doc.state().clone();
        let undo_before = doc.undo_mark();
        doc.select(&[instance_of_chair(&doc)]);
        run(&mut doc, &["blockedit"]);
        // A change during the edit is an undo step of its own, as usual.
        let mid = doc.state().clone();
        let leg = doc.selection()[0];
        doc.remove(&[leg]);
        doc.record_change(mid);
        run(&mut doc, &["blockedit"]);
        assert!(doc.block_editing().is_none());
        assert_eq!(
            doc.undo_mark(),
            undo_before + 1,
            "the whole edit is one step"
        );
        assert!(doc.undo());
        assert_eq!(
            doc.state(),
            &before_edit,
            "one undo takes back the whole edit"
        );
    }

    #[test]
    fn undo_during_an_edit_stops_at_its_start() {
        let mut doc = chair();
        doc.select(&[instance_of_chair(&doc)]);
        run(&mut doc, &["blockedit"]);
        assert!(!doc.undo(), "the start of the edit cannot be undone");
        assert!(doc.block_editing().is_some(), "the edit stays open");
    }

    #[test]
    fn cancelling_an_edit_restores_the_model_and_the_undo_list() {
        let mut doc = chair();
        let before_edit = doc.state().clone();
        let undo_before = doc.undo_mark();
        doc.select(&[instance_of_chair(&doc)]);
        run(&mut doc, &["blockedit"]);
        run(&mut doc, &["cancelblockedit"]);
        assert!(doc.block_editing().is_none());
        assert_eq!(doc.state(), &before_edit);
        assert_eq!(doc.undo_mark(), undo_before);
    }
}
