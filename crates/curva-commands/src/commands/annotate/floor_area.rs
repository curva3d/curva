//! The FloorArea command: the gross outline of each building on the current level, drawn as a closed
//! curve with its area written inside. Without a pick every building counts; a picked point takes the
//! building whose outline holds it. Up to three courtyards may be given by a point each, which are
//! taken out of their building. A gap in the walls is named by its place.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::floor_area::{
    Measure, all_footprints, footprint_at, free_ends, gap_message, interior_point, measure_outline,
    square_metres, wall_outlines,
};
use curva_document::rooms::level_walls;
use curva_kernel::Curve;

const MEASURE: &str = "Measure";
const OUTER: &str = "OuterFace";
const CENTER: &str = "Center";
const INNER: &str = "Inner";
const MEASURE_WORDS: [&str; 3] = [OUTER, CENTER, INNER];

/// The FloorArea recipe: an optional pick, then up to three courtyards, then Enter runs it.
pub(crate) struct FloorArea;

impl Recipe for FloorArea {
    const NAME: &'static str = "floorarea";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(MEASURE, OUTER)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // Courtyards come first, one optional point at a time until Enter. Each answer, and the Enter
        // that ends the run (an Empty answer), has its own step; after that the optional pick, then the
        // options.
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
        let gap = |text: String| Message::with("error.floorarea.gap", vec![text]);
        let mm = cx.doc.state().unit.millimetres();
        let level = cx.doc.state().levels.current().map(|l| l.id);
        let lines = level_walls(cx.doc, level);
        let outlines = wall_outlines(&lines).map_err(gap)?;
        let empty = cx.values.iter().position(|v| *v == Value::Empty);
        let courtyards: Vec<_> = cx.values[..empty.unwrap_or(cx.values.len())]
            .iter()
            .filter_map(Value::point)
            .collect();
        let pick = empty.and_then(|i| cx.values.get(i + 1)).and_then(Value::point);
        let buildings = match pick {
            Some(at) => match footprint_at(&outlines, at, &courtyards, mm) {
                Ok(found) => vec![found],
                Err(e) => return Err(gap(e)),
            },
            None => all_footprints(&outlines, &courtyards, mm).map_err(gap)?,
        };
        if buildings.is_empty() {
            let ends = free_ends(&lines);
            if !ends.is_empty() {
                return Err(gap(gap_message(&ends)));
            }
        }
        let mut made = Made::default();
        let [x, y] = cx.plane();
        for building in buildings {
            let outline = measure_outline(&outlines, &building.outline, measure)
                .map_err(|e| Message::with("error.floorarea.gap", vec![e]))?;
            let area = square_metres(&outline, mm);
            let origin = interior_point(&outline).unwrap_or([0.0, 0.0, 0.0]);
            made.add.push(Shape::Annotation(Annotation::Text(Text {
                content: format!("{area:.2} m²"),
                origin,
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
            if let Ok(curve) = Curve::polyline(outline, true) {
                made.add.push(Shape::Curve(curve));
            }
        }
        Ok(made)
    }
}
