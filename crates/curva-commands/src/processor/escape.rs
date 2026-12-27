//! Escape: a command at a pick for one of its options goes back to them, or else is cancelled.
//! Split out of `processor.rs` to keep that file under the size limit.

use super::*;

impl Processor {
    /// Escape: a command at a pick for one of its options goes back to them (see
    /// [`Command::escape_back`]); otherwise the command is cancelled.
    pub fn escape(&mut self, doc: &mut Document) {
        let back = if self.working.is_none() {
            self.active
                .as_mut()
                .and_then(|active| active.command.escape_back(doc))
        } else {
            None
        };
        match back {
            Some(step) => self.take_step(doc, step),
            None => self.cancel(doc),
        }
    }
}
