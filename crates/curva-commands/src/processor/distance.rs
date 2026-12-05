//! A number typed where a step asks for one, or a position typed where it asks for a distance:
//! the position then gives its distance from where the step measures, as a click there does and
//! as Rhino takes it (Polygon's "Second star radius", measured 5 December 2026, #931).

use super::{Answer, Document, Processor, Request, parse_point};
use curva_document::units::parse_length;

impl Processor {
    /// The answer `typed` gives a number step: the number typed, or for a step that measures
    /// from a point, the distance of the position typed from it (its size along the step's
    /// direction, when it has one), as a click there would give.
    pub(super) fn typed_number(
        &self,
        doc: &Document,
        request: &Request,
        typed: &str,
    ) -> Option<Answer> {
        let unit = doc.state().unit;
        if let Some(number) = parse_length(typed, unit) {
            return Some(Answer::Number(number));
        }
        let from = request.from?;
        let at = parse_point(typed, self.last_point, doc.work_frame(), unit)?;
        let distance = request
            .along_value(at)
            .unwrap_or_else(|| curva_kernel::gap(at, from));
        Some(Answer::Number(distance))
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    /// The radius of the circle the steps make.
    fn radius(steps: &[&str]) -> Option<f64> {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for step in steps {
            processor.submit(&mut doc, step);
        }
        match doc.state().objects.last().and_then(|o| o.curve()) {
            Some(Curve::Circle { radius, .. }) => Some(*radius),
            _ => None,
        }
    }

    #[test]
    fn a_position_typed_for_a_distance_gives_its_distance_from_where_the_step_measures() {
        assert_eq!(radius(&["circle", "0,0", "3,4"]), Some(5.0));
        assert_eq!(radius(&["circle", "1,1", "4"]), Some(4.0));
    }

    #[test]
    fn a_number_step_that_measures_from_nowhere_still_takes_only_numbers() {
        // Divide's number of segments, asked once a curve is picked.
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0, 0.0, 0.0], [9.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "divide");
        let asked = processor.request().map(|r| r.prompt.clone());
        assert!(asked.is_some(), "Divide asks nothing");
        processor.submit(&mut doc, "3,4");
        let now = processor.request().map(|r| r.prompt.clone());
        assert_eq!(now, asked, "a position answered it");
    }
}
