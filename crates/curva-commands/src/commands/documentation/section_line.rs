//! `SectionLine`, as VisualARQ's `vaSection`: a straight line on the Sections layer, with a
//! viewing side, a depth and a reference (spec `docs/specs/section-line.md`). Its marks are
//! drawn from the line each time and are not objects.
//!
//! The line is an ordinary curve. Its settings are user text, so they round-trip through `.3dm`
//! and `.curva` with no new format: the side the viewer is on, the depth in millimetres and the
//! reference.

use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value, point_run};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

/// The layer the section lines go on, as VisualARQ names it.
pub const LAYER: &str = "Sections";
/// The user-text key for the side the viewer is on: "+1" or "-1".
pub const VIEWER_KEY: &str = "curva.va.section.viewer";
/// The user-text key for the depth the section sees, in millimetres.
pub const DEPTH_KEY: &str = "curva.va.section.depth";
/// The user-text key for the reference, such as S1.
pub const REFERENCE_KEY: &str = "curva.va.section.reference";
/// The depth a new section sees, in millimetres. Not yet tested in VisualARQ 3.2 (to confirm).
pub const DEPTH_DEFAULT_MM: f64 = 10_000.0;
/// The reference prefix; the suggestion is the next free number after the existing ones.
const REFERENCE_PREFIX: &str = "S";

/// The recipe.
#[derive(Default)]
pub struct SectionLine;

impl Recipe for SectionLine {
    const NAME: &'static str = "sectionline";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::undo()];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        const START: &str = "prompt.sectionline.start";
        const NEXT: &str = "prompt.sectionline.next";
        // Until Enter ends the run of points, the steps are the run's, as point_run makes them.
        let Some(end) = cx.values.iter().position(|v| matches!(v, Value::Empty)) else {
            return point_run(cx, START, NEXT, 2);
        };
        // The run's steps, one for each answer up to and including the Enter that ended it. The
        // Enter is optional only when two points came before it.
        let mut steps: Vec<StepDef> = (0..=end)
            .map(|i| {
                let step = StepDef::point(if i == 0 { START } else { NEXT });
                if i == end && end >= 2 {
                    step.optional()
                } else {
                    step
                }
            })
            .collect();
        // The viewing side, the depth and the reference follow the run.
        let unit_mm = cx.doc.state().unit.millimetres();
        steps.push(StepDef::point("prompt.sectionline.side"));
        steps.push(
            StepDef::number("prompt.sectionline.depth")
                .remembered("Depth", DEPTH_DEFAULT_MM / unit_mm),
        );
        // Enter takes the suggested reference, so the answer may be empty.
        steps.push(StepDef::text("prompt.sectionline.reference").optional());
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        // The run's points come first, up to the Enter that ends it; the answers after it are the
        // viewing side, the depth and the reference, in that order.
        let mut run = Vec::new();
        let mut rest = Vec::new();
        let mut ended = false;
        for value in cx.values {
            if ended {
                rest.push(value);
            } else {
                match value {
                    Value::Point(p) => run.push(*p),
                    Value::Empty => ended = true,
                    _ => {}
                }
            }
        }
        if run.len() < 2 {
            return Ok(Made::default());
        }
        let count = run.len();
        let line = Curve::polyline(run.clone(), false)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;

        let click = rest.first().and_then(|v| v.point());
        let viewer = side_of(&run, click);
        let unit_mm = cx.doc.state().unit.millimetres();
        let depth_mm = match rest.get(1) {
            Some(Value::Number(n)) => n * unit_mm,
            _ => DEPTH_DEFAULT_MM,
        };
        let reference = match rest.get(2) {
            Some(Value::Text(typed)) if !typed.trim().is_empty() => typed.trim().to_owned(),
            _ => suggested_reference(cx.doc),
        };

