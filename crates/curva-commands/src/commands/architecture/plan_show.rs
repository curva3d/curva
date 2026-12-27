//! PlanShow: a column or beam switched on or off for showing in plan. Off keeps the member in the
//! model and in every other view; only its plan is not drawn.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::members::BEAM_TYPE;
use curva_document::Shape;
use curva_document::opo::COLUMN_TYPE;

const SHOW: &str = "Show";
const ON: &str = "On";
const OFF: &str = "Off";

const SHOW_OPTIONS: &[OptionDef] = &[OptionDef::name(SHOW, ON)];

/// The recipe for `PlanShow`: pick one member, then say whether it is shown in plan.
#[derive(Default)]
pub struct PlanShow;

impl Recipe for PlanShow {
    const NAME: &'static str = "planshow";
    const OPTIONS: &'static [OptionDef] = SHOW_OPTIONS;

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == SHOW).then(|| vec![ON.to_owned(), OFF.to_owned()])
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.planshow.pick").one()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let Some(&id) = ids.first() else {
            return Ok(Made::default());
        };
        let Some(object) = cx.doc.opo_object(id) else {
            return Ok(Made::default());
        };
        if object.opo_type != BEAM_TYPE && object.opo_type != COLUMN_TYPE {
            return Err(Message::new("error.planshow.notmember"));
        }
        let mut changed = object.clone();
        changed
            .values
            .insert("show_in_plan".into(), serde_json::json!(cx.name(SHOW) != OFF));
        Ok(Made {
            replace: vec![(id, Shape::Opo(changed))],
            ..Made::default()
        })
    }
}
