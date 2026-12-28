//! ColumnExtend and UnextendColumns: a column lengthened at its top or its bottom by a length
//! typed in the model's unit, and every column's extension taken off in one step.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::opo::{ColumnEnd, with_column_extension, without_column_extensions};

const END: &str = "End";
const TOP: &str = "Top";
const BOTTOM: &str = "Bottom";

const EXTEND_OPTIONS: &[OptionDef] = &[OptionDef::name(END, TOP)];

/// The recipe for `ColumnExtend`: pick a column, then type the length it is extended by.
#[derive(Default)]
pub struct ColumnExtend;

impl Recipe for ColumnExtend {
    const NAME: &'static str = "columnextend";
    const OPTIONS: &'static [OptionDef] = EXTEND_OPTIONS;

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == END).then(|| vec![TOP.to_owned(), BOTTOM.to_owned()])
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.columnextend.pick").one(),
            StepDef::number("prompt.columnextend.length"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let Some(&id) = ids.first() else {
            return Ok(Made::default());
        };
        let Some(typed) = cx.values.iter().find_map(Value::number) else {
            return Ok(Made::default());
        };
        let end = if cx.name(END) == BOTTOM {
            ColumnEnd::Bottom
        } else {
            ColumnEnd::Top
        };
        // The length is typed in the model's unit; the document keeps extensions in metres.
        let metres = typed * cx.doc.state().unit.millimetres() / 1000.0;
        let Some(object) = cx.doc.opo_object(id) else {
            return Ok(Made::default());
        };
        let Some(changed) = with_column_extension(object, end, metres) else {
            return Err(Message::new("error.columnextend.notcolumn"));
        };
        Ok(Made {
            replace: vec![(id, Shape::Opo(changed))],
            ..Made::default()
        })
    }
}

/// The recipe for `UnextendColumns`: takes the extension off every column's ends at once.
#[derive(Default)]
pub struct UnextendColumns;

impl Recipe for UnextendColumns {
    const NAME: &'static str = "unextendcolumns";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        Vec::new()
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let replace =
            cx.doc
                .state()
                .objects
                .iter()
                .filter_map(|object| match &object.shape {
                    Shape::Opo(opo) => without_column_extensions(opo)
                        .map(|changed| (object.id, Shape::Opo(changed))),
                    _ => None,
                })
                .collect();
        Ok(Made {
            replace,
            ..Made::default()
        })
    }
}
