//! The `Levels` command: opens the Levels panel (spec `docs/specs/levels.md`).

use crate::{Answer, Command, Step};
use curva_document::Document;

/// `Levels`: the building's floors, added and edited in their panel.
#[derive(Default)]
pub struct Levels;

impl Command for Levels {
    fn step(&mut self, _doc: &mut Document, _answer: Option<Answer>) -> Step {
        Step::View(crate::ViewRequest::ShowLevels)
    }
}

#[cfg(test)]
mod tests {
    use crate::ViewRequest;
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn levels_opens_the_panel() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["Levels"]);
        assert_eq!(processor.take_view_request(), Some(ViewRequest::ShowLevels));
        assert!(!processor.is_running());
    }
}
