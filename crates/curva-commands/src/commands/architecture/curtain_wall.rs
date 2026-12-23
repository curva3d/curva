//! `CurtainWall` (spec `docs/specs/curtain-walls.md`, step 2): click the start and the end of a
//! straight line, then Enter; the command asks for the next start until Enter, and each pair of
//! corners makes a wall. Options: `Height`, `Alignment` (Left, Centre or Right: which side of the
//! drawn line the wall lies on), `Offset` (moves the glass from the drawn line), `Across` (the
//! mullion spacing along the wall), `Up` (the row height between transoms), and `Undo`. The plan
//! draws the mullions and the glass lines; the section drawing comes later.

use super::wall::{ALIGNMENT, HEIGHT, OFFSET, TO_ABOVE, with_above};
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::curtain_walls::{self, CURTAIN_TYPE};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

/// The alignments, as the command lists them.
const ALIGNMENTS: [&str; 3] = ["Left", "Centre", "Right"];

/// The spacing of the mullions along the wall, and the row height up it, as the options name them.
const ACROSS: &str = "Across";
const UP: &str = "Up";

/// A fixed count of columns or rows (which replaces `Across` or `Up` in that direction), where the
/// rows and columns start, where the panels sit in the frame, and the lean in degrees.
const COLUMNS: &str = "Columns";
const ROWS: &str = "Rows";
const ANCHOR: &str = "Anchor";
const PANEL: &str = "Panel";
const LEAN: &str = "Lean";
const ANCHORS: [&str; 3] = ["Start", "Centre", "End"];
const PANELS: [&str; 4] = ["Front", "Inside", "Centre", "Outside"];

/// The size an option gives, in millimetres: the number the person typed, or else the default.
/// Every size the command reads goes through here, so a later change to where sizes come from
/// changes only this function.
fn size(typed: Option<f64>, default: f64) -> f64 {
    typed.unwrap_or(default)
}

/// The recipe.
#[derive(Default)]
pub struct CurtainWall;

impl Recipe for CurtainWall {
    const NAME: &'static str = "curtainwall";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(HEIGHT, curtain_walls::DEFAULT_HEIGHT, false),
        OptionDef::name(ALIGNMENT, "Centre"),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::distance(ACROSS, curtain_walls::DEFAULT_ACROSS, false),
        OptionDef::distance(UP, curtain_walls::DEFAULT_UP, false),
        OptionDef::whole(COLUMNS, 3, 1, 50),
        OptionDef::whole(ROWS, 3, 1, 50),
        OptionDef::name(ANCHOR, "Start"),
        OptionDef::name(PANEL, "Front"),
        OptionDef::number(LEAN, 0.0),
        OptionDef::toggle(TO_ABOVE, true),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let listed: &[&str] = match option {
            ALIGNMENT => &ALIGNMENTS,
            ANCHOR => &ANCHORS,
            PANEL => &PANELS,
            _ => return None,
        };
        Some(listed.iter().map(|a| (*a).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = point_run(cx, "prompt.curtain.start", "prompt.curtain.next", 2);
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(&with_above(
                cx,
                &[
                    HEIGHT, ALIGNMENT, OFFSET, ACROSS, UP, COLUMNS, ROWS, ANCHOR, PANEL, LEAN,
                    "Undo",
                ],
            ));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut points = run_points(cx);
        if points.len() < 2 {
            // One corner is not a wall yet; the preview shows nothing until the line is drawn.
            return Ok(Made::default());
        }
        // Curtain walls are drawn on the current level, at its height.
        let level = cx.doc.state().levels.current();
        if let Some(level) = level {
            points.iter_mut().for_each(|p| p[2] = level.elevation);
        }
        let unit = cx.doc.state().unit.millimetres();
        let values = settings(cx, unit);
        let mut add = Vec::new();
        for pair in points.windows(2) {
            let (start, end): (Point, Point) = (pair[0], pair[1]);
            if cx.previewing {
                let bodies = curtain_walls::solids(start, end, &values, unit)
                    .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
                add.extend(bodies.into_iter().map(Shape::Body));
                continue;
            }
            let mut wall = OpoObject::new(CURTAIN_TYPE).with_input(PATH, vec![start, end]);
            wall.values.clone_from(&values);
            wall.level = level.map(|level| OnLevel {
                id: level.id,
                reaches_above: cx.toggle(TO_ABOVE),
            });
            add.push(Shape::Opo(wall));
        }
        Ok(Made {
            add,
            message: None,
            ..Made::default()
        })
    }
}

/// The settings the options ask for: the alignment, the glass offset, the height and the mullion
/// spacing across and up, in millimetres. A spacing the person typed wins; otherwise the default.
fn settings(cx: &Context<'_>, unit: f64) -> curva_architecture::slabs::Values {
    let across = size(
        cx.typed(ACROSS).then(|| cx.number(ACROSS) * unit),
        cx.number(ACROSS) * unit,
    );
    let up = size(
        cx.typed(UP).then(|| cx.number(UP) * unit),
        cx.number(UP) * unit,
    );
    let mut values = curtain_walls::settings(
        &cx.name(ALIGNMENT),
        cx.number(OFFSET) * unit,
        cx.number(HEIGHT) * unit,
        across,
        up,
    );
    let columns = cx.typed(COLUMNS).then(|| cx.number(COLUMNS));
    let rows = cx.typed(ROWS).then(|| cx.number(ROWS));
    curtain_walls::grid(
        &mut values,
        columns,
        rows,
        &cx.name(ANCHOR),
        &cx.name(PANEL),
        cx.number(LEAN),
    );
    values
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    use super::*;

    fn walls(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .cloned()
            .collect()
    }

    #[test]
    fn two_corners_and_enter_make_a_curtain_wall_on_that_line() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["curtainwall", "0,0", "6000,0", ""]);
        assert!(!processor.is_running());
        let made = walls(&doc);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].opo_type, CURTAIN_TYPE);
        assert_eq!(made[0].inputs[PATH].len(), 2);
    }

    #[test]
    fn each_pair_of_corners_makes_its_own_curtain_wall() {
        let mut doc = Document::default();
        run(&mut doc, &["curtainwall", "0,0", "6000,0", "6000,3000", ""]);
        assert_eq!(walls(&doc).len(), 2);
    }
}
