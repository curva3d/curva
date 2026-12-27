//! `Length`: measures curves. `Units` shows the total in a unit chosen from the words it takes
//! (from Curva's reference row; not yet checked against Rhino 8's help page). `Area` shares the
//! unit words and the conversion.

use crate::commands::{curves_of, geometry_failed, objects_or_selection, unexpected};
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::{Document, Unit};

pub(super) const UNITS: &str = "Units";
/// The unit words `Units` takes, as Settings names them.
pub(super) const UNIT_WORDS: [&str; 4] = ["Millimetres", "Metres", "Feet", "Inches"];

/// The unit a `Units` word names.
pub(super) fn unit_named(word: &str) -> Option<Unit> {
    UNIT_WORDS
        .iter()
        .position(|name| *name == word)
        .map(|i| Unit::ALL[i])
}

/// How many of `to` one of `from` is: the factor a length in `from` is multiplied by.
pub(super) fn factor(from: Unit, to: Unit) -> f64 {
    from.millimetres() / to.millimetres()
}

/// The step asking for objects, with `Units` offered.
pub(super) fn objects_step(key: &'static str) -> Step {
    Step::Ask(Request {
        options: vec![UNITS],
        ..Request::new(key, Kind::Objects)
    })
}

/// The step asking which unit `Units` shows.
pub(super) fn units_step() -> Step {
    Step::Ask(Request {
        options: UNIT_WORDS.to_vec(),
        ..Request::new("prompt.length.units", Kind::Choice)
    })
}

/// The running command.
#[derive(Default)]
pub struct Length {
    /// Waiting for the unit word after `Units`.
    choosing: bool,
    unit: Option<Unit>,
}

impl Command for Length {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if self.choosing {
            let Some(Answer::Option(word)) = answer else {
                return unexpected();
            };
            let Some(unit) = unit_named(word) else {
                return units_step();
            };
            self.choosing = false;
            self.unit = Some(unit);
            return objects_step("prompt.length.objects");
        }
        if matches!(answer, Some(Answer::Option(UNITS))) {
            self.choosing = true;
            return units_step();
        }
        let Some(chosen) = objects_or_selection(doc, answer) else {
            return objects_step("prompt.length.objects");
        };
        let mut total = 0.0;
        for (_, curve) in curves_of(doc, &chosen) {
            match curve.length() {
                Ok(length) => total += length,
                Err(error) => return geometry_failed(&error),
            }
        }
        let text = match self.unit {
            Some(unit) => curva_document::units::format_length(
                total * factor(doc.state().unit, unit),
                unit,
                doc.state().length_display,
            ),
            None => doc.length_text(total),
        };
        Step::Done(Some(Message::with("done.length", vec![text])))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn it_adds_up_the_selected_curves() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [3.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([0.0; 3], [0.0, 4.0, 0.0]).unwrap());
        doc.select(&[a, b]);
        let processor = run(&mut doc, &["length"]);
        assert!(processor.log()[0].contains("7.000"));
    }

    #[test]
    fn units_shows_the_total_in_the_unit_chosen() {
        // Seven millimetres is 0.007 metres. The unit is chosen first, then the objects are taken
        // from the selection with Enter: a selection made before the command is used at once.
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [3.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([0.0; 3], [0.0, 4.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "length");
        processor.submit(&mut doc, "Units");
        processor.submit(&mut doc, "Metres");
        doc.select(&[a, b]);
        processor.submit(&mut doc, "");
        assert!(
            processor.log()[0].contains("0.007"),
            "{:?}",
            processor.log()
        );
    }
}
