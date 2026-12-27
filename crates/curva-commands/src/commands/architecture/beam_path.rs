//! `BeamSetPath` (after `WallSetPath`): pick a beam, then a straight line or polyline, and the beam
//! runs from the curve's first point to its last. A curve that is not straight leaves the beam as
//! it was.

use super::wall_shapes::straight_run;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::members::BEAM_TYPE;
use curva_document::Shape;
use curva_document::opo::PATH;

/// The recipe.
#[derive(Default)]
pub struct BeamSetPath;

impl Recipe for BeamSetPath {
    const NAME: &'static str = "beamsetpath";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.beamsetpath.beam").one(),
            StepDef::objects("prompt.beamsetpath.curve").curves().one(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&beam) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let Some(mut object) = cx.doc.opo_object(beam).cloned() else {
            return Err(Message::new("error.beamsetpath.not_beam"));
        };
        if object.opo_type != BEAM_TYPE {
            return Err(Message::new("error.beamsetpath.not_beam"));
        }
        let Some(&curve_id) = objects(cx, 1).first() else {
            return Ok(Made::default());
        };
        let run = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == curve_id)
            .and_then(|o| o.shape.curve())
            .and_then(straight_run)
            .ok_or_else(|| Message::new("error.beamsetpath.straight"))?;
        let (first, last) = match (run.first(), run.last()) {
            (Some(first), Some(last)) if curva_kernel::gap(*first, *last) > 1e-9 => (*first, *last),
            _ => return Err(Message::new("error.beamsetpath.short")),
        };
        object.inputs.insert(PATH.to_owned(), vec![first, last]);
        Ok(Made {
            replace: vec![(beam, Shape::Opo(object))],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::PATH;
    use curva_kernel::Curve;

    #[test]
    fn a_beam_runs_along_the_picked_line() {
        let mut doc = Document::default();
        run(&mut doc, &["beam", "0,0", "3000,0"]);
        let beam = doc.state().objects[0].id;
        let line = doc.add(Curve::Line {
            start: [0.0, 3000.0, 0.0],
            end: [4000.0, 3000.0, 0.0],
        });
        let mut processor = Processor::default();
        processor.submit(&mut doc, "beamsetpath");
        doc.select(&[beam]);
        processor.submit(&mut doc, "");
        doc.select(&[line]);
        processor.submit(&mut doc, "");
        assert_eq!(
            doc.opo_object(beam).expect("a beam").inputs[PATH],
            vec![[0.0, 3000.0, 0.0], [4000.0, 3000.0, 0.0]]
        );
    }
}
