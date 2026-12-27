//! `RevisionCloud`: draws a revision cloud for the latest revision in the document's list. In the
//! view the active viewport shows, the cloud belongs to that view; otherwise it goes on the open
//! sheet. Two corners draw a cloud round the box they make; three or more points, in order, draw
//! one round them. Enter ends the points.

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

/// The outline a command's points make: the box's four corners for two points, else the points.
fn outline(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if let [a, b] = points {
        let low = [a[0].min(b[0]), a[1].min(b[1])];
        let high = [a[0].max(b[0]), a[1].max(b[1])];
        vec![low, [high[0], low[1]], high, [low[0], high[1]]]
    } else {
        points.to_vec()
    }
}

impl Command for RevisionCloud {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let view = doc.active_view();
        let sheet = doc.space();
        if view.is_none() && sheet.is_none() {
            return Step::Failed(Message::new("error.sheet_only"));
        }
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
                    return Step::Failed(Message::with("error.revisioncloud_issued", vec![number]));
                }
                let points = outline(&self.points);
                let result = match (view, sheet) {
                    (Some(_), _) => doc.add_revision_cloud_in_active_view(&points, &number),
                    (None, Some(layout)) => doc.add_revision_cloud_round(layout, &points, &number),
                    (None, None) => Err("A revision cloud goes on a sheet.".to_owned()),
                };
                match result {
                    Ok(_) => Step::Done(Some(Message::with("done.revisioncloud", vec![number]))),
                    Err(_) => Step::Failed(Message::new("error.revisioncloud_shape")),
                }
            }
            Some(_) => unexpected(),
        }
    }
}
