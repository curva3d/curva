//! `SubtractSolids`, as VisualARQ's vaSubtractSolids: solids picked are cut from the walls picked,
//! which keep them and are built without them (spec `docs/specs/architecture-solids.md`). The
//! solids leave the model as objects of their own; `ExtractSolids` takes them back out where they are.

use super::solid_plan::{NOT_TOUCHING, refuse_locked, touching};
use crate::Message;
use crate::commands::bodies_of;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::walls::WALL_TYPE;
use curva_document::{LoftInput, Recipe as Memory, SolidRole};

/// The recipe.
#[derive(Default)]
pub struct SubtractSolids;

impl Recipe for SubtractSolids {
    const NAME: &'static str = "subtractsolids";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.subtractsolids.walls")];
        if !cx.values.is_empty() {
            steps.push(StepDef::objects("prompt.subtractsolids.solids").bodies());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(walls)), Some(Value::Objects(solids))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let walls: Vec<u64> = walls
            .iter()
            .copied()
            .filter(|id| {
                cx.doc
                    .opo_object(*id)
                    .is_some_and(|o| o.opo_type == WALL_TYPE)
            })
            .collect();
        let bodies = bodies_of(cx.doc, solids);
        let mut made = Made::default();
        if walls.is_empty() || bodies.is_empty() {
            return Ok(made);
        }
        refuse_locked(cx.doc, &walls)?;
        refuse_locked(cx.doc, solids)?;
        // Each solid is cut from the picked walls it touches; one that touches none refuses the pick.
        let plan = touching(cx.doc, &walls, &bodies, NOT_TOUCHING)?;
        for (wall, taken) in &plan {
            let mut inputs: Vec<LoftInput> = cx
                .doc
                .recipe_of(*wall)
                .filter(Memory::is_solids)
                .map(|record| record.inputs().to_vec())
                .unwrap_or_default();
            inputs.extend(taken.iter().map(|&k| LoftInput::Solid {
                role: SolidRole::Cut,
                body: bodies[k].1.clone(),
            }));
            made.edits
                .push(Edit::WallSolids(*wall, Memory::solids(inputs)));
        }
        made.remove.extend(bodies.iter().map(|(id, _)| *id));
        made.message = Some(Message::with(
            "done.subtractsolids",
            vec![bodies.len().to_string(), plan.len().to_string()],
        ));
        Ok(made)
    }
}
