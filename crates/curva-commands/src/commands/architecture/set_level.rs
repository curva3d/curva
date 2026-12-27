//! The `SetLevel` command: puts several walls, slabs and plain objects on a level at once.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};

/// `SetLevel`: asks for objects, then for a level by its name, and puts those that can take one on
/// it. A door has no level of its own: it stands in its wall, so it is left out and named.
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
        let (targets, left): (Vec<u64>, Vec<u64>) = objects(cx, 0)
            .iter()
            .copied()
            .partition(|&id| cx.doc.can_take_level(id));
        if targets.is_empty() {
            return Err(Message::new("error.setlevel.nothing"));
        }
        let message = if left.is_empty() {
            Message::with("done.setlevel", vec![targets.len().to_string()])
        } else {
            let names: Vec<String> = left.iter().map(|&id| describe(cx, id)).collect();
            Message::with(
                "done.setlevel.left",
                vec![targets.len().to_string(), names.join(", ")],
            )
        };
        Ok(Made {
            message: Some(message),
            edits: vec![Edit::PutOnLevel(targets, level)],
            ..Made::default()
        })
    }
}

/// A short name for an object in a message: its OPO type, or its id.
fn describe(cx: &Context<'_>, id: u64) -> String {
    cx.doc
        .opo_object(id)
        .map_or_else(|| format!("object {id}"), |o| o.opo_type.clone())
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
