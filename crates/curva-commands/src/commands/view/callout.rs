//! `Callout`: a detail of the view it is drawn on. Two corners give a box in the viewport's plane; a new saved view
//! is cropped to it, and the box is drawn on the view as a dashed rounded rectangle with the detail's number, all one
//! group named for the detail (`docs/drafts/detail-callout.md`). Without a viewport, the plan's X and Y are used.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step, ViewRequest};
use curva_document::Document;
use curva_document::callout::{PLAN_FRAME, next_detail_number, to_plane};
use curva_kernel::Point;

/// The box between two picked points, across and up, as its low and high corners.
#[must_use]
pub fn box_between(a: [f64; 2], b: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    (
        [a[0].min(b[0]), a[1].min(b[1])],
        [a[0].max(b[0]), a[1].max(b[1])],
    )
}

/// The number of the detail a view named `Detail N` is, if it is one.
fn detail_number(name: &str) -> Option<u64> {
    name.strip_prefix("Detail ")?.trim().parse().ok()
}

/// The running command: the first corner, then the second.
#[derive(Default)]
pub struct Callout {
    first: Option<Point>,
}

impl Command for Callout {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.first, answer) {
            (None, None) => Step::Ask(Request::new("prompt.callout.first", Kind::Point)),
            (None, Some(Answer::Point(first))) => {
                self.first = Some(first);
                Step::Ask(Request {
                    from: Some(first),
                    ..Request::new("prompt.callout.second", Kind::Point)
                })
            }
            (Some(first), Some(Answer::Point(second))) => {
                let frame = doc.view_frame().unwrap_or(PLAN_FRAME);
                let (right, up) = (frame[0], frame[1]);
                let (low, high) =
                    box_between(to_plane(first, right, up), to_plane(second, right, up));
                let used: Vec<u64> = doc
                    .views()
                    .iter()
                    .filter_map(|v| detail_number(&v.name))
                    .collect();
                let number = next_detail_number(&used);
                curva_document::callout::draw_mark(doc, frame, low, high, number);
                Step::View(ViewRequest::SaveCropped(
                    format!("Detail {number}"),
                    low,
                    high,
                ))
            }
            _ => unexpected(),
        }
    }
}
