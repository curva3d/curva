//! The `Diameter` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_kernel::Curve;

/// `Diameter`: the diameter of a circle or an arc, clicked: twice its radius.
#[derive(Default)]
pub struct Diameter;

impl Recipe for Diameter {
    const NAME: &'static str = "diameter";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::pick("prompt.diameter.curve")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(at) = point(cx, 0) else {
            return Ok(Made::default());
        };
        let found =
            crate::commands::curve_at(cx.doc, at, crate::recipe::on_curve(cx.doc.state().unit))
                .map_err(|e| failed(&e))?;
        match found {
            Some((_, Curve::Circle { radius, .. } | Curve::Arc { radius, .. })) => Ok(Made {
                message: Some(Message::with(
                    "done.diameter",
                    vec![cx.doc.length_text(2.0 * radius)],
                )),
                ..Made::default()
            }),
            _ => Err(Message::new("error.radius")),
        }
    }
}

#[cfg(test)]
mod tests {
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn a_circle_of_radius_one_has_a_diameter_of_two() {
        let mut doc = Document::default();
        doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        // The command asks for a click on the curve, not a typed point.
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "diameter");
        processor.click(&mut doc, [1.0, 0.0, 0.0]);
        let expected = doc.length_text(2.0);
        assert!(
            processor.log().iter().any(|line| line.contains(&expected)),
            "the diameter {expected} is reported"
        );
    }
}
