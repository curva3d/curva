//! The Legend command: an anchor at the picked point, marked so the document lays the legend out
//! there from the model (its rows, its sketches and their hatches), and kept up to date with it.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::point;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::legend::{LEGEND_KEY, LEGEND_SCALE_KEY};

const SCALE: &str = "Scale";
const AUTO: &str = "Auto";
const SCALE_WORDS: [&str; 5] = [AUTO, "1:10", "1:20", "1:50", "1:100"];

/// The Legend recipe: one step, a point where the legend goes.
pub(crate) struct Legend;

impl Recipe for Legend {
    const NAME: &'static str = "legend";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(SCALE, AUTO)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.legend.place")]
    }

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == SCALE).then(|| SCALE_WORDS.map(str::to_owned).to_vec())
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
        let mut made = Made::default();
        made.add.push(Shape::Annotation(Annotation::Text(Text {
            content: String::new(),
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
            vec![
                (LEGEND_KEY.to_owned(), "1".to_owned()),
                (LEGEND_SCALE_KEY.to_owned(), cx.name(SCALE)),
            ],
        )]));
        Ok(made)
    }
}
