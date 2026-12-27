//! `NamedCPlane`: saves the last-used viewport's construction plane under a name, puts a viewport
//! on one, or forgets it. Rhino files carry these too (spec `docs/specs/3dm-files.md` §2).

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step, ViewRequest};
use curva_document::Document;

const SAVE: &str = "Save";
const RESTORE: &str = "Restore";
const DELETE: &str = "Delete";
const LIST: &str = "List";
const RENAME: &str = "Rename";

/// The running command.
#[derive(Default)]
pub struct NamedCPlane {
    action: Option<&'static str>,
    /// For Rename: the plane being renamed, once named.
    renaming: Option<String>,
    /// For Save over a name already in use: the name, until Yes or No is answered.
    replacing: Option<String>,
}

impl Command for NamedCPlane {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(action) = self.action else {
            return match answer {
                None => {
                    let names: Vec<&str> = doc.cplanes().iter().map(|p| p.name.as_str()).collect();
                    let key = if names.is_empty() {
                        "prompt.namedcplane.action_none"
                    } else {
                        "prompt.namedcplane.action"
                    };
                    Step::Ask(Request {
                        prompt: Message::with(key, vec![names.join(", ")]),
                        options: vec![SAVE, RESTORE, DELETE, RENAME, LIST],
                        ..Request::new(key, Kind::Choice)
                    })
                }
                // The saved planes' names, as Rhino's List says them (#776).
                Some(Answer::Option(LIST)) => {
                    let names: Vec<&str> = doc.cplanes().iter().map(|p| p.name.as_str()).collect();
                    Step::Done(Some(Message::with(
                        "done.namedcplane.list",
                        vec![names.join(", ")],
                    )))
                }
                Some(Answer::Option(word)) => {
                    self.action = Some(word);
                    Step::Ask(Request::new("prompt.namedcplane.name", Kind::Path))
                }
                _ => unexpected(),
            };
        };
        // A plane already called that name is replaced only on Yes; Enter or No keeps it.
        if let Some(name) = self.replacing.take() {
            return match answer {
                Some(Answer::Option("Yes")) => Step::View(ViewRequest::SaveCPlane(name)),
                _ => Step::Done(Some(Message::with("done.namedcplane.kept", vec![name]))),
            };
        }
        let Some(Answer::Path(name)) = answer else {
            return unexpected();
        };
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Step::Failed(Message::new("error.no_view_name"));
        }
        match action {
            // Rename: the plane to rename, then its new name.
            RENAME => match self.renaming.take() {
                None if doc.saved_cplane(&name).is_some() => {
                    self.renaming = Some(name);
                    Step::Ask(Request::new("prompt.namedcplane.new_name", Kind::Path))
                }
                Some(old) if doc.rename_cplane(&old, &name) => Step::Done(Some(Message::with(
                    "done.namedcplane.rename",
                    vec![old, name],
                ))),
                _ => Step::Failed(Message::with("error.no_cplane", vec![name])),
            },
            SAVE if doc.saved_cplane(&name).is_some() => {
                self.replacing = Some(name);
                let mut request = Request::new("prompt.namedcplane.replace", Kind::Choice);
                request.options = vec!["Yes", "No"];
                request.allow_empty = true;
                Step::Ask(request)
            }
            SAVE => Step::View(ViewRequest::SaveCPlane(name)),
            RESTORE => match doc.saved_cplane(&name) {
                Some(plane) => Step::View(ViewRequest::SetCPlane {
                    origin: plane.origin,
                    x: plane.x,
                    y: plane.y,
                }),
                None => Step::Failed(Message::with("error.no_cplane", vec![name])),
            },
            DELETE if doc.delete_cplane(&name) => {
                Step::Done(Some(Message::with("done.namedcplane.delete", vec![name])))
            }
            _ => Step::Failed(Message::with("error.no_cplane", vec![name])),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ViewRequest;
    use crate::commands::run;
    use curva_document::{Document, SavedCPlane};

    fn with_plane(name: &str) -> Document {
        let mut doc = Document::default();
        doc.save_cplane(SavedCPlane {
            name: name.to_owned(),
            origin: [0.0, 0.0, 3.0],
            x: [0.0, 1.0, 0.0],
            y: [-1.0, 0.0, 0.0],
        });
        doc
    }

    #[test]
    fn save_asks_the_viewport_for_its_plane() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["namedcplane", "Save", "Level 2"]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::SaveCPlane("Level 2".to_owned()))
        );
    }

    #[test]
    fn restore_puts_the_viewport_on_the_saved_plane() {
        let mut doc = with_plane("Level 2");
        let mut processor = run(&mut doc, &["namedcplane", "Restore", "level 2"]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::SetCPlane {
                origin: [0.0, 0.0, 3.0],
                x: [0.0, 1.0, 0.0],
                y: [-1.0, 0.0, 0.0],
            })
        );
    }

    #[test]
    fn delete_forgets_it_and_an_unknown_name_fails() {
        let mut doc = with_plane("Level 2");
        run(&mut doc, &["namedcplane", "Delete", "Level 2"]);
        assert!(doc.cplanes().is_empty());
        let mut processor = run(&mut doc, &["namedcplane", "Restore", "Level 2"]);
        assert_eq!(processor.take_view_request(), None);
    }

    #[test]
    fn rename_and_list_as_in_rhino() {
        let mut doc = with_plane("First floor");
        run(
            &mut doc,
            &["namedcplane", "rename", "First floor", "Ground floor"],
        );
        assert_eq!(doc.cplanes()[0].name, "Ground floor");
        let processor = run(&mut doc, &["namedcplane", "list"]);
        assert!(processor.log().last().unwrap().contains("Ground floor"));
    }
}
