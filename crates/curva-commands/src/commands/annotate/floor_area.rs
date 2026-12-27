//! The FloorArea command: the gross outline of each building on the current level, drawn as a closed
//! curve. It is measured to the outer face, the centre line or the inner face of its walls, and a
//! gap in the walls is named by its place.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use crate::commands::annotate::text::usual_height;
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::floor_area::{Measure, all_footprints, free_ends, gap_message, measure_outline, wall_outlines};
use curva_document::rooms::level_walls;
use curva_kernel::Curve;

const MEASURE: &str = "Measure";
const OUTER: &str = "OuterFace";
const CENTER: &str = "Center";
const INNER: &str = "Inner";
const MEASURE_WORDS: [&str; 3] = [OUTER, CENTER, INNER];

/// The FloorArea recipe: Enter runs it with the chosen measure.
pub(crate) struct FloorArea;

impl Recipe for FloorArea {
    const NAME: &'static str = "floorarea";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(MEASURE, OUTER)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::accepting_options("prompt.floorarea.options")]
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
        let level = cx.doc.state().levels.current().map(|l| l.id);
        let lines = level_walls(cx.doc, level);
        let outlines = wall_outlines(&lines).map_err(gap)?;
        let buildings = all_footprints(&outlines, &[], cx.doc.state().unit.millimetres())
            .map_err(|e| Message::with("error.floorarea.gap", vec![e]))?;
        if buildings.is_empty() {
            let ends = free_ends(&lines);
            if !ends.is_empty() {
                return Err(gap(gap_message(&ends)));
            }
        }
        let mut made = Made::default();
        for building in buildings {
            let outline = measure_outline(&outlines, &building.outline, measure)
                .map_err(|e| Message::with("error.floorarea.gap", vec![e]))?;
            let n = outline.len().max(1) as f64;
            let centre = [
                outline.iter().map(|p| p[0]).sum::<f64>() / n,
                outline.iter().map(|p| p[1]).sum::<f64>() / n,
                0.0,
            ];
            let square_metres = curva_document::floor_area::square_metres(&outline, cx.doc.state().unit.millimetres());
            let [x, y] = cx.plane();
            made.add.push(Shape::Annotation(Annotation::Text(Text {
                content: format!("{square_metres:.2} m²"),
                origin: centre,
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
