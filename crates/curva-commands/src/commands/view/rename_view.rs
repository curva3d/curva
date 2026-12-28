//! `RenameView`: gives a saved view another name. One undo step, which brings the old name back.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct RenameView {
    /// The view being renamed, once it is named.
    view: Option<String>,
}

impl Command for RenameView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.view.take(), answer) {
            (None, None) => Step::Ask(Request::new("prompt.renameview.view", Kind::Path)),
            (None, Some(Answer::Path(name))) => match doc.saved_view(name.trim()) {
                Some(_) if doc.view_locked(name.trim()) => {
                    Step::Failed(Message::new("error.view_locked"))
                }
                Some(view) => {
                    self.view = Some(view.name.clone());
                    Step::Ask(Request::new("prompt.renameview.name", Kind::Path))
                }
                None => Step::Failed(Message::with("error.no_view", vec![name.trim().to_owned()])),
            },
            (Some(old), Some(Answer::Path(new))) => {
                let new = new.trim().to_owned();
                if new.is_empty() {
                    return Step::Failed(Message::new("error.no_view_name"));
                }
                if doc.rename_view(&old, &new) {
                    Step::Done(Some(Message::with("done.renameview", vec![old, new])))
                } else {
                    Step::Failed(Message::with("error.view_name_taken", vec![new]))
                }
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, SavedView};

    fn view(name: &str) -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
            depends_on: None,
        }
    }

    #[test]
    fn a_view_is_renamed_and_one_undo_brings_the_old_name_back() {
        let mut doc = Document::default();
        doc.save_view(view("Kitchen"));
        run(&mut doc, &["RenameView", "Kitchen", "Hall"]);
        assert_eq!(doc.views()[0].name, "Hall");
        assert!(doc.undo());
        assert_eq!(doc.views()[0].name, "Kitchen");
    }

    #[test]
    fn a_name_in_use_or_an_unknown_view_changes_nothing() {
        let mut doc = Document::default();
        doc.save_view(view("Kitchen"));
        doc.save_view(view("Hall"));
        let processor = run(&mut doc, &["RenameView", "Kitchen", "hall"]);
        assert!(processor.log().last().unwrap().contains("hall"));
        assert_eq!(doc.views()[0].name, "Kitchen");
        // The view is not found, so the typed "Yard" is not a name: the log says which view is missing.
        let processor = run(&mut doc, &["RenameView", "Garden", "Yard"]);
        assert!(processor.log().iter().any(|line| line.contains("Garden")));
        assert_eq!(doc.views().len(), 2);
    }

    #[test]
    fn a_locked_view_is_not_renamed_and_unlocking_lets_the_rename_through() {
        let mut doc = Document::default();
        doc.save_view(view("Kitchen"));
        assert!(doc.set_view_locked("Kitchen", true));
        let processor = run(&mut doc, &["RenameView", "Kitchen", "Hall"]);
        assert!(processor.log().last().unwrap().contains("locked"));
        assert_eq!(doc.views()[0].name, "Kitchen");
        assert!(doc.set_view_locked("Kitchen", false));
        run(&mut doc, &["RenameView", "Kitchen", "Hall"]);
        assert_eq!(doc.views()[0].name, "Hall");
    }
}
