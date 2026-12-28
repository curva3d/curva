//! `DuplicateViewWithAnnotation`: copies a saved view as `DuplicateView` does, and copies with it
//! the dimensions, texts and tags drawn in that view, so the copy's annotation belongs to the copy.
//! One undo step.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct DuplicateViewWithAnnotation {
    /// The view being copied, once it is named.
    view: Option<String>,
}

impl Command for DuplicateViewWithAnnotation {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        // Enter on the name step takes the default name, as a typed empty name does.
        let answer = match answer {
            Some(Answer::Empty) => Some(Answer::Path(String::new())),
            other => other,
        };
        match (self.view.take(), answer) {
            (None, None) => Step::Ask(Request::new(
                "prompt.duplicateviewwithannotation.view",
                Kind::Path,
            )),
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
                let Some(source) = doc.saved_view(&old) else {
                    return Step::Failed(Message::with("error.no_view", vec![old]));
                };
                let id = source.id;
                // Enter takes the next free name after the original's, as `Top 2`.
                let new = match new.trim() {
                    "" => doc.unused_view_name(&old),
                    typed => typed.to_owned(),
                };
                if doc.saved_view(&new).is_some() {
                    return Step::Failed(Message::with("error.view_name_taken", vec![new]));
                }
                match doc.duplicate_view_with_annotation(id, &new) {
                    Some(_) => Step::Done(Some(Message::with(
                        "done.duplicateviewwithannotation",
                        vec![old, new],
                    ))),
                    None => Step::Failed(Message::with("error.no_view", vec![old])),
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
    fn a_typed_name_makes_a_copy_of_the_view_and_one_undo_takes_it_away() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        run(&mut doc, &["DuplicateViewWithAnnotation", "Plan", "Copy"]);
        assert!(doc.saved_view("Copy").is_some());
        assert!(doc.undo());
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn a_name_in_use_is_refused_and_the_views_are_unchanged() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        doc.save_view(view("Section"));
        let processor = run(
            &mut doc,
            &["DuplicateViewWithAnnotation", "Plan", "section"],
        );
        assert!(processor.log().last().unwrap().contains("section"));
        assert_eq!(doc.views().len(), 2);
    }
}
