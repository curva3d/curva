//! `SectionLine`, as VisualARQ's `vaSection`: a straight line on the Sections layer, with a
//! viewing side, a depth and a reference, and an arrow at each end that shows the way the section
//! looks (spec `docs/specs/section-line.md`).
//!
//! The line is an ordinary curve. Its settings are user text, so they round-trip through `.3dm`
//! and `.curva` with no new format: the side the viewer is on, the depth in millimetres and the
//! reference. Its arrows are two short polylines, one at each end.

use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value, point_run};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point, unit};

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

        let mut add = vec![Shape::Curve(line)];
        add.extend(arrows(&run, viewer).into_iter().map(Shape::Curve));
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

/// Two short arrows, one at each end of the line, pointing to the side the viewer is on. Each is
/// a V of two strokes whose tip stands off the line.
fn arrows(points: &[Point], viewer: i32) -> Vec<Curve> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let length: f64 = points
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    let Some(along) = unit([last[0] - first[0], last[1] - first[1], 0.0]) else {
        return Vec::new();
    };
    // The normal towards the viewer, in the plane of the line.
    let sign = f64::from(viewer);
    let normal = [-along[1] * sign, along[0] * sign, 0.0];
    let size = (length * 0.05).max(1e-6);
    let mut out = Vec::new();
    for (end, direction) in [(first, along), (last, [-along[0], -along[1], 0.0])] {
        let tip = [end[0] + normal[0] * size, end[1] + normal[1] * size, 0.0];
        let back = [
            tip[0] - direction[0] * size,
            tip[1] - direction[1] * size,
            0.0,
        ];
        let wing_a = [
            back[0] + normal[1] * size * 0.5,
            back[1] - normal[0] * size * 0.5,
            0.0,
        ];
        let wing_b = [
            back[0] - normal[1] * size * 0.5,
            back[1] + normal[0] * size * 0.5,
            0.0,
        ];
        if let Ok(arrow) = Curve::polyline(vec![wing_a, tip, wing_b], false) {
            out.push(arrow);
        }
    }
    out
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

/// The two texts a section line's mark shows: its reference above, and the sheet number its view is on below
/// (`None` while the section is on no sheet). Read each time, so it follows renumbering, a detail moved to
/// another sheet and a deleted detail.
#[must_use]
pub fn mark_texts(doc: &Document, line: u64) -> Option<(String, Option<String>)> {
    let object = doc.state().objects.iter().find(|o| o.id == line)?;
    let reference = object.user_text.get(REFERENCE_KEY)?.clone();
    Some((reference, doc.section_sheet_number(line)))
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
    fn a_section_line_is_a_polyline_on_the_sections_layer_with_two_arrows() {
        let mut doc = Document::default();
        run(&mut doc, &["sectionline", "0,0", "10,0", "", "5,5", "", ""]);
        assert_eq!(doc.state().objects.len(), 3);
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

#[cfg(test)]
mod mark_text_tests {
    use super::{REFERENCE_KEY, mark_texts};
    use curva_document::layouts::paper_size;
    use curva_document::{Document, SavedView, Shape};
    use curva_kernel::Curve;

    fn view(doc: &mut Document, name: &str) -> u64 {
        doc.save_view(SavedView {
            id: 0,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 5.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: Some(0.02),
            look: None,
            display: None,
        });
        doc.saved_view(name).unwrap().id
    }

    #[test]
    fn a_section_mark_shows_its_reference_and_the_sheet_number_of_its_view_and_follows_renumbering()
    {
        let mut doc = Document::default();
        let v = view(&mut doc, "Section S1");
        let sheet = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_layout_text(sheet, "Number", "A-301");
        doc.set_space(Some(sheet));
        let frame = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap(),
        ));
        doc.set_space(None);
        doc.place_view_on_layout(v, sheet, frame).unwrap();
        let line = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap(),
        ));
        doc.set_user_text(&[line], REFERENCE_KEY, "S1");
        assert_eq!(mark_texts(&doc, line), Some(("S1".to_owned(), None)));
        doc.set_section_view(line, Some(v));
        assert_eq!(
            mark_texts(&doc, line),
            Some(("S1".to_owned(), Some("A-301".to_owned())))
        );
        doc.set_layout_text(sheet, "Number", "A-302");
        assert_eq!(
            mark_texts(&doc, line),
            Some(("S1".to_owned(), Some("A-302".to_owned())))
        );
    }
}
