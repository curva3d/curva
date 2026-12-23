//! `NamedView`: saves the last-used viewport's view under a name, brings one back, or forgets it.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step, ViewRequest};
use curva_document::Document;

const SAVE: &str = "Save";
const RESTORE: &str = "Restore";
const DELETE: &str = "Delete";
const LIST: &str = "List";
const RENAME: &str = "Rename";
// The Views panel's Duplicate and Duplicate with annotation (spec `layouts-and-views-panels.md`
// §2.2): the same view again, with or without the annotation that belongs to it (§2.2a).
const DUPLICATE: &str = "Duplicate";
const DUPLICATE_ANNOTATION: &str = "DuplicateAnnotation";
// The Update action for a plan or section waiting for its update (`live-plans.md` §3).
const UPDATE: &str = "Update";

/// The running command.
#[derive(Default)]
pub struct NamedView {
    action: Option<&'static str>,
    /// For Rename: the view being renamed, once named.
    renaming: Option<String>,
}

impl Command for NamedView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(action) = self.action else {
            return self.choose_action(doc, answer);
        };
        let Some(Answer::Path(name)) = answer else {
            return unexpected();
        };
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Step::Failed(Message::new("error.no_view_name"));
        }
        self.act(doc, action, name)
    }
}

impl NamedView {
    /// The chosen action on the view named `name`.
    fn act(&mut self, doc: &mut Document, action: &'static str, name: String) -> Step {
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
            SAVE => Step::View(ViewRequest::SaveView(name)),
            RESTORE if doc.saved_view(&name).is_some() => {
                Step::View(ViewRequest::RestoreView(name))
            }
            DELETE if doc.delete_view(&name) => {
                Step::Done(Some(Message::with("done.namedview.delete", vec![name])))
            }
            UPDATE if doc.saved_view(&name).is_some() => Step::View(ViewRequest::UpdateView(name)),
            DUPLICATE => match doc.duplicate_view(&name) {
                Some(copy) => Step::Done(Some(Message::with(
                    "done.namedview.duplicate",
                    vec![name, copy],
                ))),
                None => Step::Failed(Message::with("error.no_view", vec![name])),
            },
            DUPLICATE_ANNOTATION => match doc.duplicate_view_with_annotation(&name) {
                Some(copy) => Step::Done(Some(Message::with(
                    "done.namedview.duplicate_annotation",
                    vec![name, copy],
                ))),
                None => Step::Failed(Message::with("error.no_view", vec![name])),
            },
            _ => Step::Failed(Message::with("error.no_view", vec![name])),
        }
    }

    /// The first step: which action the view command does, and for List its answer, else its name.
    fn choose_action(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => {
                let names: Vec<&str> = doc.views().iter().map(|v| v.name.as_str()).collect();
                let key = if names.is_empty() {
                    "prompt.namedview.action_none"
                } else {
                    "prompt.namedview.action"
                };
                Step::Ask(Request {
                    prompt: Message::with(key, vec![names.join(", ")]),
                    options: vec![
                        SAVE,
                        RESTORE,
                        DELETE,
                        RENAME,
                        LIST,
                        DUPLICATE,
                        DUPLICATE_ANNOTATION,
                        UPDATE,
                    ],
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
            shadows: None,
            id: 0,
            look: None,
            display: None,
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
            folder: None,
            scale: None,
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
}
