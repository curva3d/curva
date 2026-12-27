//! `Length`: measures curves, and a built wall by its path. Other objects have no length, and are
//! refused with the reason rather than measured as nothing.

use crate::commands::{ask_objects, curves_of, geometry_failed, objects_or_selection};
use crate::{Answer, Command, Message, Step};
use curva_document::Document;
use curva_document::opo::PATH;

/// The running command.
#[derive(Default)]
pub struct Length;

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

impl Command for Length {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(chosen) = objects_or_selection(doc, answer) else {
            return ask_objects("prompt.length.objects");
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
        Step::Done(Some(Message::with(
            "done.length",
            vec![doc.length_text(total)],
        )))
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
}
