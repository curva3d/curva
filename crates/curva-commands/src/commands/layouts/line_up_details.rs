//! `LineUpDetails`: lines one detail up with another on their sheet, as architects do for a plan
//! above a section. Pick a point in one detail and the matching point in another, then `Horizontal`
//! (the two points come to one height) or `Vertical` (they come to one position across). The second
//! detail moves so its point lands on the first's, as one undo step. Refused in plain words when the
//! two are on different sheets, are the same detail, or are at different scales.

use crate::Message;
use crate::commands::Change;
use crate::commands::edit::support::bounds_of;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Document;
use curva_kernel::Point;

/// The two ways to line up.
const MODES: [&str; 2] = ["Horizontal", "Vertical"];

/// Scales closer than this are the same scale.
const SAME_SCALE: f64 = 1e-12;

/// `LineUpDetails`.
#[derive(Default)]
pub struct LineUpDetails;

/// The detail whose frame holds `point` on its sheet: the sheet's id, the frame's id and the
/// detail's scale (None for a perspective detail).
pub(crate) fn detail_at(doc: &Document, point: Point) -> Option<(u64, u64, Option<f64>)> {
    doc.state().layouts.iter().find_map(|sheet| {
        sheet.details.iter().find_map(|detail| {
            let frame = doc.state().object(detail.frame)?;
            let (lo, hi) = bounds_of(doc, frame)?;
            let inside = (lo[0]..=hi[0]).contains(&point[0]) && (lo[1]..=hi[1]).contains(&point[1]);
            inside.then_some((sheet.id, detail.frame, detail.scale))
        })
    })
}

/// The move that brings `second` to the height or the position of `first`, by `how`.
fn line_up_move(how: &str, first: Point, second: Point) -> Point {
    if how == "Horizontal" {
        [0.0, first[1] - second[1], 0.0]
    } else {
        [first[0] - second[0], 0.0, 0.0]
    }
}

impl Recipe for LineUpDetails {
    const NAME: &'static str = "lineupdetails";
    const OPTIONS: &'static [OptionDef] =
        &[OptionDef::mode("Horizontal"), OptionDef::mode("Vertical")];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::point("prompt.linedetails.first").offering(&MODES)];
        if !cx.values.is_empty() {
            steps.push(StepDef::point("prompt.linedetails.second"));
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if cx.mode.is_none() {
            return Err(Message::new("error.linedetails_mode"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(first), Some(second), Some(how)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
            cx.mode,
        ) else {
            return Ok(Made::default());
        };
        let (Some(a), Some(b)) = (detail_at(cx.doc, first), detail_at(cx.doc, second)) else {
            return Err(Message::new("error.linedetails_none"));
        };
        if a.1 == b.1 {
            return Err(Message::new("error.linedetails_same"));
        }
        if a.0 != b.0 {
            return Err(Message::new("error.linedetails_sheet"));
        }
        let same_scale = matches!((a.2, b.2), (Some(x), Some(y)) if (x - y).abs() < SAME_SCALE);
        if !same_scale {
            return Err(Message::new("error.linedetails_scale"));
        }
        // Only the frame moves: its picture and its title are drawn from the frame's place.
        let by = line_up_move(how, first, second);
        let part = crate::commands::changed(cx, &[b.1], &[Change::Move(by)], false, |_, _| None);
        let mut made = Made::default();
        made.replace.extend(part.replace);
        made.message = Some(Message::new("done.linedetails"));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::line_up_move;

    #[test]
    fn horizontal_brings_the_second_point_to_the_first_height() {
        let by = line_up_move("Horizontal", [10.0, 50.0, 0.0], [3.0, 20.0, 0.0]);
        assert_eq!(by, [0.0, 30.0, 0.0]);
    }

    #[test]
    fn vertical_brings_the_second_point_to_the_first_position_across() {
        let by = line_up_move("Vertical", [10.0, 50.0, 0.0], [3.0, 20.0, 0.0]);
        assert_eq!(by, [7.0, 0.0, 0.0]);
    }
}
