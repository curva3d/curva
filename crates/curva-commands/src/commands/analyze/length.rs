//! `Length`: measures curves, and a built wall by its path. Other objects have no length, and are
//! refused with the reason rather than measured as nothing. `Units` shows the total in a unit chosen from the words it takes
//! (from Curva's reference row; not yet checked against Rhino 8's help page). `Area` shares the
//! unit words and the conversion.

use crate::commands::{curves_of, geometry_failed, objects_or_selection, unexpected};
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::opo::PATH;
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

/// The length of an open path through `points`, in model units.
pub(crate) fn path_length(points: &[[f64; 3]]) -> f64 {
    points
        .windows(2)
        .map(|pair| {
            let d = [
                pair[1][0] - pair[0][0],
                pair[1][1] - pair[0][1],
                pair[1][2] - pair[0][2],
            ];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .sum()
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
        let mut measured = 0;
        for (_, curve) in curves_of(doc, &chosen) {
            match curve.length() {
                Ok(length) => {
                    total += length;
                    measured += 1;
                }
                Err(error) => return geometry_failed(&error),
            }
        }
        // A built wall's length is its path, the line it was drawn along.
        for id in &chosen {
            if let Some(path) = doc.opo_object(*id).and_then(|item| item.inputs.get(PATH)) {
                total += path_length(path);
                measured += 1;
            }
        }
        if measured == 0 {
            return Step::Failed(Message::new("error.length_none"));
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
    use curva_kernel::{Body, Curve};

    #[test]
    fn it_adds_up_the_selected_curves() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [3.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([0.0; 3], [0.0, 4.0, 0.0]).unwrap());
        doc.select(&[a, b]);
        let processor = run(&mut doc, &["length"]);
        assert!(processor.log()[0].contains("7.000"));
    }

    /// A wall drawn 5000 long has a length of 5000: its path.
    #[test]
    fn a_wall_is_measured_by_its_path() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        doc.select(&[wall]);
        let processor = run(&mut doc, &["length"]);
        assert!(
            processor.log()[0].contains("5000.000"),
            "{:?}",
            processor.log()
        );
    }

    /// A solid has no length: the refusal says so, rather than "Length: 0".
    #[test]
    fn a_solid_is_refused_with_a_reason() {
        let mut doc = Document::default();
        let id = doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["length"]);
        let last = processor.log().len() - 1;
        assert!(processor.is_error_line(last), "{:?}", processor.log());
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
