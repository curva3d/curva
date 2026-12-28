//! `UpdateView`: brings a plan or a section view up to date with its model. A section view that
//! has a section line takes the cut the line makes now; a plan view (a Top view with a level) looks
//! down at its level's current height. The view is named at the prompt. One undo step.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct UpdateView;

impl Command for UpdateView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.updateview.view", Kind::Path)),
            Some(Answer::Path(name)) => {
                let name = name.trim().to_owned();
                let Some(id) = doc.saved_view(&name).map(|view| view.id) else {
                    return Step::Failed(Message::with("error.no_view", vec![name]));
                };
                if doc.view_locked(&name) {
                    return Step::Failed(Message::new("error.view_locked"));
                }
                if !doc.update_view(id) {
                    return Step::Failed(Message::with("error.updateview.none", vec![name]));
                }
                Step::Done(Some(Message::with("done.updateview", vec![name])))
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UpdateView;
    use crate::{Answer, Command};
    use curva_document::{Document, SavedView};

    fn plan(level: u64, height: f64) -> SavedView {
        SavedView {
            shows_above: false,
            level: Some(level),
            name: "Plan".to_owned(),
            kind: "Top".to_owned(),
            target: [0.0, 0.0, height],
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
    fn a_plan_follows_its_level_after_update_and_undo_restores_the_cut() {
        let mut doc = Document::default();
        let level = doc.add_level("Level 1", 3000.0).unwrap();
        doc.save_view(plan(level, 0.0));
        let cut = doc.state().levels.get(level).unwrap().cut_height;
        let mut command = UpdateView;
        command.step(&mut doc, None);
        command.step(&mut doc, Some(Answer::Path("Plan".to_owned())));
        assert_eq!(doc.saved_view("Plan").unwrap().target[2], 3000.0 + cut);
        assert!(doc.set_level_elevation(level, 4500.0));
        let mut command = UpdateView;
        command.step(&mut doc, None);
        command.step(&mut doc, Some(Answer::Path("Plan".to_owned())));
        assert_eq!(doc.saved_view("Plan").unwrap().target[2], 4500.0 + cut);
        assert!(doc.undo(), "the update is one undo step");
        assert_eq!(doc.saved_view("Plan").unwrap().target[2], 3000.0 + cut);
    }

    #[test]
    fn a_view_with_no_level_or_line_is_not_updated() {
        let mut doc = Document::default();
        let mut plain = plan(0, 0.0);
        plain.level = None;
        doc.save_view(plain);
        let mut command = UpdateView;
        command.step(&mut doc, None);
        let step = command.step(&mut doc, Some(Answer::Path("Plan".to_owned())));
        assert!(matches!(step, crate::Step::Failed(_)));
    }
}
