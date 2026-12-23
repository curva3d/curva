//! The `SetLevel` command: puts several walls and slabs on a level at once.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;

/// `SetLevel`: asks for walls and slabs, then for a level by its name, and puts them all on it. A
/// door has no level of its own: it stands in its wall, so it is left out.
#[derive(Default)]
pub struct SetLevel;

impl Recipe for SetLevel {
    const NAME: &'static str = "SetLevel";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.setlevel.objects").at_least(1),
            StepDef::text("prompt.setlevel.name"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let typed = match cx.values.get(1) {
            Some(Value::Text(name)) => name.trim().to_owned(),
            _ => String::new(),
        };
        let level = cx
            .doc
            .state()
            .levels
            .highest_first()
            .into_iter()
            .find(|level| level.name.eq_ignore_ascii_case(&typed))
            .map(|level| level.id);
        let Some(level) = level else {
            return Err(Message::with("error.setlevel.no_level", vec![typed]));
        };
        let targets: Vec<u64> = objects(cx, 0)
            .iter()
            .copied()
            .filter(|&id| {
                cx.doc
                    .opo_object(id)
                    .is_some_and(|o| o.opo_type == WALL_TYPE || o.opo_type == SLAB_TYPE)
            })
            .collect();
        if targets.is_empty() {
            return Err(Message::new("error.setlevel.nothing"));
        }
        Ok(Made {
            message: Some(Message::with(
                "done.setlevel",
                vec![targets.len().to_string()],
            )),
            edits: vec![Edit::PutOnLevel(targets, level)],
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::opo::{Host, OpoObject, PATH};
    use curva_document::{Document, Unit};

    #[test]
    fn a_wall_with_its_door_goes_up_one_level_and_undo_brings_both_back() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let ground = doc.add_level("Ground", 0.0).expect("ground");
        let first = doc.add_level("First", 3.0).expect("first");
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]),
        );
        doc.put_on_level(wall, Some(ground));
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 2.0)));
        doc.refresh_history();
        let heights = doc.opo_object(wall).expect("wall").values.clone();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "setlevel");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "First");
        doc.refresh_history();
        let moved = doc.opo_object(wall).expect("wall");
        assert_eq!(moved.level.map(|l| l.id), Some(first));
        assert!((moved.inputs[PATH][0][2] - 3.0).abs() < 1e-9);
        assert_eq!(moved.values, heights, "the heights stay");
        let host = doc.opo_object(door).expect("door").host.expect("hosted");
        assert_eq!((host.wall, host.distance), (wall, 2.0));
        assert!(doc.undo());
        doc.refresh_history();
        let back = doc.opo_object(wall).expect("wall");
        assert_eq!(back.level.map(|l| l.id), Some(ground));
        assert!(back.inputs[PATH][0][2].abs() < 1e-9);
        let host = doc.opo_object(door).expect("door").host.expect("hosted");
        assert_eq!((host.wall, host.distance), (wall, 2.0));
    }
}
