//! `ViewMoveToFolder`: moves a saved view into a folder of the Views panel. The view is named
//! first, then the folder. A locked view is refused (ToggleViewLock unlocks it), and so is a folder
//! the panel does not list. One undo step, which puts the view back in its folder.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct ViewMoveToFolder {
    /// The view to move, once it is named.
    view: Option<String>,
}

impl Command for ViewMoveToFolder {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.view.take(), answer) {
            (None, None) => Step::Ask(Request::new("prompt.viewmovetofolder.view", Kind::Path)),
            (None, Some(Answer::Path(name))) => {
                let name = name.trim().to_owned();
                if doc.saved_view(&name).is_none() {
                    return Step::Failed(Message::with("error.no_view", vec![name]));
                }
                if doc.view_locked(&name) {
                    return Step::Failed(Message::new("error.view_locked"));
                }
                self.view = Some(name);
                Step::Ask(Request::new("prompt.viewmovetofolder.folder", Kind::Path))
            }
            (Some(view), Some(Answer::Path(folder))) => {
                let folder = folder.trim().to_owned();
                let listed = doc
                    .view_folders()
                    .iter()
                    .any(|f| f.eq_ignore_ascii_case(&folder));
                if !listed {
                    return Step::Failed(Message::with("error.no_viewfolder", vec![folder]));
                }
                if doc.move_view_to_folder(&view, &folder) {
                    Step::Done(Some(Message::with(
                        "done.viewmovetofolder",
                        vec![view, folder],
                    )))
                } else {
                    Step::Failed(Message::new("error.view_locked"))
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

    fn view(name: &str, kind: &str) -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: name.to_owned(),
            kind: kind.to_owned(),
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
    fn a_view_moves_into_a_folder_and_one_undo_puts_it_back() {
        let mut doc = Document::default();
        doc.save_view(view("Plan A", "Top"));
        doc.add_view_folder("Client");
        let processor = run(&mut doc, &["ViewMoveToFolder", "Plan A", "Client"]);
        assert!(processor.log().last().unwrap().contains("Client"));
        assert_eq!(doc.views_in_folder("Client").len(), 1);
        assert!(doc.views_in_folder("Plan").is_empty());
        assert!(doc.undo());
        assert_eq!(doc.views_in_folder("Plan").len(), 1);
        assert!(doc.views_in_folder("Client").is_empty());
    }

    #[test]
    fn a_locked_view_is_refused_and_stays_in_its_folder() {
        let mut doc = Document::default();
        doc.save_view(view("Plan A", "Top"));
        doc.add_view_folder("Client");
        assert!(doc.set_view_locked("Plan A", true));
        let processor = run(&mut doc, &["ViewMoveToFolder", "Plan A", "Client"]);
        assert!(processor.log().last().unwrap().contains("locked"));
        assert_eq!(doc.views_in_folder("Plan").len(), 1);
        assert!(doc.views_in_folder("Client").is_empty());
    }

    #[test]
    fn a_missing_view_or_folder_is_refused() {
        let mut doc = Document::default();
        doc.save_view(view("Plan A", "Top"));
        let processor = run(&mut doc, &["ViewMoveToFolder", "Missing", "Plan"]);
        assert!(processor.log().last().unwrap().contains("Missing"));
        let processor = run(&mut doc, &["ViewMoveToFolder", "Plan A", "Nowhere"]);
        assert!(processor.log().last().unwrap().contains("Nowhere"));
        assert_eq!(doc.views_in_folder("Plan").len(), 1);
    }
}
