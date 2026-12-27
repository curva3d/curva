//! `Units`: sets the unit the model is drawn in, the prompt form of Settings' Units. It asks the
//! same question there: scale the model to keep its real size, or keep the numbers as they are.
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::{Document, Unit};

const SCALE: &str = "Scale";
const KEEP: &str = "Keep";

/// The word the user types for a unit, as the prompt offers it.
fn unit_word(unit: Unit) -> &'static str {
    match unit {
        Unit::Millimetres => "Millimetres",
        Unit::Metres => "Metres",
        Unit::Feet => "Feet",
        Unit::Inches => "Inches",
    }
}

fn unit_named(word: &str) -> Option<Unit> {
    Unit::ALL.into_iter().find(|unit| unit_word(*unit) == word)
}

/// The running command: the unit chosen, until Scale or Keep is answered.
#[derive(Default)]
pub struct Units {
    chosen: Option<Unit>,
}

impl Command for Units {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let current = doc.state().unit;
        let Some(unit) = self.chosen else {
            return match answer {
                None => Step::Ask(Request {
                    prompt: Message::with("prompt.units.choose", vec![current.symbol().to_owned()]),
                    options: Unit::ALL.into_iter().map(unit_word).collect(),
                    ..Request::new("prompt.units.choose", Kind::Choice)
                }),
                Some(Answer::Option(word)) => match unit_named(word) {
                    Some(unit) if unit == current => Step::Done(Some(Message::with(
                        "done.units.same",
                        vec![current.symbol().to_owned()],
                    ))),
                    Some(unit) => {
                        self.chosen = Some(unit);
                        Step::Ask(Request {
                            prompt: Message::with(
                                "ui.units.question",
                                vec![unit.symbol().to_owned()],
                            ),
                            options: vec![SCALE, KEEP],
                            ..Request::new("ui.units.question", Kind::Choice)
                        })
                    }
                    None => unexpected(),
                },
                _ => unexpected(),
            };
        };
        let scale = match answer {
            Some(Answer::Option(SCALE)) => true,
            Some(Answer::Option(KEEP)) => false,
            _ => return unexpected(),
        };
        doc.set_unit(unit, scale);
        Step::Done(Some(Message::with(
            "done.units.set",
            vec![unit.symbol().to_owned()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Unit};

    #[test]
    fn a_unit_is_set_and_the_scale_question_is_answered() {
        let mut doc = Document::default();
        run(&mut doc, &["units", "metres", "keep"]);
        assert_eq!(doc.state().unit, Unit::Metres);
    }

    #[test]
    fn the_same_unit_changes_nothing() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["units", "millimetres"]);
        assert_eq!(doc.state().unit, Unit::Millimetres);
        assert!(
            processor
                .log()
                .last()
                .unwrap()
                .contains(Unit::Millimetres.symbol())
        );
    }
}
