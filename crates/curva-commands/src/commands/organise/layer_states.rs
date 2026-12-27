//! `LayerStateManager`: saves each layer's visibility, lock, colour, linetype and print width under
//! a name, restores a saved state, renames or deletes one. A layer added since a state was saved is
//! left alone by a restore.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

const ACTION: &str = "prompt.layerstate.action";
const NAME: &str = "prompt.layerstate.name";

/// What the command is doing, once the action is chosen.
#[derive(Clone, Copy)]
enum Action {
    Save,
    Restore,
    Rename,
    Delete,
}

/// The running command: asks for the action, then for the state's name (and, for a rename, the
/// new name).
#[derive(Default)]
pub struct LayerStateManager {
    action: Option<Action>,
    /// The state a rename is taking its new name, once its old name is given.
    renaming: Option<String>,
}

impl Command for LayerStateManager {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(action) = self.action else {
            let chosen = match answer {
                None => {
                    return Step::Ask(Request {
                        options: vec!["Save", "Restore", "Rename", "Delete"],
                        ..Request::new(ACTION, Kind::Choice)
                    });
                }
                Some(Answer::Option("Save")) => Action::Save,
                Some(Answer::Option("Restore")) => Action::Restore,
                Some(Answer::Option("Rename")) => Action::Rename,
                Some(Answer::Option("Delete")) => Action::Delete,
                _ => return unexpected(),
            };
            self.action = Some(chosen);
            return Step::Ask(Request::new(NAME, Kind::Path));
        };
        let Some(Answer::Path(name)) = answer else {
            return unexpected();
        };
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Step::Failed(Message::new("error.layerstate_no_name"));
        }
        match action {
            Action::Save => {
                let count = doc.save_layer_state(&name);
                Step::Done(Some(Message::with(
                    "done.layerstate_saved",
                    vec![name, count.to_string()],
                )))
            }
            Action::Restore => {
                if !doc.restore_layer_state(&name) {
                    return Step::Failed(Message::with("error.no_layerstate", vec![name]));
                }
                Step::Done(Some(Message::with("done.layerstate_restored", vec![name])))
            }
            Action::Delete => {
                if !doc.delete_layer_state(&name) {
                    return Step::Failed(Message::with("error.no_layerstate", vec![name]));
                }
                Step::Done(Some(Message::with("done.layerstate_deleted", vec![name])))
            }
            Action::Rename => match self.renaming.take() {
                None => {
                    if !doc.layer_state_names().contains(&name) {
                        return Step::Failed(Message::with("error.no_layerstate", vec![name]));
                    }
                    self.renaming = Some(name);
                    Step::Ask(Request::new("prompt.layerstate.newname", Kind::Path))
                }
                Some(old) => {
                    if !doc.rename_layer_state(&old, &name) {
                        return Step::Failed(Message::with(
                            "error.layerstate_name_taken",
                            vec![name],
                        ));
                    }
                    Step::Done(Some(Message::with("done.layerstate_renamed", vec![name])))
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_restore_brings_back_the_saved_look_and_leaves_a_later_layer_alone() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        run(&mut doc, &["layerstatemanager", "Save", "plan"]);
        run(&mut doc, &["hidelayer", "Walls"]);
        assert!(!doc.state().layer_shown(walls));
        let later = doc.add_layer("Later".to_owned());
        doc.set_layer_visible(later, false);
        run(&mut doc, &["layerstatemanager", "Restore", "plan"]);
        assert!(doc.state().layer_shown(walls), "the saved state is back");
        assert!(
            !doc.state().layer_shown(later),
            "a layer added later is left alone"
        );
    }

    #[test]
    fn a_state_can_be_renamed_and_deleted() {
        let mut doc = Document::default();
        doc.add_layer("Walls".to_owned());
        run(&mut doc, &["layerstatemanager", "Save", "plan"]);
        run(&mut doc, &["layerstatemanager", "Rename", "plan", "sheet"]);
        assert_eq!(doc.layer_state_names(), ["sheet"]);
        run(&mut doc, &["layerstatemanager", "Delete", "sheet"]);
        assert!(doc.layer_state_names().is_empty());
    }
}
