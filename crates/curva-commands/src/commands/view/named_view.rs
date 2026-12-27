//! `NamedView`: saves the last-used viewport's view under a name, brings one back, or forgets it.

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
pub struct NamedView {
    action: Option<&'static str>,
    /// For Rename: the view being renamed, once named.
    renaming: Option<String>,
    /// For Save over a name already in use: the name, until Yes or No is answered.
    replacing: Option<String>,
}

impl Command for NamedView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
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
        // A view already called that name is replaced only on Yes; Enter or No keeps it.
        if let Some(name) = self.replacing.take() {
            return match answer {
                Some(Answer::Option("Yes")) => Step::View(ViewRequest::SaveView(name)),
                _ => Step::Done(Some(Message::with("done.namedview.kept", vec![name]))),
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
            // Rename: the view to rename, then its new name.
            RENAME => match self.renaming.take() {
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
            SAVE if doc.saved_view(&name).is_some() => {
                self.replacing = Some(name);
                let mut request = Request::new("prompt.namedview.replace", Kind::Choice);
                request.options = vec!["Yes", "No"];
                request.allow_empty = true;
                Step::Ask(request)
            }
            SAVE => Step::View(ViewRequest::SaveView(name)),
            RESTORE if doc.saved_view(&name).is_some() => {
                Step::View(ViewRequest::RestoreView(name))
            }
            DELETE if doc.delete_view(&name) => {
                Step::Done(Some(Message::with("done.namedview.delete", vec![name])))
            }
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
            plane: None,
            locked: false,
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
    fn saving_over_a_name_asks_first_and_no_keeps_the_old_view() {
        let mut doc = with_view("Plan");
        let mut processor = run(&mut doc, &["namedview", "save", "plan"]);
        assert_eq!(processor.take_view_request(), None);
        assert!(processor.prompt().unwrap().contains("Replace"));
        processor.submit(&mut doc, "No");
        assert_eq!(processor.take_view_request(), None);
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn saving_over_a_name_replaces_it_on_yes() {
        let mut doc = with_view("Plan");
        let mut processor = run(&mut doc, &["namedview", "save", "plan"]);
        processor.submit(&mut doc, "Yes");
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::SaveView("plan".to_owned()))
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
}
