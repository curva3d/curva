//! `Sweep1`: sweeps cross-section curves along one rail, as in Rhino. The rail is chosen first
//! (one curve selected beforehand is taken as it), then the cross sections. `Closed` continues
//! the surface past the last section round to the first, for a closed rail. Rhino's frame
//! styles, shape blending and the other sweep options are still to come
//! (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Body, Curve};

const CLOSED: &str = "Closed";

/// The recipe.
#[derive(Default)]
pub struct Sweep1;

impl Recipe for Sweep1 {
    const NAME: &'static str = "sweep1";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(CLOSED, false)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.sweep1.rail")
                .curves()
                .one()
                .offering(&[]),
        ];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::objects("prompt.sweep1.sections")
                    .curves()
                    .apart()
                    .offering(&[CLOSED]),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(rail)), Some(Value::Objects(chosen))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let Some((rail_id, rail)) = curves_of(cx.doc, rail).into_iter().next() else {
            return Ok(Made::default());
        };
        let sections: Vec<Curve> = curves_of(cx.doc, chosen)
            .into_iter()
            .map(|(_, curve)| curve)
            .collect();
        let body = if cx.toggle(CLOSED) {
            // As in Rhino 8: Closed is only available after two cross-section curves.
            if sections.len() < 2 {
                return Err(Message::new("error.sweep1.closed_two"));
            }
            Body::swept_along_closed(&sections, &rail)
        } else {
            // One surface along the whole rail through every section, as Rhino's Sweep1
            // (#665, #666).
            Body::swept_along(&sections, &rail)
        }
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        Ok(Made {
            derived: vec![Derived {
                shape: Shape::Body(body),
                from: rail_id,
                history: None,
            }],
            message: Some(Message::new("done.sweep1")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn one_curve_selected_beforehand_is_the_rail() {
        let mut doc = Document::default();
        let section = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 6.0]).unwrap());
        doc.select(&[rail]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[section]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 3);
    }

    #[test]
    fn a_circle_swept_along_a_line_makes_a_tube() {
        let mut doc = Document::default();
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 6.0]).unwrap());
        let section = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[rail]);
        processor.submit(&mut doc, "");
        doc.select(&[section]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let area = doc.state().objects[2].shape.body().unwrap().area().unwrap();
        assert!((area - std::f64::consts::TAU * 6.0).abs() < 1e-2);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.len(), 2);
    }

    /// As Rhino 8: `Closed` continues the surface past the last section round to the first one's
    /// shape at the rail's end.
    #[test]
    fn closed_sweep_returns_to_the_first_section_at_the_rails_end() {
        let mut doc = Document::default();
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap());
        let circle = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let square = doc.add(
            Curve::polyline(
                vec![
                    [-2.0, -2.0, 5.0],
                    [2.0, -2.0, 5.0],
                    [2.0, 2.0, 5.0],
                    [-2.0, 2.0, 5.0],
                ],
                true,
            )
            .unwrap(),
        );
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[rail]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "closed");
        doc.select(&[circle, square]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let body = doc.state().objects[3].shape.body().unwrap();
        let mesh = body.mesh().unwrap();
        let widest = mesh
            .positions
            .iter()
            .filter(|p| p[2] > 9.5)
            .map(|p| p[0].abs().max(p[1].abs()))
            .fold(0.0, f64::max);
        assert!((widest - 1.0).abs() < 0.05, "{widest}");
    }

    /// As Rhino 8: Closed is only available after two cross-section curves.
    #[test]
    fn closed_sweep_with_one_section_is_refused() {
        let mut doc = Document::default();
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 6.0]).unwrap());
        let section = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "sweep1");
        doc.select(&[rail]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "closed");
        doc.select(&[section]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 2);
    }
}
