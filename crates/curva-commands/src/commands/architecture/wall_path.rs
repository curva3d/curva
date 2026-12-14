//! `WallSetPath` (spec `docs/specs/opo-walls-and-doors.md` §3, after VisualARQ's): pick a wall,
//! then a line or polyline, and the wall follows the curve. Its path becomes the curve's straight
//! run, and the wall rebuilds from it as a grip move does.

use super::wall_shapes::straight_run;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::walls::WALL_TYPE;

/// The recipe.
#[derive(Default)]
pub struct WallSetPath;

impl Recipe for WallSetPath {
    const NAME: &'static str = "wallsetpath";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.wallsetpath.wall").one(),
            StepDef::objects("prompt.wallsetpath.curve").curves().one(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&wall) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let is_wall = cx
            .doc
            .opo_object(wall)
            .is_some_and(|object| object.opo_type == WALL_TYPE);
        if !is_wall {
            return Err(Message::new("error.wallsetpath.not_wall"));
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
            .ok_or_else(|| Message::new("error.wallsetpath.straight"))?;
        Ok(Made {
            edits: vec![Edit::WallPath(wall, run)],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::{OpoObject, PATH};
    use curva_kernel::Curve;

    fn wall_path(doc: &Document, wall: u64) -> Vec<[f64; 3]> {
        doc.opo_object(wall)
            .and_then(|o| o.inputs.get(PATH).cloned())
            .expect("a path")
    }

    #[test]
    fn a_wall_follows_the_picked_line() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let line = doc.add(Curve::Line {
            start: [0.0, 3000.0, 0.0],
            end: [4000.0, 3000.0, 0.0],
        });
        // The wall, then the line, then Enter.
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsetpath");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        doc.select(&[line]);
        processor.submit(&mut doc, "");
        assert_eq!(
            wall_path(&doc, wall),
            vec![[0.0, 3000.0, 0.0], [4000.0, 3000.0, 0.0]]
        );
    }

    #[test]
    fn a_curved_curve_leaves_the_wall_as_it_was() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let arc = doc.add(Curve::circle([0.0, -9000.0, 0.0], 1000.0).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallsetpath");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        doc.select(&[arc]);
        processor.submit(&mut doc, "");
        assert_eq!(
            wall_path(&doc, wall),
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]
        );
    }
}
