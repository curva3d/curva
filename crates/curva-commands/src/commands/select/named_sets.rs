//! `NamedSelections`: saves the selection under a name, selects a saved set again, or deletes one.
//! An object deleted since drops out of a set.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

const ACTION: &str = "prompt.namedselections.action";
const NAME: &str = "prompt.namedselections.name";

/// What the command is doing, once the action is chosen.
#[derive(Clone, Copy)]
enum Action {
    Save,
    Select,
    Delete,
}

/// The running command: asks for the action, then for the name.
#[derive(Default)]
pub struct NamedSelections {
    action: Option<Action>,
}

impl Command for NamedSelections {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(action) = self.action else {
            return match answer {
                None => Step::Ask(Request {
                    options: vec!["Save", "Select", "Delete"],
                    ..Request::new(ACTION, Kind::Choice)
                }),
                Some(Answer::Option("Save")) => {
                    self.action = Some(Action::Save);
                    Step::Ask(Request::new(NAME, Kind::Path))
                }
                Some(Answer::Option("Select")) => {
                    self.action = Some(Action::Select);
                    Step::Ask(Request::new(NAME, Kind::Path))
                }
                Some(Answer::Option("Delete")) => {
                    self.action = Some(Action::Delete);
                    Step::Ask(Request::new(NAME, Kind::Path))
                }
                _ => unexpected(),
            };
        };
        let Some(Answer::Path(name)) = answer else {
            return unexpected();
        };
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Step::Failed(Message::new("error.namedselection_no_name"));
        }
        match action {
            Action::Save => {
                if doc.selection().is_empty() {
                    return Step::Failed(Message::with("error.namedselection_empty", vec![name]));
                }
                let count = doc.save_named_selection(&name);
                Step::Done(Some(Message::with(
                    "done.namedselection_saved",
                    vec![name, count.to_string()],
                )))
            }
            Action::Select => {
                let Some(ids) = doc.named_selection(&name) else {
                    return Step::Failed(Message::with("error.no_named_selection", vec![name]));
                };
                doc.select(&ids);
                Step::Done(Some(Message::with(
                    "done.namedselection_selected",
                    vec![ids.len().to_string(), name],
                )))
            }
            Action::Delete => {
                if !doc.delete_named_selection(&name) {
                    return Step::Failed(Message::with("error.no_named_selection", vec![name]));
                }
                Step::Done(Some(Message::with(
                    "done.namedselection_deleted",
                    vec![name],
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn a_saved_set_selects_again_and_a_deleted_object_drops_out() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        doc.select(&[a, b]);
        run(&mut doc, &["namedselections", "Save", "pair"]);
        doc.select(&[]);
        run(&mut doc, &["namedselections", "Select", "pair"]);
        assert_eq!(doc.selection(), [a, b]);
        doc.remove(&[b]);
        assert_eq!(doc.named_selection("pair"), Some(vec![a]));
        run(&mut doc, &["namedselections", "Delete", "pair"]);
        assert_eq!(doc.named_selection("pair"), None);
    }

    #[test]
    fn saving_an_empty_selection_is_refused_with_a_reason() {
        let mut doc = Document::default();
        let before = doc.state().clone();
        let processor = run(&mut doc, &["namedselections", "Save", "nothing"]);
        let last = processor.log().len() - 1;
        assert!(processor.is_error_line(last), "the refusal says why");
        assert_eq!(doc.state(), &before);
    }
}