        let add = vec![Shape::Curve(line)];
        Ok(Made {
            add,
            edits: vec![
                Edit::LayerNew(LAYER.to_owned()),
                Edit::UserTextNew(VIEWER_KEY.to_owned(), format!("{viewer:+}")),
                Edit::UserTextNew(DEPTH_KEY.to_owned(), format!("{depth_mm}")),
                Edit::UserTextNew(REFERENCE_KEY.to_owned(), reference),
            ],
            message: Some(Message::with("done.sectionline", vec![count.to_string()])),
            ..Made::default()
        })
    }
}

/// The side the viewer is on, from the line's first segment: +1 for the left of its direction,
/// -1 for the right. Without a click, +1.
fn side_of(points: &[Point], click: Option<Point>) -> i32 {
    let (Some(a), Some(b), Some(c)) = (points.first(), points.get(1), click) else {
        return 1;
    };
    let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if cross < 0.0 { -1 } else { 1 }
}

/// The next free reference: S1 if none is used, else one more than the highest S-number used.
fn suggested_reference(doc: &Document) -> String {
    let highest = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| o.user_text.get(REFERENCE_KEY))
        .filter_map(|r| r.strip_prefix(REFERENCE_PREFIX)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("{REFERENCE_PREFIX}{}", highest + 1)
}

#[cfg(test)]
mod tests {
    use super::{DEPTH_KEY, LAYER, REFERENCE_KEY, VIEWER_KEY};
    use crate::commands::run;
    use curva_document::Document;

    /// The section line: the object that is the 10 m polyline, not one of its arrows.
    fn line_of(doc: &Document) -> &curva_document::Object {
        doc.state()
            .objects
            .iter()
            .find(|o| {
                o.curve()
                    .and_then(|c| c.length().ok())
                    .is_some_and(|l| l > 9.0)
            })
            .expect("a section line")
    }

    #[test]
    fn a_section_line_is_a_polyline_on_the_sections_layer() {
        let mut doc = Document::default();
        run(&mut doc, &["sectionline", "0,0", "10,0", "", "5,5", "", ""]);
        assert_eq!(doc.state().objects.len(), 1);
        let line = line_of(&doc);
        let layer = doc.layer_of(line.id).expect("on a layer");
        let name = doc
            .layers()
            .iter()
            .find(|l| l.id == layer)
            .map(|l| l.name.clone());
        assert_eq!(name.as_deref(), Some(LAYER));
    }

    #[test]
    fn the_viewing_side_follows_the_click() {
        let mut doc = Document::default();
        run(&mut doc, &["sectionline", "0,0", "10,0", "", "5,5", "", ""]);
        let viewer = line_of(&doc).user_text.get(VIEWER_KEY).cloned();
        assert_eq!(viewer.as_deref(), Some("+1"));

        let mut doc = Document::default();
        run(
            &mut doc,
            &["sectionline", "0,0", "10,0", "", "5,-5", "", ""],
        );
        let viewer = line_of(&doc).user_text.get(VIEWER_KEY).cloned();
        assert_eq!(viewer.as_deref(), Some("-1"));
    }

    #[test]
    fn the_reference_is_suggested_and_the_depth_is_kept() {
        let mut doc = Document::default();
        run(&mut doc, &["sectionline", "0,0", "10,0", "", "5,5", "", ""]);
        let line = line_of(&doc);
        assert_eq!(
            line.user_text.get(REFERENCE_KEY).map(String::as_str),
            Some("S1")
        );
        assert_eq!(
            line.user_text.get(DEPTH_KEY).map(String::as_str),
            Some("10000")
        );

        run(
            &mut doc,
            &["sectionline", "0,4", "10,4", "", "5,9", "", "A"],
        );
        let references: Vec<String> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.user_text.get(REFERENCE_KEY).cloned())
            .collect();
        assert!(references.contains(&"S1".to_owned()));
        assert!(references.contains(&"A".to_owned()));
    }

    #[test]
    fn a_section_line_needs_two_points() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["sectionline", "0,0", ""]);
        assert!(processor.is_running());
        assert!(doc.state().objects.is_empty());
    }
}
