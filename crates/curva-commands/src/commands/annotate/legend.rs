//! The Legend command: a text object listing each wall, door and window type in the model with its
//! mark, count and main sizes. It is marked so the document refreshes it with the model, and its
//! sketches are drawn beside it.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::point;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::legend::{self, LEGEND_KEY};

/// The Legend recipe: one step, a point where the legend's text goes.
pub(crate) struct Legend;

impl Recipe for Legend {
    const NAME: &'static str = "legend";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.legend.place")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let Some(at) = point(cx, 0) else {
            return Ok(Made::default());
        };
        let [x, y] = cx.plane();
        let height = usual_height(cx.doc);
        let content = legend::rows_text(&legend::rows(cx.doc, None));
        let mut made = Made::default();
        made.add.push(Shape::Annotation(Annotation::Text(Text {
            content,
            origin: at,
            x,
            y,
            height,
            font: None,
            align: TextAlign::Left,
            style: cx.doc.current_annotation_style(),
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
        })));
        made.edits.push(Edit::UserText(vec![(
            0,
            vec![(LEGEND_KEY.to_owned(), "1".to_owned())],
        )]));
        Ok(made)
    }
}
