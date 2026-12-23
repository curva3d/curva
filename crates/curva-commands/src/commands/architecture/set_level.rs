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
