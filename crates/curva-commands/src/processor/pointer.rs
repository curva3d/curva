//! Answers the pointer gives in a viewport: a click at a model position, or a box dragged where a
//! step takes one.

use super::{Answer, Document, Kind, Lock, Point, Processor};

impl Processor {
    /// Handles a click at a model position. Ignored when the current step takes no position.
    pub fn click(&mut self, doc: &mut Document, at: Point) {
        self.paused = false;
        self.click_once(doc, at);
        self.drain(doc);
    }

    fn click_once(&mut self, doc: &mut Document, at: Point) {
        if self.working.is_some() {
            return;
        }
        let pointer = self.constrained(doc, at);
        if let Some(active) = self.active.as_mut() {
            active.command.note_cursor(Some(pointer));
        }
        let Some(request) = self.request().cloned() else {
            return;
        };
        // A number being typed for a size is what a click gives, not where the pointer is (#510).
        if matches!(request.kind, Kind::Number | Kind::PointOrNumber)
            && let Some(number) = self.pending_number.take()
        {
            self.typed_used = true;
            self.advance(doc, Some(Answer::Number(number)));
            return;
        }
        if request.kind == Kind::Number
            && let Some(value) = request.along_value(at)
        {
            self.advance(doc, Some(Answer::Number(value)));
            return;
        }
        match (request.kind, request.from) {
            (Kind::Point, _) => {
                let at = self.constrained(doc, at);
                if self.pending.is_set() {
                    self.pending = Lock::default();
                    self.typed_used = true;
                }
                self.advance(doc, Some(Answer::Point(at)));
            }
            (Kind::PointOrNumber | Kind::PickPart, _) => {
                self.advance(doc, Some(Answer::Point(at)));
            }
            (Kind::Number, Some(from)) => {
                let distance = (0..3)
                    .map(|axis| (at[axis] - from[axis]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                self.advance(doc, Some(Answer::Number(distance)));
            }
            _ => {}
        }
    }

    /// Answers a step that a box dragged in a viewport answers ([`crate::Request::in_box`]) with
    /// the objects the box took. Ignored by any other step.
    pub fn select_in_box(&mut self, doc: &mut Document, taken: Vec<u64>) {
        if self.working.is_some() {
            return;
        }
        if self
            .request()
            .is_some_and(|request| request.in_box.is_some())
        {
            self.advance(doc, Some(Answer::Objects(taken)));
        }
    }
}
