//! `SetLevelView`: shows a level's plan, top or 3D view, with that level as the current one.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step, ViewName, ViewRequest};
use curva_document::Document;

/// The words the view question offers.
const VIEW_WORDS: [&str; 3] = ["Plan", "Top", "3D"];

/// Where the command is in its questions.
#[derive(Clone, Copy, Default)]
enum Stage {
    /// Asking for the level, by name or with Enter for the current one.
    #[default]
    Level,
    /// Asking for the view of the level with this id.
    View(u64),
}

/// The running command.
#[derive(Default)]
pub struct SetLevelView {
    /// Where the questions stand.
    stage: Stage,
}

impl Command for SetLevelView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.stage, answer) {
            (Stage::Level, None) => {
                if doc.state().levels.is_empty() {
                    return Step::Failed(Message::new("error.setlevelview.no_levels"));
                }
                level_step()
            }
            (Stage::Level, Some(answer)) => self.take_level(doc, answer),
            (Stage::View(level), Some(Answer::Option(word))) => show(doc, level, word),
            (Stage::View(_), _) => unexpected(),
        }
    }
}

impl SetLevelView {
    /// Reads the level's name, or takes the current level for an empty answer.
    fn take_level(&mut self, doc: &Document, answer: Answer) -> Step {
        let typed = match answer {
            Answer::Empty => String::new(),
            Answer::Path(name) => name,
            _ => return unexpected(),
        };
        let levels = &doc.state().levels;
        let level = if typed.trim().is_empty() {
            match levels.current() {
                Some(level) => level.id,
                None => return Step::Failed(Message::new("error.setlevelview.no_current")),
            }
        } else {
            match levels.named(&typed) {
                Some(level) => level.id,
                None => {
                    return Step::Failed(Message::with(
                        "error.setlevelview.no_level",
                        vec![typed.trim().to_owned()],
                    ));
                }
            }
        };
        self.stage = Stage::View(level);
        view_step()
    }
}

/// The step asking for the level, which Enter answers with the current one.
fn level_step() -> Step {
    Step::Ask(Request {
        allow_empty: true,
        ..Request::new("prompt.setlevelview.level", Kind::Path)
    })
}

/// The step asking which view of the level to show.
fn view_step() -> Step {
    Step::Ask(Request {
        options: VIEW_WORDS.to_vec(),
        ..Request::new("prompt.setlevelview.view", Kind::Choice)
    })
}

/// Makes the level the current one and turns the last-used viewport into the chosen view.
/// Plan and Top both use the top view: its plan is cut at the current level's cut height.
fn show(doc: &mut Document, level: u64, word: &str) -> Step {
    let view = match word {
        "Plan" | "Top" => ViewName::Top,
        "3D" => ViewName::Perspective,
        _ => return unexpected(),
    };
    if !doc.set_current_level(level) {
        return unexpected();
    }
    Step::View(ViewRequest::Show(view))
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use crate::{ViewName, ViewRequest};
    use curva_document::Document;

    #[test]
    fn a_named_level_asks_for_the_view_then_shows_it_on_that_level() {
        let mut doc = Document::default();
        let _ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        let mut processor = run(&mut doc, &["SetLevelView", "First floor"]);
        assert!(processor.is_running());
        assert_eq!(processor.take_view_request(), None);
        processor.submit(&mut doc, "Top");
        assert!(!processor.is_running());
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::Show(ViewName::Top))
        );
        assert_eq!(processor.take_view_request(), None);
        assert_eq!(doc.state().levels.current().map(|l| l.id), Some(first));
    }
}
