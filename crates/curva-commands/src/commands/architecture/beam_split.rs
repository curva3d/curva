//! `BeamSplit` (after `WallSplit`): pick a straight beam, then a point on it, and the beam becomes
//! two beams that meet at that point, with the same settings on both. A point at the beam's end,
//! or off the beam, is refused with the reason. It is one undo step.

use crate::Message;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_architecture::members::BEAM_TYPE;
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

/// The recipe.
#[derive(Default)]
pub struct BeamSplit;

impl Recipe for BeamSplit {
    const NAME: &'static str = "beamsplit";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.beamsplit.beam").one(),
            StepDef::point("prompt.beamsplit.point"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&beam) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let Some(at) = point(cx, 1) else {
            return Ok(Made::default());
        };
        let Some(object) = cx.doc.opo_object(beam) else {
            return Err(Message::new("error.beamsplit.not_beam"));
        };
        if object.opo_type != BEAM_TYPE {
            return Err(Message::new("error.beamsplit.not_beam"));
        }
        let path: Vec<Point> = object.inputs.get(PATH).cloned().unwrap_or_default();
        let [a, b] = match path.as_slice() {
            [a, b] => [*a, *b],
            _ => return Err(Message::new("error.beamsplit.straight")),
        };
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        if len2 <= 0.0 {
            return Err(Message::new("error.beamsplit.straight"));
        }
        // Where the point lies along the beam, from 0 at its start to 1 at its end.
        let t = ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / len2;
        let on = [a[0] + t * dx, a[1] + t * dy, a[2] + t * (b[2] - a[2])];
        let unit = cx.doc.state().unit.millimetres();
        if (at[0] - on[0]).hypot(at[1] - on[1]) > 1.0 / unit {
            return Err(Message::new("error.beamsplit.off_beam"));
        }
        if t <= 1e-9 || t >= 1.0 - 1e-9 {
            return Err(Message::new("error.beamsplit.end"));
        }
        let mut near: OpoObject = object.clone();
        near.inputs.insert(PATH.to_owned(), vec![a, on]);
        near.built = None;
        // The far half is a new beam with the same settings and level.
        let mut far: OpoObject = object.clone();
        far.inputs.insert(PATH.to_owned(), vec![on, b]);
        far.built = None;
        Ok(Made {
            replace: vec![(beam, Shape::Opo(near))],
            derived: vec![Derived {
                shape: Shape::Opo(far),
                from: beam,
                history: None,
            }],
            message: Some(Message::new("done.beamsplit")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use crate::commands::run;
    use curva_architecture::members::BEAM_TYPE;
    use curva_document::Document;
    use curva_document::opo::PATH;

    #[test]
    fn a_beam_splits_into_two_that_meet_at_the_point() {
        let mut doc = Document::default();
        run(&mut doc, &["beam", "0,0", "3000,0"]);
        let beam = doc.state().objects[0].id;
        let mut processor = Processor::default();
        processor.submit(&mut doc, "beamsplit");
        doc.select(&[beam]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "1000,0");
        let paths: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == BEAM_TYPE)
            .map(|o| o.inputs[PATH].clone())
            .collect();
        assert_eq!(paths.len(), 2, "{paths:?}");
        assert!(paths.contains(&vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]));
        assert!(paths.contains(&vec![[1000.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]));
    }
}
