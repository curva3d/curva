//! The lines a finished command adds: what the lock left alone, and what a transform left where
//! it was. Split out of `processor.rs` to keep that file under the size limit.

use super::*;

impl Processor {
    /// Says how many hidden and locked objects the command left alone, once.
    pub(super) fn say_left_out(&mut self, doc: &mut Document) {
        let left = doc.take_left_out();
        if left > 0 {
            self.say(&Message::with("done.left_out", vec![left.to_string()]));
        }
    }

    /// Says how many doors and windows the last transform left where they were, once, so that
    /// it does not look like a bug.
    pub(super) fn say_openings_stayed(&mut self, doc: &mut Document) {
        let stayed = doc.take_openings_stayed();
        if stayed > 0 {
            self.say(&Message::with(
                "note.openings_stayed",
                vec![stayed.to_string()],
            ));
        }
    }
}
