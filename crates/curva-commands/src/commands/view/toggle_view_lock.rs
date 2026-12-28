//! `ToggleViewLock`: locks a saved view, or unlocks a locked one. A locked view cannot be changed,
//! renamed or deleted until it is unlocked. One undo step, which brings the old state back.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct ToggleViewLock;

impl Command for ToggleViewLock {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let name = match answer {
            None => return Step::Ask(Request::new("prompt.toggleviewlock.view", Kind::Path)),
            Some(Answer::Path(name)) => name.trim().to_owned(),
            Some(_) => return unexpected(),
        };
        let Some(locked) = doc.saved_view(&name).map(|view| view.locked) else {
            return Step::Failed(Message::with("error.no_view", vec![name]));
        };
        if !doc.set_view_locked(&name, !locked) {
            return unexpected();
        }
        let key = if locked {
            "done.toggleviewlock.unlock"
        } else {
            "done.toggleviewlock.lock"
        };
        Step::Done(Some(Message::with(key, vec![name])))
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
    fn a_view_is_locked_then_unlocked_and_each_is_one_undo_step() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        let processor = run(&mut doc, &["ToggleViewLock", "Plan"]);
        assert!(processor.log().last().unwrap().contains("Locked"));
        assert!(doc.saved_view("Plan").unwrap().locked);
        let processor = run(&mut doc, &["ToggleViewLock", "Plan"]);
        assert!(processor.log().last().unwrap().contains("Unlocked"));
        assert!(!doc.saved_view("Plan").unwrap().locked);
        assert!(doc.undo());
        assert!(doc.saved_view("Plan").unwrap().locked);
    }

    #[test]
    fn an_unknown_view_is_not_locked() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["ToggleViewLock", "Garden"]);
        assert!(processor.log().last().unwrap().contains("Garden"));
        assert!(doc.views().is_empty());
    }
}
