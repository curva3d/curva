//! `New`: starts an empty model, asking to save first if changes would be lost.

use super::save_first::{Gate, SaveFirst};
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct New {
    save_first: SaveFirst,
}

/// An empty model in the same unit, shown the same way, as the one it replaces: the unit for a
/// new model is chosen by setting it on the empty one (spec `feedback-0.4.2.md` §3).
fn start_over(doc: &mut Document) -> Step {
    let (unit, display) = (doc.state().unit, doc.state().length_display);
    doc.replace_with(Document::default());
    doc.set_unit(unit, false);
    doc.set_length_display(display);
    Step::Done(Some(Message::new("done.new")))
}

impl Command for New {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match self.save_first.gate(doc, answer, "note.new_kept") {
            Gate::Go(_) => start_over(doc),
            Gate::Wait(step) => *step,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_new_model_starts_with_no_undo_or_redo() {
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0", "3,3"]);
        assert!(doc.undo_name().is_some(), "an undo step before New");
        run(&mut doc, &["new", "no"]);
        assert_eq!(doc.undo_name(), None);
        assert_eq!(doc.redo_name(), None);
    }

    #[test]
    fn empties_the_model() {
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0", "1,0", "new", "no"]);
        assert!(doc.state().objects.is_empty());
        assert!(doc.path().is_none());
    }

    #[test]
    fn asks_before_discarding_anything() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["line", "0,0", "1,0", "new"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(processor.is_running());
    }

    #[test]
    fn cancel_keeps_the_model() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["line", "0,0", "1,0", "new", "cancel"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(!processor.is_running());
    }

    #[test]
    fn another_answer_keeps_the_model_and_asks_again() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["line", "0,0", "1,0", "new", "maybe"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(processor.is_running());
    }

    #[test]
    fn an_empty_model_does_not_ask() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["new"]);
        assert!(!processor.is_running());
    }

    #[test]
    fn a_saved_model_does_not_ask() {
        let folder = std::env::temp_dir().join(format!("curva-new-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let typed = folder.join("model.curva").display().to_string();
        let mut doc = Document::default();
        let processor = run(&mut doc, &["line", "0,0", "1,0", "save", &typed, "new"]);
        assert!(!processor.is_running());
        assert!(doc.state().objects.is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn yes_saves_to_the_file_typed_then_starts_over() {
        let folder = std::env::temp_dir().join(format!("curva-new-yes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("model.curva");
        let typed = path.display().to_string();
        let mut doc = Document::default();
        let processor = run(&mut doc, &["line", "0,0", "1,0", "new", "yes", &typed]);
        assert!(!processor.is_running());
        assert!(doc.state().objects.is_empty());
        let saved = Document::open(&path).unwrap();
        assert_eq!(saved.state().objects.len(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
