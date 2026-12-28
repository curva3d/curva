//! `ColumnFollow` and `ColumnUnfollow`: a column follows the underside of an object above it, as a
//! wall does. Its top is the lowest point of that underside under the column's foot, so nothing
//! pokes through; under a sloping underside the column stops at that lowest point and leaves a gap
//! under the rest of the slope, because OPO cuts a column's top square, not along a slope.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::members::COLUMN_TYPE;
use curva_document::Shape;

/// `ColumnFollow`: the columns follow the picked object's underside.
#[derive(Default)]
pub struct ColumnFollow;

impl Recipe for ColumnFollow {
    const NAME: &'static str = "ColumnFollow";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.columnfollow.columns").at_least(1),
            StepDef::objects("prompt.columnfollow.solid").one(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let columns = objects(cx, 0);
        let Some(&target) = objects(cx, 1).first() else {
            return Ok(Made::default());
        };
        if columns.is_empty() {
            return Ok(Made::default());
        }
        let mut replace = Vec::new();
        for &id in columns {
            let Some(column) = cx.doc.opo_object(id).filter(|o| o.opo_type == COLUMN_TYPE) else {
                return Err(Message::new("error.columnfollow.notcolumn"));
            };
            if column
                .inputs
                .get(curva_architecture::members::PATH)
                .is_none_or(|p| p.len() != 2)
            {
                return Err(Message::new("error.columnfollow.straight"));
            }
            let mut moved = column.clone();
            moved.follows = Some(target);
            replace.push((id, Shape::Opo(moved)));
        }
        Ok(Made {
            replace,
            message: Some(Message::new("done.columnfollow")),
            ..Made::default()
        })
    }
}

/// `ColumnUnfollow`: the columns stop following and keep the height they have.
#[derive(Default)]
pub struct ColumnUnfollow;

impl Recipe for ColumnUnfollow {
    const NAME: &'static str = "ColumnUnfollow";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.columnunfollow.columns").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut replace = Vec::new();
        for &id in objects(cx, 0) {
            let Some(column) = cx
                .doc
                .opo_object(id)
                .filter(|o| o.opo_type == COLUMN_TYPE && o.follows.is_some())
            else {
                continue;
            };
            let mut moved = column.clone();
            moved.follows = None;
            replace.push((id, Shape::Opo(moved)));
        }
        if replace.is_empty() {
            return Ok(Made::default());
        }
        Ok(Made {
            replace,
            message: Some(Message::new("done.columnunfollow")),
            ..Made::default()
        })
    }
}
