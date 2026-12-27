//! `StairFlip`: swaps which way the stairs picked go up and down, as the stair's own walking direction does: its path is
//! reversed, and an L's turn flips to keep its hand. A spiral keeps its direction, and is left out.

use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::stairs;

/// The recipe.
#[derive(Default)]
pub struct StairFlip;

impl Recipe for StairFlip {
    const NAME: &'static str = "stairflip";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.stairflip.stairs")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(picked)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let flips: Vec<u64> = picked
            .iter()
            .copied()
            .filter(|id| {
                cx.doc
                    .opo_object(*id)
                    .is_some_and(|o| stairs::is_stair(&o.opo_type) && o.opo_type != stairs::SPIRAL)
            })
            .collect();
        let mut made = Made::default();
        if flips.is_empty() {
            return Ok(made);
        }
        made.edits
            .extend(flips.iter().map(|&id| Edit::StairFlip(id)));
        made.message = Some(Message::with(
            "done.stairflip",
            vec![flips.len().to_string()],
        ));
        Ok(made)
    }
}
