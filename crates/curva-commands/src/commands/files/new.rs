//! `New`: starts a model, empty or from a file template, asking to save first if changes would be
//! lost. The window shows the file templates to choose from; scripts start empty.

use super::save_first::{Gate, SaveFirst};
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Panel, Request, Step};
use curva_document::{Document, file_templates};

/// The running command.
#[derive(Default)]
pub struct New {
    save_first: SaveFirst,
    /// Whether the file template has been asked for.
    asked: bool,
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

/// A model from the file template called `name`, in the template's own unit; "Empty" starts over.
fn start_from(doc: &mut Document, name: &str) -> Step {
    match file_templates::start(name, file_templates::folder().as_deref()) {
        Ok(None) => start_over(doc),
        Ok(Some(model)) => {
            doc.replace_with(model);
            Step::Done(Some(Message::with(
                "done.new_from",
                vec![name.trim().to_owned()],
            )))
        }
        Err(error) => Step::Failed(Message::with(
            "error.file_template",
            vec![name.trim().to_owned(), error.0],
        )),
    }
}

impl Command for New {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match self.save_first.gate(doc, answer, "note.new_kept") {
            Gate::Go(_) if !self.asked => {
                self.asked = true;
                Step::Ask(Request {
                    kind: Kind::Path,
                    ..Request::panel_step("prompt.file_template", Panel::FileTemplates)
                })
            }
            Gate::Go(Some(Answer::Empty)) => start_over(doc),
            Gate::Go(Some(Answer::Path(name))) => start_from(doc, &name),
            Gate::Go(_) => unexpected(),
            Gate::Wait(step) => *step,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use crate::{Panel, Processor};
    use curva_document::{Document, file_templates};

    /// Where the window can show the list, `New` asks for a file template, and its answer starts
    /// the model; one that cannot be read keeps the model there is.
    #[test]
    fn the_window_chooses_a_file_template() {
        let folder = std::env::temp_dir().join(format!("curva-new-from-{}", std::process::id()));
        let own = folder.join("office.curva");
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0", "1,0"]);
        file_templates::save_template(&doc, &own, true).unwrap();
        let mut app = Processor::default();
        app.use_file_dialogs(true);
        let mut started = |doc: &mut Document, name: &str| {
            app.submit(doc, "New");
            let asks = app.current_request().and_then(|r| r.panel);
            assert_eq!(asks, Some(Panel::FileTemplates));
            app.submit(doc, name);
            assert!(!app.is_running());
        };
        doc = Document::default();
        started(&mut doc, own.to_str().unwrap());
        assert_eq!(doc.state().objects.len(), 1);
        assert!(doc.path().is_none() && !doc.unsaved_changes());
        started(&mut doc, folder.join("gone.curva").to_str().unwrap());
        assert_eq!(doc.state().objects.len(), 1, "the model is kept");
        started(&mut doc, file_templates::ARCHITECTURE_METRES);
        assert_eq!(doc.state().unit, curva_document::Unit::Metres);
        assert!(doc.state().objects.is_empty() && !doc.layouts().is_empty());
        started(&mut doc, file_templates::EMPTY);
        assert!(doc.layouts().is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }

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
