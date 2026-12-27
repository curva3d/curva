//! The FloorArea command: the gross outline of each building on the current level, drawn as a closed
//! curve with its area written inside. Without a pick every building counts; a picked point takes the
//! building whose outline holds it. Up to three courtyards may be given by a point each, which are
//! taken out of their building. A gap in the walls is named by its place.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::point;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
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
/// How many courtyards a first version takes: each is an optional point, and Enter skips the rest.
const COURTYARDS: usize = 3;

/// The FloorArea recipe: an optional pick, then up to three courtyards, then Enter runs it.
pub(crate) struct FloorArea;

impl Recipe for FloorArea {
    const NAME: &'static str = "floorarea";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(MEASURE, OUTER)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::point("prompt.floorarea.pick").optional()];
        for _ in 0..COURTYARDS {
            steps.push(StepDef::point("prompt.floorarea.courtyard").optional());
        }
        steps.push(StepDef::accepting_options("prompt.floorarea.options"));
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
        let courtyards: Vec<_> = (0..COURTYARDS).filter_map(|i| point(cx, i + 1)).collect();
        let buildings = match point(cx, 0) {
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
