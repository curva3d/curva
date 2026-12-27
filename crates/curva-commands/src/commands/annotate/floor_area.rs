//! The FloorArea command: the gross outline of each building on the current level, drawn as a closed
//! curve with its area written inside. Each outline keeps what it was made from, so a change to its
//! walls remakes it. Without a pick every building counts; a picked point takes the building holding
//! it. Courtyards are points inside their openings, given until Enter; a gap in the walls is named by
//! its place.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::floor_area::{self, Measure};
use curva_kernel::{Curve, Point};

const MEASURE: &str = "Measure";
const OUTER: &str = "OuterFace";
const CENTER: &str = "Center";
const INNER: &str = "Inner";
const MEASURE_WORDS: [&str; 3] = [OUTER, CENTER, INNER];

/// The FloorArea recipe: courtyard points until Enter, then the optional pick, then Enter runs it.
#[derive(Default)]
pub(crate) struct FloorArea;

impl Recipe for FloorArea {
    const NAME: &'static str = "floorarea";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(MEASURE, OUTER)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // Each courtyard answer, and the Enter that ends the run (an Empty answer), has its own step;
        // after that the optional pick, then the options.
        let empty = cx.values.iter().position(|v| *v == Value::Empty);
        let answered = empty.unwrap_or(cx.values.len());
        let mut steps: Vec<StepDef> = (0..=answered)
            .map(|_| StepDef::point("prompt.floorarea.courtyard").optional())
            .collect();
        if empty.is_some() {
            steps.push(StepDef::point("prompt.floorarea.pick").optional());
            steps.push(StepDef::accepting_options("prompt.floorarea.options"));
        }
        steps
    }

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == MEASURE).then(|| MEASURE_WORDS.map(str::to_owned).to_vec())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let measure = match cx.name(MEASURE).as_str() {
            CENTER => Measure::Centre,
            INNER => Measure::Inner,
            _ => Measure::Outer,
        };
        let empty = cx.values.iter().position(|v| *v == Value::Empty);
        let courtyards: Vec<Point> = cx.values[..empty.unwrap_or(cx.values.len())]
            .iter()
            .filter_map(Value::point)
            .collect();
        let pick = empty
            .and_then(|at| cx.values.get(at + 1))
            .and_then(Value::point);
        let level = cx.doc.state().levels.current().map(|l| l.id);
        let drafts = floor_area::drafts(cx.doc, level, measure, pick, &courtyards)
            .map_err(|e| Message::with("error.floorarea.gap", vec![e]))?;
        let [x, y] = cx.plane();
        let mut made = Made::default();
        let mut texts: Vec<(usize, Vec<(String, String)>)> = Vec::new();
        for draft in &drafts {
            let Ok(curve) = Curve::polyline(draft.outline.clone(), true) else {
                continue;
            };
            let outline = made.add.len();
            made.add.push(Shape::Curve(curve));
            let label = made.add.len();
            made.add.push(Shape::Annotation(Annotation::Text(Text {
                content: format!("{:.2} m²", draft.area),
                origin: draft.label_at,
                x,
                y,
                height: usual_height(cx.doc),
                font: None,
                align: TextAlign::Centre,
                style: cx.doc.current_annotation_style(),
                columns: Vec::new(),
                heading_rows: 0,
                total_rows: 0,
            })));
            texts.push((outline, draft.outline_text()));
            texts.push((label, draft.label_text()));
        }
        made.edits.push(Edit::UserText(texts));
        Ok(made)
    }
}
