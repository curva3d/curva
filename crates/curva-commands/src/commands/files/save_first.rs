//! `New` and `Open` ask to save first when the model has unsaved changes, as Rhino 8 does
//! (#996): Yes saves and goes on, No goes on without saving, Cancel keeps the model.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

const YES: &str = "Yes";
const NO: &str = "No";
const CANCEL: &str = "Cancel";

/// Whether the command may go on, with the answer it is then given, or what it does meanwhile.
pub(super) enum Gate {
    Go(Option<Answer>),
    Wait(Box<Step>),
}

/// How far the question has got.
#[derive(Default)]
pub(super) enum SaveFirst {
    #[default]
    NotAsked,
    Asked,
    Saving(super::save::Save),
    Passed,
}

impl SaveFirst {
    /// Answers for the command until the model is safe to replace; `kept` is the note when the
    /// person cancels.
    pub(super) fn gate(
        &mut self,
        doc: &mut Document,
        answer: Option<Answer>,
        kept: &'static str,
    ) -> Gate {
        match self {
            Self::Passed => Gate::Go(answer),
            Self::NotAsked if !doc.unsaved_changes() => {
                *self = Self::Passed;
                Gate::Go(answer)
            }
            Self::NotAsked => {
                *self = Self::Asked;
                Gate::Wait(Box::new(Step::Ask(Request {
                    options: vec![YES, NO, CANCEL],
                    ..Request::new("prompt.save_changes", Kind::Choice)
                })))
            }
            Self::Asked => match answer {
                Some(Answer::Option(YES)) => {
                    *self = Self::Saving(super::save::Save::default());
                    self.save(doc, None)
                }
                Some(Answer::Option(NO)) => {
                    *self = Self::Passed;
                    Gate::Go(None)
                }
                Some(Answer::Option(CANCEL)) => {
                    Gate::Wait(Box::new(Step::Done(Some(Message::new(kept)))))
                }
                _ => Gate::Wait(Box::new(unexpected())),
            },
            Self::Saving(_) => self.save(doc, answer),
        }
    }

    /// `Save`, asking for a file for a model that has none; the command goes on once it is done.
    fn save(&mut self, doc: &mut Document, answer: Option<Answer>) -> Gate {
        let Self::Saving(save) = self else {
            return Gate::Wait(Box::new(unexpected()));
        };
        match save.step(doc, answer) {
            // Going on is right only when the model is saved: a save that was cancelled or failed keeps
            // the changes, so the command stops there with its message.
            Step::Done(message) if doc.unsaved_changes() => {
                *self = Self::Passed;
                Gate::Wait(Box::new(Step::Done(message)))
            }
            Step::Done(_) => {
                *self = Self::Passed;
                Gate::Go(None)
            }
            other => Gate::Wait(Box::new(other)),
        }
    }
}

#[cfg(test)]
mod save_first_tests {
    use super::{Gate, SaveFirst};
    use crate::{Answer, Step};
    use curva_document::Document;
    use curva_document::annotation::{Annotation, Text, TextAlign};

    #[test]
    fn the_unsaved_question_offers_yes_no_and_cancel() {
        let mut doc = Document::default();
        doc.add_annotation(Annotation::Text(Text {
            content: "Kitchen".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.5,
            font: None,
            align: TextAlign::Left,
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            style: 0,
        }));
        let mut gate = SaveFirst::NotAsked;
        match gate.gate(&mut doc, None, "kept") {
            Gate::Wait(step) => match *step {
                Step::Ask(request) => {
                    assert_eq!(request.options, vec!["Yes", "No", "Cancel"])
                }
                _ => panic!("expected a question"),
            },
            Gate::Go(_) => panic!("the command went on without asking"),
        }
    }

    #[test]
    fn a_cancelled_save_stops_the_command_and_keeps_the_model() {
        let mut doc = Document::default();
        doc.add_annotation(Annotation::Text(Text {
            content: "Kitchen".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.5,
            font: None,
            align: TextAlign::Left,
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            style: 0,
        }));
        assert!(doc.unsaved_changes());
        let mut gate = SaveFirst::Saving(crate::commands::files::save::Save::default());
        match gate.gate(&mut doc, Some(Answer::Option("Cancel")), "kept") {
            Gate::Wait(step) => assert!(matches!(*step, Step::Done(_))),
            Gate::Go(_) => panic!("the command went on past a save that was cancelled"),
        }
    }
}
