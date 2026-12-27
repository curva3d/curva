//! `ExtractSolids`, as VisualARQ's vaExtractSolids: the solids a wall keeps, added or cut, come back
//! out as objects of their own, where they are, and the wall is built without them (spec
//! `docs/specs/architecture-solids.md`).

use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::walls::WALL_TYPE;
use curva_document::{LoftInput, Recipe as Memory, Shape};

/// The recipe.
#[derive(Default)]
pub struct ExtractSolids;

impl Recipe for ExtractSolids {
    const NAME: &'static str = "extractsolids";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.extractsolids.walls")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(walls)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let mut made = Made::default();
        let (mut taken, mut changed) = (0_usize, 0_usize);
        for &wall in walls {
            if !cx
                .doc
                .opo_object(wall)
                .is_some_and(|o| o.opo_type == WALL_TYPE)
            {
                continue;
            }
            let Some(record) = cx.doc.recipe_of(wall).filter(Memory::is_solids) else {
                continue;
            };
            let mut left = Vec::new();
            for input in record.inputs() {
                match input {
                    LoftInput::Solid { body, .. } => {
                        made.add.push(Shape::Body(body.clone()));
                        taken += 1;
                    }
                    other => left.push(other.clone()),
                }
            }
            made.edits
                .push(Edit::WallSolids(wall, Memory::solids(left)));
            changed += 1;
        }
        made.message = Some(Message::with(
            "done.extractsolids",
            vec![taken.to_string(), changed.to_string()],
        ));
        Ok(made)
    }
}
