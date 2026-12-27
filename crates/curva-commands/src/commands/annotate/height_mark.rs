//! `HeightMark`: a height mark at a picked point, its number written from the point in plan (the
//! floor below it) or in a section (its own height), relative to the ground floor or absolute.
//! The mark follows its source when the model changes (`curva_document::height_marks`).

use super::text::usual_height;
use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::annotation::Annotation;
use curva_document::height_marks::{MarkOptions, user_text};

const READING: &str = "Reading";
const NUMBER: &str = "Number";
const SYMBOL: &str = "Symbol";

/// The recipe.
#[derive(Default)]
pub struct HeightMark;

impl Recipe for HeightMark {
    const NAME: &'static str = "heightmark";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(READING, "Plan"),
        OptionDef::name(NUMBER, "Relative"),
        OptionDef::name(SYMBOL, "Filled"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let names: &[&str] = match option {
            READING => &["Plan", "Section"],
            NUMBER => &["Relative", "Absolute"],
            SYMBOL => &["Filled", "Open"],
            _ => return None,
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.heightmark.point").offering(&[READING, NUMBER, SYMBOL])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let Some(point) = cx.values.first().and_then(|value| value.point()) else {
            return Ok(Made::default());
        };
        let options = MarkOptions {
            plan: cx.name(READING) == "Plan",
            absolute: cx.name(NUMBER) == "Absolute",
            decimals: 2,
            filled: cx.name(SYMBOL) == "Filled",
            zero: None,
        };
        let height = usual_height(cx.doc);
        let Some(text) = cx.doc.height_mark_text(point, options, height) else {
            return Err(Message::new("error.heightmark.no_floor"));
        };
        Ok(Made {
            add: vec![Shape::Annotation(Annotation::Text(text))],
            edits: vec![Edit::UserText(vec![(0, user_text(point, options))])],
            message: Some(Message::new("done.heightmark")),
            ..Made::default()
        })
    }
}
