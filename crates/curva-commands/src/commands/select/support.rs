//! Helpers several commands in this tab share.

use crate::Answer;
use crate::Command;
use crate::Message;
use crate::Step;
use crate::commands::support::*;
use crate::recipe::{Edit, Made};
use curva_document::Document;
use std::collections::HashSet;

/// The selection `selection` with `found` added, as Rhino's selection commands add to it rather
/// than replace it (measured in Rhino 8, 5 December 2026, #851), and how many were not in it
/// before.
pub(super) fn with_added(
    mut selection: Vec<u64>,
    found: impl IntoIterator<Item = u64>,
) -> (Vec<u64>, usize) {
    let before = selection.len();
    let mut seen: HashSet<u64> = selection.iter().copied().collect();
    selection.extend(found.into_iter().filter(|id| seen.insert(*id)));
    let added = selection.len() - before;
    (selection, added)
}

/// What a selection recipe makes: `found` added to the selection, saying how many were added.
pub(super) fn adding(doc: &Document, found: impl IntoIterator<Item = u64>) -> Made {
    adding_to(doc.selection(), found)
}

/// What a selection recipe makes from `selection`, such as one it set aside while it asked
/// ([`crate::recipe::Context::set_aside`]): `found` added to it, saying how many were added.
pub(super) fn adding_to(selection: Vec<u64>, found: impl IntoIterator<Item = u64>) -> Made {
    let (selection, added) = with_added(selection, found);
    Made {
        message: Some(Message::with("done.select", vec![added.to_string()])),
        edits: vec![Edit::Select(selection)],
        ..Made::default()
    }
}

/// Adds `found` to the selection, as Rhino does, and says how many were added.
pub(super) fn add_to_selection(doc: &mut Document, found: impl IntoIterator<Item = u64>) -> Step {
    let (selection, added) = with_added(doc.selection(), found);
    doc.select(&selection);
    Step::Done(Some(Message::with("done.select", vec![added.to_string()])))
}

/// The rectangles of the clipping planes: ordinary curves in Curva, but a kind of their own in
/// Rhino, so the curve selections leave them out and `SelClippingPlane` takes them.
pub(super) fn clipping_frames(doc: &Document) -> HashSet<u64> {
    doc.state()
        .clipping_planes
        .iter()
        .map(|c| c.frame)
        .collect()
}

/// The ids of the objects that can be selected and pass `takes`, in the model's order.
pub(super) fn selectable_where(
    doc: &Document,
    mut takes: impl FnMut(&curva_document::Object) -> bool,
) -> Vec<u64> {
    let open: HashSet<u64> = doc.selectable().into_iter().collect();
    doc.state()
        .objects
        .iter()
        .filter(|o| open.contains(&o.id) && takes(o))
        .map(|o| o.id)
        .collect()
}

/// Adds every selectable curve of one kind to the selection: `SelLine`, `SelPolyline`,
/// `SelCircle`, `SelArc`, `SelClosedCrv`, `SelOpenCrv`.
#[derive(Default)]
pub struct SelKind<const KIND: u8>;

impl<const KIND: u8> Command for SelKind<KIND> {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let kind = [
            CurveKind::Line,
            CurveKind::Polyline,
            CurveKind::Circle,
            CurveKind::Arc,
            CurveKind::Closed,
            CurveKind::Open,
        ][usize::from(KIND)];
        let frames = clipping_frames(doc);
        let found = selectable_where(doc, |o| {
            !frames.contains(&o.id) && o.curve().is_some_and(|c| kind.takes(c))
        });
        add_to_selection(doc, found)
    }
}
