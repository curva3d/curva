//! `NewCloneViewFolder`: makes a clone view folder, one view for each level chosen, each set up as
//! the saved view the user names (its camera or cut, style, layers, scale and sun). The levels are
//! typed separated by commas; Enter takes every level, and then a level added later gets a view
//! too. One undo step takes the folder and its views back.

use super::floor_plan_per_level::level_ids;
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::{CloneViewError, Document};

/// The running command.
#[derive(Default)]
pub struct NewCloneViewFolder {
    /// The set-up view, by id, once it is named.
    set_up: Option<u64>,
    /// The folder's name, once it is typed.
    name: Option<String>,
}

impl Command for NewCloneViewFolder {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        // Enter on the levels step takes every level, as an empty list does.
        let answer = match answer {
            Some(Answer::Empty) => Some(Answer::Path(String::new())),
            other => other,
        };
        let Some(set_up) = self.set_up else {
            return self.choose_view(doc, answer);
        };
        let Some(name) = self.name.clone() else {
            return self.choose_name(answer);
        };
        match answer {
            None => Step::Ask(Request {
                allow_empty: true,
                ..Request::new("prompt.cloneview.levels", Kind::Path)
            }),
            Some(Answer::Path(typed)) => self.make(doc, set_up, &name, &typed),
            Some(_) => unexpected(),
        }
    }
}

impl NewCloneViewFolder {
    /// The first step: the set-up view, which must exist and not be locked.
    fn choose_view(&mut self, doc: &Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.cloneview.view", Kind::Path)),
            Some(Answer::Path(typed)) => {
                let typed = typed.trim().to_owned();
                match doc.saved_view(&typed) {
                    Some(view) if view.locked => Step::Failed(Message::new("error.view_locked")),
                    Some(view) => {
                        self.set_up = Some(view.id);
                        Step::Ask(Request::new("prompt.cloneview.name", Kind::Path))
                    }
                    None => Step::Failed(Message::with("error.no_view", vec![typed])),
                }
            }
            Some(_) => unexpected(),
        }
    }

    /// The second step: the folder's name, which the views' names begin with.
    fn choose_name(&mut self, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.cloneview.name", Kind::Path)),
            Some(Answer::Path(typed)) => {
                self.name = Some(typed.trim().to_owned());
                Step::Ask(Request {
                    allow_empty: true,
                    ..Request::new("prompt.cloneview.levels", Kind::Path)
                })
            }
            Some(_) => unexpected(),
        }
    }

    /// The last step: makes the folder for the levels typed, or says why it cannot.
    fn make(&self, doc: &mut Document, set_up: u64, name: &str, typed: &str) -> Step {
        let ids = match level_ids(doc, typed) {
            Ok(ids) => ids,
            Err(message) => return Step::Failed(message),
        };
        let every = typed.split(',').all(|part| part.trim().is_empty());
        match doc.add_clone_view_folder(name, set_up, &ids, every) {
            Ok(()) => Step::Done(Some(Message::with(
                "done.cloneview",
                vec![name.to_owned(), ids.len().to_string()],
            ))),
            Err(CloneViewError::NoName | CloneViewError::NameTaken) => {
                Step::Failed(Message::with("error.cloneview_name", vec![name.to_owned()]))
            }
            Err(CloneViewError::ViewLocked) => Step::Failed(Message::new("error.view_locked")),
            Err(CloneViewError::NoLevels) => {
                Step::Failed(Message::new("error.floorplan_no_levels"))
            }
            Err(CloneViewError::NoView) => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, SavedView};

    fn view(name: &str, locked: bool) -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [1.0, 2.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: Some(vec![7]),
            sun: None,
            locked,
            id: 0,
            crop: None,
            folder: None,
            scale: Some(0.02),
            section_cut: None,
            depends_on: None,
        }
    }

    #[test]
    fn three_levels_give_three_views_set_up_as_the_named_view() {
        let mut doc = Document::default();
        doc.add_level("Ground", 0.0).expect("a level");
        doc.add_level("First", 3000.0).expect("a level");
        doc.add_level("Roof", 6000.0).expect("a level");
        doc.save_view(view("Plan", false));
        run(&mut doc, &["NewCloneViewFolder", "Plan", "Floors", ""]);
        let views = doc.views_in_folder("Floors");
        assert_eq!(views.len(), 3);
        for made in &views {
            assert_eq!(made.scale, Some(0.02));
            assert_eq!(made.hidden_layers.as_deref(), Some(&[7][..]));
            assert!(made.level.is_some());
        }
        assert!(doc.saved_view("Floors, Roof").is_some());
        assert!(doc.undo());
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn a_locked_set_up_view_is_refused_and_nothing_is_made() {
        let mut doc = Document::default();
        doc.add_level("Ground", 0.0).expect("a level");
        doc.save_view(view("Plan", true));
        let processor = run(&mut doc, &["NewCloneViewFolder", "Plan"]);
        assert!(processor.log().last().unwrap().contains("locked"));
        assert!(doc.clone_view_folder("Floors").is_none());
        assert_eq!(doc.views().len(), 1);
    }
}
