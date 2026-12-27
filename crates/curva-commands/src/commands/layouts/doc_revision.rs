//! `DocumentRevision`: adds a revision to the document's revision list (check/revisions step 1), by
//! its number or letter and what changed. The date is today's. An issued revision is locked
//! (`doc_revisions.rs`).

use super::super::organise::set_document_user_text::typed_text;
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::fields::{FieldContext, resolve};

/// The running command: the number, then what changed.
#[derive(Default)]
pub struct DocumentRevision {
    number: Option<String>,
}

impl Command for DocumentRevision {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.number.clone(), answer) {
            (None, None) => Step::Ask(Request::new("prompt.docrevision.number", Kind::Path)),
            (None, Some(answer @ Answer::Path(_))) => {
                let number = typed_text(Some(answer)).trim().to_owned();
                if number.is_empty() {
                    return Step::Failed(Message::new("error.docrevision_number"));
                }
                if doc.document_revisions().iter().any(|r| r.number == number) {
                    return Step::Failed(Message::with(
                        "error.docrevision_used",
                        vec![number],
                    ));
                }
                self.number = Some(number);
                Step::Ask(Request {
                    allow_empty: true,
                    ..Request::new("prompt.docrevision.description", Kind::Path)
                })
            }
            (Some(number), Some(answer @ (Answer::Path(_) | Answer::Empty))) => {
                let description = typed_text(Some(answer));
                let date = resolve(
                    "%<Date(\"yyyy-MM-dd\")>%",
                    doc.state(),
                    None,
                    &FieldContext::now(None),
                );
                match doc.add_document_revision(&number, &date, description.trim()) {
                    Ok(()) => Step::Done(Some(Message::with(
                        "done.docrevision",
                        vec![number],
                    ))),
                    Err(_) => Step::Failed(Message::with(
                        "error.docrevision_used",
                        vec![number],
                    )),
                }
            }
            _ => unexpected(),
        }
    }
}
