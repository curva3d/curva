//! `Views`: opens the Views panel (spec `layouts-and-views-panels.md` §2.2).

use crate::{Answer, Command, Step, ViewRequest};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct Views;

impl Command for Views {
    fn step(&mut self, _doc: &mut Document, _answer: Option<Answer>) -> Step {
        Step::View(ViewRequest::ShowViews)
    }
}
