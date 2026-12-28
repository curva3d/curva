//! `NamedView`: saves the last-used viewport's view under a name, brings one back, or forgets it.

use crate::commands::unexpected;
use crate::commands::view::delete_view::DeleteAsk;
use crate::{Answer, Command, Kind, Message, Request, Step, ViewRequest};
use curva_document::Document;

const SAVE: &str = "Save";
const RESTORE: &str = "Restore";
const DELETE: &str = "Delete";
const LIST: &str = "List";
const RENAME: &str = "Rename";

/// The running command.
#[derive(Default)]
pub struct NamedView {
    action: Option<&'static str>,
    /// For Rename: the view being renamed, once named.
    renaming: Option<String>,
    /// For Delete: the question about a placed view, as DeleteView asks it.
    delete: DeleteAsk,
}

impl Command for NamedView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if self.delete.waiting() {
            return self.delete.answer(doc, answer);
        }
        let Some(action) = self.action else {
            return match answer {
                None => {
                    let names: Vec<&str> = doc.views().iter().map(|v| v.name.as_str()).collect();
                    let key = if names.is_empty() {
                        "prompt.namedview.action_none"
                    } else {
                        "prompt.namedview.action"
                    };
                    Step::Ask(Request {
                        prompt: Message::with(key, vec![names.join(", ")]),
                        options: vec![SAVE, RESTORE, DELETE, RENAME, LIST],
                        ..Request::new(key, Kind::Choice)
                    })
                }
                // The saved views' names, as Rhino's List says them (#776).
                Some(Answer::Option(LIST)) => {
                    let names: Vec<&str> = doc.views().iter().map(|v| v.name.as_str()).collect();
                    Step::Done(Some(Message::with(
                        "done.namedview.list",
                        vec![names.join(", ")],
                    )))
                }
                Some(Answer::Option(word)) => {
                    self.action = Some(word);
                    Step::Ask(Request::new("prompt.namedview.name", Kind::Path))
                }
                _ => unexpected(),
            };
        };
        let Some(Answer::Path(name)) = answer else {
            return unexpected();
        };
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Step::Failed(Message::new("error.no_view_name"));
        }
        match action {
            // Rename: the view to rename, then its new name.
            RENAME => match self.renaming.take() {
                None if doc.view_locked(&name) => Step::Failed(Message::new("error.view_locked")),
                None if doc.saved_view(&name).is_some() => {
                    self.renaming = Some(name);
                    Step::Ask(Request::new("prompt.namedview.new_name", Kind::Path))
                }
                Some(old) if doc.rename_view(&old, &name) => Step::Done(Some(Message::with(
                    "done.namedview.rename",
                    vec![old, name],
                ))),
                _ => Step::Failed(Message::with("error.no_view", vec![name])),
            },
            SAVE if doc.view_locked(&name) => Step::Failed(Message::new("error.view_locked")),
            SAVE => Step::View(ViewRequest::SaveView(name)),
            RESTORE if doc.saved_view(&name).is_some() => {
                Step::View(ViewRequest::RestoreView(name))
            }
            DELETE if doc.view_locked(&name) => Step::Failed(Message::new("error.view_locked")),
            DELETE => match doc.saved_view(&name).map(|view| view.id) {
                Some(id) => self.delete.start(doc, name, id, "done.namedview.delete"),
                None => Step::Failed(Message::with("error.no_view", vec![name])),
            },
            _ => Step::Failed(Message::with("error.no_view", vec![name])),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ViewRequest;
    use crate::commands::run;
    use curva_document::{Document, SavedView};

    fn with_view(name: &str) -> Document {
        let mut doc = Document::default();
        doc.save_view(SavedView {
            shows_above: true,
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
        });
        doc
    }

    #[test]
    fn save_hands_the_name_to_the_view() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["namedview", "save", "Front door"]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::SaveView("Front door".to_owned()))
        );
    }

    #[test]
    fn only_a_saved_name_can_be_restored() {
        let mut doc = with_view("Plan");
        let mut processor = run(&mut doc, &["namedview", "restore", "plan"]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::RestoreView("plan".to_owned()))
        );
        let mut processor = run(&mut doc, &["namedview", "restore", "elsewhere"]);
        assert_eq!(processor.take_view_request(), None);
        assert!(processor.log().last().unwrap().contains("elsewhere"));
    }

    #[test]
    fn delete_forgets_the_view_and_the_prompt_lists_what_is_saved() {
        let mut doc = with_view("Plan");
        let processor = run(&mut doc, &["namedview"]);
        assert!(processor.prompt().unwrap().contains("Plan"));
        run(&mut doc, &["namedview", "delete", "Plan"]);
        assert!(doc.views().is_empty());
    }

    #[test]
    fn rename_and_list_as_in_rhino() {
        let mut doc = with_view("Kitchen");
        run(&mut doc, &["namedview", "rename", "Kitchen", "Hall"]);
        assert_eq!(doc.views()[0].name, "Hall");
        let processor = run(&mut doc, &["namedview", "list"]);
        assert!(processor.log().last().unwrap().contains("Hall"));
    }

    #[test]
    fn deleting_a_placed_named_view_asks_and_yes_deletes_it_and_undo_restores_it() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["Detail", "20,20", "220,170", ""]);
        let sheet = doc.space().expect("a sheet is open");
        let (detail, _) = doc.details_on(sheet).remove(0);
        let id = detail.view.expect("the detail shows a view");
        let name = doc.view_by_id(id).expect("the view").name.clone();
        // Without an answer the view stays: the command is asking, as DeleteView does.
        run(&mut doc, &["namedview", "delete", name.as_str()]);
        assert!(doc.view_by_id(id).is_some(), "not deleted before Yes");
        run(&mut doc, &["namedview", "delete", name.as_str(), "Yes"]);
        assert!(doc.view_by_id(id).is_none());
        assert!(doc.undo());
        assert_eq!(doc.view_by_id(id).expect("back").name, name);
    }
}
