//! `DuplicateView`: copies a saved view under a new name, with the same camera, cut, scale, style
//! and folder, as a view of its own from then on. One undo step.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct DuplicateView {
    /// The view being copied, once it is named.
    view: Option<String>,
}

impl Command for DuplicateView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        // Enter on the name step takes the default name, as a typed empty name does.
        let answer = match answer {
            Some(Answer::Empty) => Some(Answer::Path(String::new())),
            other => other,
        };
        match (self.view.take(), answer) {
            (None, None) => Step::Ask(Request::new("prompt.duplicateview.view", Kind::Path)),
            (None, Some(Answer::Path(name))) => match doc.saved_view(name.trim()) {
                Some(view) => {
                    self.view = Some(view.name.clone());
                    Step::Ask(Request {
                        allow_empty: true,
                        ..Request::new("prompt.duplicateview.name", Kind::Path)
                    })
                }
                None => Step::Failed(Message::with("error.no_view", vec![name.trim().to_owned()])),
            },
            (Some(old), Some(Answer::Path(new))) => {
                let Some(source) = doc.saved_view(&old).cloned() else {
                    return Step::Failed(Message::with("error.no_view", vec![old]));
                };
                // Enter takes the next free name after the original's, as `Top 2`.
                let new = match new.trim() {
                    "" => doc.unused_view_name(&old),
                    typed => typed.to_owned(),
                };
                if doc.saved_view(&new).is_some() {
                    return Step::Failed(Message::with("error.view_name_taken", vec![new]));
                }
                // An id of 0 gives the copy an id of its own; the rest is the original's.
                let mut copy = source;
                copy.id = 0;
                copy.name.clone_from(&new);
                doc.save_view(copy);
                Step::Done(Some(Message::with("done.duplicateview", vec![old, new])))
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
    fn a_copy_has_a_new_id_the_same_viewpoint_and_the_next_free_name() {
        let mut doc = Document::default();
        let mut source = view("Plan");
        source.target = [1.0, 2.0, 3.0];
        source.distance = 42.0;
        doc.save_view(source);
        let original = doc.saved_view("Plan").unwrap().id;
        run(&mut doc, &["DuplicateView", "Plan", ""]);
        assert_eq!(doc.views().len(), 2);
        let copy = doc.saved_view("Plan 2").unwrap();
        assert_ne!(copy.id, original);
        assert_eq!(copy.target, [1.0, 2.0, 3.0]);
        assert_eq!(copy.distance, 42.0);
        assert!(doc.undo());
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn a_typed_name_is_used_and_a_name_in_use_is_refused() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        doc.save_view(view("Section"));
        run(&mut doc, &["DuplicateView", "Plan", "Ground"]);
        assert!(doc.saved_view("Ground").is_some());
        let processor = run(&mut doc, &["DuplicateView", "Plan", "section"]);
        assert!(processor.log().last().unwrap().contains("section"));
        assert_eq!(doc.views().len(), 3);
    }

    #[test]
    fn a_locked_view_can_still_be_duplicated_and_the_original_is_unchanged() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        assert!(doc.set_view_locked("Plan", true));
        run(&mut doc, &["DuplicateView", "Plan", "Copy"]);
        assert!(doc.saved_view("Copy").is_some());
        assert!(doc.saved_view("Plan").unwrap().locked);
    }
}
