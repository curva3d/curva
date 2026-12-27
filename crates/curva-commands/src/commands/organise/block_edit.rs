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
            if doc.block_editing().is_some() {
                return Step::Done(Some(Message::new("error.blockedit.refused")));
            }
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
            Ok(editing) => {
                doc.select(&editing);
                Step::Done(Some(Message::new("done.blockedit_started")))
            }
            Err(key) => Step::Failed(Message::new(key)),
        }
    }
}
