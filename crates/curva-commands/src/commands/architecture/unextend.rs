//! `Unextend` (spec `docs/specs/columns`): the picked columns lose the extension their cover grows
//! past the section into its slab, so each is cut at its section again. `All` takes every
//! extension of the picked objects, as the walls' Unextend does on its branch; a column has one
//! extension, so both do the same here. One undo step.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::members::COLUMN_TYPE;
use curva_document::Shape;
use curva_document::opo::Cover;

const ALL: &str = "All";

/// `Unextend`: the picked columns' covers lose their extension.
#[derive(Default)]
pub struct Unextend;

impl Recipe for Unextend {
    const NAME: &'static str = "unextend";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(ALL, true)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.unextend.columns")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let mut replace = Vec::new();
        for &id in objects(cx, 0) {
            let Some(original) = cx.doc.opo_object(id) else {
                continue;
            };
            let Some(cover) = original.cover.clone() else {
                continue;
            };
            if original.opo_type != COLUMN_TYPE || cover.extension == 0.0 {
                continue;
            }
            let mut column = original.clone();
            column.cover = Some(Cover {
                extension: 0.0,
                ..cover
            });
            replace.push((id, Shape::Opo(column)));
        }
        if replace.is_empty() {
            return Err(Message::new("error.unextend.nocover"));
        }
        Ok(Made {
            replace,
            message: Some(Message::new("done.unextend")),
            ..Made::default()
        })
    }
}
