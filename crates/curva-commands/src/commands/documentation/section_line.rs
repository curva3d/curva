//! `SectionLine` (VisualARQ's `vaSection`; spec `docs/specs/visualarq-documentation.md` §2): click
//! the points of the cutting line (more than two make a jogged section), press Enter, click on the
//! side the viewer stands, and type the section's reference text. The line is an ordinary polyline
//! that keeps its settings as user text, which `.3dm` carries (`SECTION_*` keys). Options: `Depth`
//! (how far the section looks), `Reverse` (the viewer on the other side) and `Undo`.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value, point_run, run_points};
use curva_document::Shape;
use curva_kernel::{Curve, Point};

const DEPTH: &str = "Depth";
const REVERSE: &str = "Reverse";

/// What marks a polyline as a section line.
pub const SECTION_KIND: &str = ".curva.va.kind";
/// The text the section is called by on drawings.
pub const SECTION_REFERENCE: &str = ".curva.va.section.reference";
/// How far the section looks, in millimetres.
pub const SECTION_DEPTH: &str = ".curva.va.section.depth";
/// The side the viewer stands: `left` or `right` of the line's first side, going along it.
pub const SECTION_VIEWER: &str = ".curva.va.section.viewer";

/// The recipe.
#[derive(Default)]
pub struct SectionLine;

/// The side of the line's first segment that `viewer` stands on: `left` or `right` as seen from above.
fn side_of(points: &[Point], viewer: Point) -> &'static str {
    let (a, b) = (points[0], points[1]);
    let cross = (b[0] - a[0]) * (viewer[1] - a[1]) - (b[1] - a[1]) * (viewer[0] - a[0]);
    if cross >= 0.0 { "left" } else { "right" }
}

impl Recipe for SectionLine {
    const NAME: &'static str = "section_line";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(DEPTH, 5000.0, false),
        OptionDef::toggle(REVERSE, false),
        OptionDef::undo(),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let points = run_points(cx);
        let ended = cx.values.get(points.len()) == Some(&Value::Empty) && points.len() >= 2;
        if !ended {
            let mut steps = point_run(
                cx,
                "prompt.section_line.start",
                "prompt.section_line.next",
                2,
            );
            if let Some(last) = steps.last_mut() {
                *last = last.clone().offering(&[DEPTH, REVERSE, "Undo"]);
            }
            return steps;
        }
        let mut steps = point_run(
            cx,
            "prompt.section_line.start",
            "prompt.section_line.next",
            2,
        );
        steps.pop();
        // After the run's Enter: the side the viewer stands, then the reference text.
        let after = cx.values.len() - points.len() - 1;
        steps.push(StepDef::point("prompt.section_line.viewer"));
        if after >= 1 {
            steps.push(StepDef::text("prompt.section_line.reference").optional());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let points = run_points(cx);
        if points.len() < 2 {
            return Ok(Made::default());
        }
        let line = Curve::polyline(points.clone(), false)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        let mut made = Made {
            add: vec![Shape::Curve(line)],
            ..Made::default()
        };
        // The viewer's click is the first point after the run's Enter, and the reference the text.
        let rest = cx.values.get(points.len() + 1..).unwrap_or_default();
        let Some(viewer) = rest.first().and_then(Value::point) else {
            return Ok(made);
        };
        let mut side = side_of(&points, viewer);
        if cx.toggle(REVERSE) {
            side = if side == "left" { "right" } else { "left" };
        }
        let reference = rest
            .get(1)
            .and_then(Value::text)
            .unwrap_or_default()
            .to_owned();
        let mut text = vec![
            (SECTION_KIND.to_owned(), "section".to_owned()),
            (SECTION_DEPTH.to_owned(), format!("{}", cx.number(DEPTH))),
            (SECTION_VIEWER.to_owned(), side.to_owned()),
        ];
        if !reference.is_empty() {
            text.push((SECTION_REFERENCE.to_owned(), reference));
        }
        made.edits.push(crate::recipe::Edit::UserTextNew(text));
        made.message = Some(Message::new("done.section_line"));
        Ok(made)
    }
}

#[cfg(test)]
#[path = "section_line_tests.rs"]
mod tests;
