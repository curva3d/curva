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
            Step::Done(_) => {
                *self = Self::Passed;
                Gate::Go(None)
            }
            other => Gate::Wait(Box::new(other)),
        }
    }
}
