//! `BeamSetPoint`: pick a beam, then a point, and the end of the beam nearer that point, in plan,
//! moves to it. The other end stays where it is, and the moved end keeps its height. A point that
//! would leave the beam with no length is refused with the reason.

use crate::Message;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::members::BEAM_TYPE;
use curva_document::Shape;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// The recipe.
#[derive(Default)]
pub struct BeamSetPoint;

impl Recipe for BeamSetPoint {
    const NAME: &'static str = "beamsetpoint";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.beamsetpoint.beam").one(),
            StepDef::point("prompt.beamsetpoint.point"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&beam) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let Some(at) = point(cx, 1) else {
            return Ok(Made::default());
        };
        let Some(mut object) = cx.doc.opo_object(beam).cloned() else {
            return Err(Message::new("error.beamsetpoint.not_beam"));
        };
        if object.opo_type != BEAM_TYPE {
            return Err(Message::new("error.beamsetpoint.not_beam"));
        }
        let path: Vec<Point> = object.inputs.get(PATH).cloned().unwrap_or_default();
        let [start, end] = match path.as_slice() {
            [a, b] => [*a, *b],
            _ => return Err(Message::new("error.beamsetpoint.straight")),
        };
        let plan = |p: Point| (p[0] - at[0]).hypot(p[1] - at[1]);
        // The nearer end moves; the other stays where it is.
        let moved = if plan(start) <= plan(end) {
            [[at[0], at[1], start[2]], end]
        } else {
            [start, [at[0], at[1], end[2]]]
        };
        if curva_kernel::gap(moved[0], moved[1]) <= 1e-9 {
            return Err(Message::new("error.beamsetpoint.short"));
        }
        object.inputs.insert(PATH.to_owned(), moved.to_vec());
        Ok(Made {
            replace: vec![(beam, Shape::Opo(object))],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::members::BEAM_TYPE;
    use curva_document::Document;
    use curva_document::opo::PATH;

    #[test]
    fn the_nearer_end_moves_to_the_point_and_the_other_stays() {
        let mut doc = Document::default();
        run(&mut doc, &["beam", "0,0", "3000,0"]);
        let beam = doc.state().objects[0].id;
        doc.select(&[beam]);
        run(&mut doc, &["beamsetpoint", "500,0"]);
        let object = doc.opo_object(beam).expect("a beam");
        assert_eq!(object.opo_type, BEAM_TYPE);
        assert_eq!(
            object.inputs[PATH],
            vec![[500.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]
        );
    }
}
