//! `Pan`, as in Rhino (#875, measured): drag in a view to slide it, or an option for one step. Either
//! ends the command.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, PanStep, Request, Step, ViewRequest};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct Pan;

impl Command for Pan {
    fn step(&mut self, _doc: &mut Document, answer: Option<Answer>) -> Step {
        let way = match answer {
            None => {
                // The interface slides the view for a drag at this prompt, then answers Enter.
                return Step::Ask(Request {
                    options: PanStep::NAMES.to_vec(),
                    allow_empty: true,
                    ..Request::new(crate::PAN_PROMPT, Kind::Choice)
                });
            }
            Some(Answer::Empty) => return Step::Done(None),
            Some(Answer::Option(name)) => PanStep::named(name),
            Some(_) => None,
        };
        way.map_or_else(unexpected, |way| Step::View(ViewRequest::PanBy(way)))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use crate::{PanStep, ViewRequest};
    use curva_document::Document;

    #[test]
    fn an_option_is_one_step_and_ends_it() {
        let mut doc = Document::default();
        for (typed, step) in [("Left", PanStep::Left), ("out", PanStep::Out)] {
            let mut processor = run(&mut doc, &["pan", typed]);
            assert_eq!(
                processor.take_view_request(),
                Some(ViewRequest::PanBy(step))
            );
            assert!(!processor.is_running());
        }
    }

    #[test]
    fn it_asks_as_rhino_does_and_enter_ends_it() {
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["pan"]);
        let offered: Vec<&str> = processor.options().iter().map(|(n, _)| *n).collect();
        assert_eq!(offered, ["Down", "Left", "Right", "Up", "In", "Out"]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(processor.take_view_request(), None);
    }
}
