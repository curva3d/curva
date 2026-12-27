//! `RevisionCloud`: draws a revision cloud round a box on the open sheet, for the latest revision in
//! the document's list (check/revisions step 2). The box is picked by two opposite corners.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_kernel::Point;

/// The running command: the first corner, once it is picked.
#[derive(Default)]
pub struct RevisionCloud {
    first: Option<Point>,
}

impl Command for RevisionCloud {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if doc.space().is_none() {
            return Step::Failed(Message::new("error.sheet_only"));
        }
        let Some(number) = doc.document_revisions().last().map(|r| r.number.clone()) else {
            return Step::Failed(Message::new("error.revisioncloud_none"));
        };
        match answer {
            None => Step::Ask(Request::new(self.prompt(), Kind::Point)),
            Some(Answer::Point(at)) => {
                let Some(first) = self.first else {
                    self.first = Some(at);
                    return Step::Ask(Request::new("prompt.revisioncloud.second", Kind::Point));
                };
                if doc.revision_is_issued(&number) {
                    return Step::Failed(Message::with(
                        "error.revisioncloud_issued",
                        vec![number],
                    ));
                }
                let low = [first[0].min(at[0]), first[1].min(at[1])];
                let high = [first[0].max(at[0]), first[1].max(at[1])];
                if high[0] - low[0] <= 0.0 || high[1] - low[1] <= 0.0 {
                    return Step::Failed(Message::new("error.revisioncloud_empty"));
                }
                match doc.space() {
                    Some(layout) => match doc.add_revision_cloud(layout, low, high, &number) {
                        Ok(_) => Step::Done(Some(Message::with(
                            "done.revisioncloud",
                            vec![number],
                        ))),
                        Err(_) => Step::Failed(Message::with(
                            "error.revisioncloud_issued",
                            vec![number],
                        )),
                    },
                    None => Step::Failed(Message::new("error.sheet_only")),
                }
            }
            Some(_) => unexpected(),
        }
    }
}

impl RevisionCloud {
    fn prompt(&self) -> &'static str {
        if self.first.is_some() {
            "prompt.revisioncloud.second"
        } else {
            "prompt.revisioncloud.first"
        }
    }
}
