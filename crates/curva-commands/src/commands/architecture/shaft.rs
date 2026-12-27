//! `Shaft`: a closed curve made a shaft, from `Base` to `Top`, which cuts every slab it reaches
//! (lifts, stairs, risers). The shaft is a new curve on the picked outline's place, marked with
//! its span; the slabs' holes follow it. `Top` left at or below `Base` is the top face of the
//! highest slab under the outline.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::shafts::format_span;

const BASE: &str = "Base";
const TOP: &str = "Top";

/// The recipe.
#[derive(Default)]
pub struct Shaft;

impl Recipe for Shaft {
    const NAME: &'static str = "shaft";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(BASE, 0.0, true),
        OptionDef::distance(TOP, 0.0, true),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.shaft.curve").curves()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let unit = cx.doc.state().unit.millimetres();
        let to_metres = unit / 1000.0;
        let base = cx.number(BASE) * to_metres;
        let typed_top = cx.number(TOP) * to_metres;
        let mut add = Vec::new();
        let mut edits = Vec::new();
        for &id in objects(cx, 0) {
            let Some(curve) = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.curve())
            else {
                return Err(Message::new("error.shaft.not_a_curve"));
            };
            let closed = matches!(curve.is_closed(), Ok(true));
            if !closed {
                return Err(Message::new("error.shaft.not_closed"));
            }
            let top = if cx.typed(TOP) {
                if typed_top <= base {
                    return Err(Message::new("error.shaft.top_below_base"));
                }
                typed_top
            } else {
                let outline = curve.control_points().unwrap_or_default();
                cx.doc
                    .top_of_slabs_under(&outline)
                    .ok_or_else(|| Message::new("error.shaft.no_slab"))?
            };
            add.push(Shape::Curve(curve.clone()));
            edits.push(Edit::UserTextNew(
                curva_document::shafts::SHAFT_KEY.to_owned(),
                format_span(base, top),
            ));
        }
        if cx.previewing {
            return Ok(Made::default());
        }
        Ok(Made {
            add,
            edits,
            message: Some(Message::new("done.shaft")),
            ..Made::default()
        })
    }
}
