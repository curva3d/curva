//! The `OffsetCrvOnSrf` command.

use super::support::*;
use crate::Message;
use crate::commands::arguments::*;
use crate::commands::support::*;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_document::Shape;

/// `OffsetCrvOnSrf`: a curve on a surface moved along it by a distance, to the side of a point.
#[derive(Default)]
pub struct OffsetCrvOnSrf;

impl Recipe for OffsetCrvOnSrf {
    const NAME: &'static str = "offsetcrvonsrf";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.offsetcrvonsrf.curve")
                .curves()
                .one(),
        ];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::objects("prompt.offsetcrvonsrf.surface")
                    .bodies()
                    .one(),
            );
        }
        if cx.values.len() >= 2 {
            steps
                .push(StepDef::number("prompt.offset.distance").remembered_length("Distance", 1.0));
        }
        if cx.values.len() >= 3 {
            steps.push(StepDef::point("prompt.offset.side"));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some((_, curve)), Some((id, body)), Some(distance), Some(side)) = (
            first_curve(cx, 0),
            first_body(cx, 1),
            number(cx, 2),
            point(cx, 3),
        ) else {
            return Ok(Made::default());
        };
        let moved = body
            .offset_on_surface(&curve, distance, side)
            .map_err(|e| failed(&e))?;
        Ok(Made {
            derived: vec![Derived {
                shape: Shape::Curve(moved),
                from: id,
                history: None,
            }],
            message: Some(Message::new("done.offsetcrvonsrf")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    #[test]
    fn the_offset_runs_on_to_the_surface_edges_as_in_rhino() {
        // Rhino 8 (#981): a line 1,5 to 9,5 on the square 0,0 to 10,10, offset 2 toward the
        // side of 10,8, is extended to the surface's edges: from x=0 to x=10 at y=7.
        let mut doc = Document::default();
        let square = Body::ruled(
            &Curve::line([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]).unwrap(),
            &Curve::line([0.0, 10.0, 0.0], [10.0, 10.0, 0.0]).unwrap(),
            false,
        )
        .unwrap();
        let surface = doc.add_body(square);
        let base = doc.add(Curve::line([1.0, 5.0, 0.0], [9.0, 5.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        doc.select(&[base]);
        processor.submit(&mut doc, "offsetcrvonsrf");
        doc.select(&[surface]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "2");
        processor.submit(&mut doc, "10,8,0");
        let moved = doc
            .state()
            .objects
            .iter()
            .rev()
            .find_map(|o| o.curve().cloned())
            .unwrap()
            .sample()
            .unwrap();
        let xs: Vec<f64> = moved.iter().map(|p| p[0]).collect();
        let (lo, hi) = (
            xs.iter().cloned().fold(f64::INFINITY, f64::min),
            xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        );
        assert!(
            lo.abs() < 1e-6 && (hi - 10.0).abs() < 1e-6,
            "x from {lo} to {hi}"
        );
        assert!(moved.iter().all(|p| (p[1] - 7.0).abs() < 1e-6));
    }
}
