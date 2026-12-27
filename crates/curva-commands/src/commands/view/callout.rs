//! `Callout`: a detail of the view it is drawn on. Two corners give a box in the viewport's plane; a new saved view
//! is cropped to it, and the box is drawn on the view as a dashed rounded rectangle with the detail's number, all one
//! group named for the detail (`docs/drafts/detail-callout.md`). Without a viewport, the plan's X and Y are used.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step, ViewRequest};
use curva_document::Document;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::callout::{
    dashes, from_plane, next_detail_number, rounded_rectangle, to_plane,
};
use curva_kernel::{Curve, Point};

/// The dash and the gap of the mark, in model millimetres.
const DASH: f64 = 200.0;
const GAP: f64 = 100.0;
/// The number's height, in model millimetres.
const NUMBER_HEIGHT: f64 = 150.0;
/// The plan's own frame, used without a viewport.
const PLAN: [Point; 2] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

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
                let frame = doc.view_frame().unwrap_or(PLAN);
                let (right, up) = (frame[0], frame[1]);
                let (low, high) =
                    box_between(to_plane(first, right, up), to_plane(second, right, up));
                let used: Vec<u64> = doc
                    .views()
                    .iter()
                    .filter_map(|v| detail_number(&v.name))
                    .collect();
                let number = next_detail_number(&used);
                draw_mark(doc, frame, low, high, number);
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

/// Draws the mark on the view: its box as dashes along a rounded rectangle, and the number beside its top left,
/// all in one group named for the detail.
fn draw_mark(doc: &mut Document, frame: [Point; 2], low: [f64; 2], high: [f64; 2], number: u64) {
    let (right, up) = (frame[0], frame[1]);
    let side = (high[0] - low[0]).min(high[1] - low[1]).max(0.0);
    let outline = rounded_rectangle(low, high, side * 0.05, 4);
    let mut ids = Vec::new();
    for [start, end] in dashes(&outline, DASH, GAP) {
        if let Ok(line) = Curve::line(from_plane(start, right, up), from_plane(end, right, up)) {
            ids.push(doc.add(line));
        }
    }
    let style = doc.current_annotation_style();
    ids.push(doc.add_annotation(Annotation::Text(Text {
        content: number.to_string(),
        origin: from_plane([low[0], high[1] + NUMBER_HEIGHT * 0.5], right, up),
        x: right,
        y: up,
        height: NUMBER_HEIGHT,
        font: None,
        align: TextAlign::Left,
        style,
    })));
    let group = doc.group(&ids);
    doc.name_group(group, &format!("Detail {number}"));
}
