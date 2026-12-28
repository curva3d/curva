//! `NewView`: saves the active viewport's view as a new saved view, under the name typed or the
//! default one its kind gives (`Top`, then `Top 2`). One undo step, as a view's save is.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step, ViewRequest};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct NewView;

impl Command for NewView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request {
                allow_empty: true,
                ..Request::new("prompt.newview.name", Kind::Path)
            }),
            // Enter with no name asks the interface for the default name of the view's kind.
            Some(Answer::Empty) => Step::View(ViewRequest::SaveView(String::new())),
            Some(Answer::Path(name)) => {
                let name = name.trim().to_owned();
                // A new view keeps its own name: a name in use is refused, not replaced.
                if doc.saved_view(&name).is_some() {
                    return Step::Failed(Message::with("error.view_name_taken", vec![name]));
                }
                // The interface saves the camera it shows, under this name or the default.
                Step::View(ViewRequest::SaveView(name))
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
    fn a_new_view_takes_the_name_typed_from_the_current_camera() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["NewView", "Entrance"]);
        assert_eq!(
            processor.take_view_request(),
            Some(crate::ViewRequest::SaveView("Entrance".to_owned()))
        );
    }

    #[test]
    fn an_empty_name_asks_the_interface_for_the_default_name() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["NewView", ""]);
        assert_eq!(
            processor.take_view_request(),
            Some(crate::ViewRequest::SaveView(String::new()))
        );
    }

    #[test]
    fn a_name_in_use_is_refused_and_no_view_is_asked_for() {
        let mut doc = Document::default();
        doc.save_view(view("Entrance"));
        let mut processor = run(&mut doc, &["NewView", "entrance"]);
        assert_eq!(processor.take_view_request(), None);
        assert!(processor.log().last().unwrap().contains("entrance"));
    }
}
