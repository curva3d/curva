//! `NewElevation`: makes an elevation view from one of the four flat directions (`Front`, `Right`,
//! `Back`, `Left`), in the Elevation folder, named after the direction. One undo step.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

const DIRECTIONS: [&str; 4] = ["Front", "Right", "Back", "Left"];

/// The running command.
#[derive(Default)]
pub struct NewElevation;

impl Command for NewElevation {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request {
                options: DIRECTIONS.to_vec(),
                ..Request::new("prompt.newelevation.direction", Kind::Choice)
            }),
            Some(Answer::Option(direction)) => match doc.add_elevation_view(direction) {
                Some(id) => {
                    let name = doc.view_by_id(id).map(|view| view.name.clone());
                    Step::Done(Some(Message::with(
                        "done.newelevation",
                        vec![name.unwrap_or_else(|| direction.to_owned())],
                    )))
                }
                None => unexpected(),
            },
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NewElevation;
    use crate::{Answer, Command};
    use curva_document::Document;

    #[test]
    fn an_elevation_is_made_in_the_elevation_folder_and_undo_removes_it() {
        let mut doc = Document::default();
        let mut command = NewElevation;
        command.step(&mut doc, None);
        command.step(&mut doc, Some(Answer::Option("Left")));
        let view = doc.saved_view("Left").expect("the elevation");
        assert_eq!(view.kind, "Left");
        assert_eq!(view.folder.as_deref(), Some("Elevation"));
        assert!(view.parallel);
        assert!(doc.undo(), "the view is one undo step");
        assert!(doc.saved_view("Left").is_none());
    }
}
