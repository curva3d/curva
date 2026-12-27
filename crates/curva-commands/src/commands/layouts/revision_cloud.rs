//! `RevisionCloud`: draws a revision cloud on the open sheet, for the latest revision in the
//! document's list. Two corners draw a cloud round the box they make; three or more points, in
//! order, draw one round them. Enter ends the points.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command: the corners picked so far.
#[derive(Default)]
pub struct RevisionCloud {
    points: Vec<[f64; 2]>,
}

impl RevisionCloud {
    fn ask(&self) -> Request {
        if self.points.is_empty() {
            Request::new("prompt.revisioncloud.first", Kind::Point)
        } else {
            Request {
                allow_empty: true,
                ..Request::new("prompt.revisioncloud.next", Kind::Point)
            }
        }
    }
}

impl Command for RevisionCloud {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(layout) = doc.space() else {
            return Step::Failed(Message::new("error.sheet_only"));
        };
        let Some(number) = doc.document_revisions().last().map(|r| r.number.clone()) else {
            return Step::Failed(Message::new("error.revisioncloud_none"));
        };
        match answer {
            None => Step::Ask(self.ask()),
            Some(Answer::Point(at)) => {
                self.points.push([at[0], at[1]]);
                Step::Ask(self.ask())
            }
            Some(Answer::Empty) => {
                if self.points.len() < 2 {
                    return Step::Failed(Message::new("error.revisioncloud_few"));
                }
                if doc.revision_is_issued(&number) {
                    return Step::Failed(Message::with(
                        "error.revisioncloud_issued",
                        vec![number],
                    ));
                }
                let result = if self.points.len() == 2 {
                    let (a, b) = (self.points[0], self.points[1]);
                    let low = [a[0].min(b[0]), a[1].min(b[1])];
                    let high = [a[0].max(b[0]), a[1].max(b[1])];
                    doc.add_revision_cloud(layout, low, high, &number)
                } else {
                    doc.add_revision_cloud_round(layout, &self.points, &number)
                };
                match result {
                    Ok(_) => Step::Done(Some(Message::with(
                        "done.revisioncloud",
                        vec![number],
                    ))),
                    Err(_) => Step::Failed(Message::new("error.revisioncloud_shape")),
                }
            }
            Some(_) => unexpected(),
        }
    }
}
