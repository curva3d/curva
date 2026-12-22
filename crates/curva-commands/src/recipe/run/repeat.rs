//! A recipe that repeats (`Recipe::REPEATS`): once it has made something it starts again, with its
//! answers cleared and its options kept. Each round is its own undo step, which the processor
//! closes when the command reports the end of one (`Command::ends_undo_step`).

#[allow(clippy::wildcard_imports)]
use super::*;

impl<R: Recipe> RecipeCommand<R> {
    /// Starts the next round: the answers are cleared, and the options and the last points stay.
    pub(super) fn repeat(&mut self, doc: &mut Document) -> Step {
        self.values.clear();
        self.chose = false;
        self.shown.replace(None);
        self.ask(doc)
    }
}
