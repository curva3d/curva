//! `CurtainWall` (spec `docs/specs/curtain-walls.md`, step 2): click the start and the end of a
//! straight line, then Enter; the command asks for the next start until Enter, and each pair of
//! corners makes a wall. Options: `Height`, `Alignment` (Left, Centre or Right: which side of the
//! drawn line the wall lies on), `Offset` (moves the glass from the drawn line), `Across` (the
//! mullion spacing along the wall), `Up` (the row height between transoms), and `Undo`. The plan
//! draws the mullions and the glass lines; the section drawing comes later.

use super::wall::{ALIGNMENT, HEIGHT, OFFSET, TO_ABOVE, with_above};
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::curtain_parts::{
    Arrangement, Part, PartSize, set_arrangement, set_full_parts,
};
use curva_architecture::curtain_walls::{self, CURTAIN_TYPE};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

/// The alignments, as the command lists them.
const ALIGNMENTS: [&str; 3] = ["Left", "Centre", "Right"];

/// The mode that makes curtain walls from picked surfaces, and the option that keeps or takes away the surfaces.
pub(super) const FROM_SURFACES: &str = "FromSurfaces";
pub(super) const DELETE_INPUT: &str = "DeleteInput";

/// The spacing of the mullions along the wall, and the row height up it, as the options name them.
pub(super) const ACROSS: &str = "Across";
const UP: &str = "Up";

/// The mode that makes a curtain wall along each picked curve, and the option that takes the curves
/// away once their walls are made.
pub(super) const FROM_CURVES: &str = "FromCurves";

/// A fixed count of columns or rows (which replaces `Across` or `Up` in that direction), where the
/// rows and columns start, where the panels sit in the frame, and the lean in degrees.
const COLUMNS: &str = "Columns";
const ROWS: &str = "Rows";
const ANCHOR: &str = "Anchor";
const PANEL: &str = "Panel";
/// How the wall is split into parts (`Single`, `Stacked` for type 3, `Side` for type 4), and how many.
const ARRANGEMENT: &str = "Arrangement";
const PARTS: &str = "Parts";
pub(super) const LEAN: &str = "Lean";
const ANCHORS: [&str; 3] = ["Start", "Centre", "End"];
const ARRANGEMENTS: [&str; 3] = ["Single", "Stacked", "Side"];
const PANELS: [&str; 4] = ["Front", "Inside", "Centre", "Outside"];

/// The recipe.
#[derive(Default)]
pub struct CurtainWall;

impl Recipe for CurtainWall {
    const NAME: &'static str = "curtainwall";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::size(HEIGHT, curtain_walls::DEFAULT_HEIGHT, false),
        OptionDef::name(ALIGNMENT, "Centre"),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::size(ACROSS, curtain_walls::DEFAULT_ACROSS, false),
        OptionDef::size(UP, curtain_walls::DEFAULT_UP, false),
        OptionDef::whole(COLUMNS, 3, 1, 50),
        OptionDef::whole(ROWS, 3, 1, 50),
        OptionDef::name(ANCHOR, "Start"),
        OptionDef::name(PANEL, "Front"),
        OptionDef::number(LEAN, 0.0),
        OptionDef::name(ARRANGEMENT, "Single"),
        OptionDef::whole(PARTS, 1, 1, 6),
        OptionDef::toggle(TO_ABOVE, true),
        OptionDef::mode(FROM_SURFACES),
        OptionDef::mode(FROM_CURVES),
        OptionDef::toggle(DELETE_INPUT, false),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let listed: &[&str] = match option {
            ALIGNMENT => &ALIGNMENTS,
            ANCHOR => &ANCHORS,
            PANEL => &PANELS,
            ARRANGEMENT => &ARRANGEMENTS,
            _ => return None,
        };
        Some(listed.iter().map(|a| (*a).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(FROM_SURFACES) {
            return vec![
                StepDef::objects("prompt.curtainwall.surfaces").offering(&[DELETE_INPUT, "Undo"]),
            ];
        }
        if cx.mode == Some(FROM_CURVES) {
            return vec![
                StepDef::objects("prompt.curtainwall.curves")
                    .curves()
                    .offering(&with_above(cx, &[DELETE_INPUT, "Undo"])),
            ];
        }
        let mut steps = point_run(cx, "prompt.curtain.start", "prompt.curtain.next", 2);
        // Enter after one corner is accepted, so `make` can say why no wall was made.
        if cx.values.iter().filter(|v| v.point().is_some()).count() == 1
            && let Some(last) = steps.last_mut()
        {
            *last = last.clone().optional();
        }
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(&with_above(
                cx,
                &[
                    HEIGHT,
                    ALIGNMENT,
                    OFFSET,
                    ACROSS,
                    UP,
                    COLUMNS,
                    ROWS,
                    ANCHOR,
                    PANEL,
                    LEAN,
                    ARRANGEMENT,
                    PARTS,
                    FROM_SURFACES,
                    FROM_CURVES,
                    "Undo",
                ],
            ));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(FROM_SURFACES) {
            return super::curtain_from_surface::make(cx);
        }
        if cx.mode == Some(FROM_CURVES) {
            return super::curtain_from_curve::make(cx);
        }
        let mut points = run_points(cx);
        if points.len() < 2 {
            // One corner is not a wall yet; the preview shows nothing until the line is drawn.
            if cx.previewing {
                return Ok(Made::default());
            }
            return Err(Message::new("error.curtainwall.nothing"));
        }
        // Curtain walls are drawn on the current level, at its height.
        let level = cx.doc.state().levels.current();
        if let Some(level) = level {
            points.iter_mut().for_each(|p| p[2] = level.elevation);
        }
        let unit = cx.doc.state().unit.millimetres();
        // A side shorter than a millimetre is no wall, as for walls: the length is real in any unit.
        let sides: Vec<(Point, Point)> = points
            .windows(2)
            .map(|pair| (pair[0], pair[1]))
            .filter(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]) * unit >= 1.0)
            .collect();
        if sides.is_empty() && !cx.previewing {
            return Err(Message::new("error.curtainwall.zero"));
        }
        let values = settings(cx, unit);
        let mut add = Vec::new();
        for (start, end) in sides {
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
pub(super) fn settings(cx: &Context<'_>, unit: f64) -> curva_architecture::slabs::Values {
    let across = cx.number(ACROSS) * unit;
    let up = cx.number(UP) * unit;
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
    let count = cx.number(PARTS).round();
    let stacked = match cx.name(ARRANGEMENT).as_str() {
        "Stacked" => Some(Arrangement::Stacked),
        "Side" => Some(Arrangement::Side),
        _ => None,
    };
    if let Some(arrangement) = stacked.filter(|_| count > 1.0) {
        // Equal parts to start with; each can be given its own size and division afterwards.
        let parts: Vec<Part> = (0..count as usize)
            .map(|_| Part::of(PartSize::Percent(100.0 / count)))
            .collect();
        set_full_parts(&mut values, &parts);
        set_arrangement(&mut values, arrangement);
    }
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

    #[test]
    fn a_curtain_wall_height_default_is_the_same_real_size_in_a_metre_model() {
        let question = |unit: curva_document::Unit| {
            let mut doc = Document::default();
            doc.set_unit(unit, false);
            let mut processor = crate::Processor::default();
            processor.submit(&mut doc, "curtainwall");
            processor.submit(&mut doc, "0,0");
            processor.submit(&mut doc, "height");
            processor.question().unwrap_or_default()
        };
        let mm = question(curva_document::Unit::Millimetres);
        let m = question(curva_document::Unit::Metres);
        assert!(mm.contains("<2700 mm>"), "{mm}");
        assert!(m.contains("<2.7 m>"), "{m}");
    }

    #[test]
    fn one_corner_and_enter_says_why_nothing_was_made() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["CurtainWall", "0,0", ""]);
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("Pick two points")),
            "{:?}",
            processor.log()
        );
        assert_eq!(doc.state().objects.len(), 0, "no curtain wall");
    }

    #[test]
    fn a_side_under_a_millimetre_makes_no_curtain_wall_and_says_so() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["CurtainWall", "0,0", "0.5,0", ""]);
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("shorter than 1 mm")),
            "{:?}",
            processor.log()
        );
        assert_eq!(doc.state().objects.len(), 0, "no curtain wall");
    }

    #[test]
    fn the_millimetre_limit_is_a_real_length_in_a_metre_model() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        run(&mut doc, &["CurtainWall", "0,0", "0.0005,0", ""]);
        assert_eq!(
            doc.state().objects.len(),
            0,
            "half a millimetre is no curtain wall"
        );
        run(&mut doc, &["CurtainWall", "0,0", "0.002,0", ""]);
        assert_eq!(doc.state().objects.len(), 1, "two millimetres is one");
    }
}

#[cfg(test)]
mod parts_option_tests {
    use crate::commands::run;
    use curva_architecture::curtain_parts::{
        Arrangement, PartSize, arrangement_of, bands, full_parts_of,
    };
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    fn the_wall(doc: &Document) -> OpoObject {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .find(|o| o.opo_type == super::CURTAIN_TYPE)
            .cloned()
            .expect("a curtain wall")
    }

    #[test]
    fn stacked_with_three_parts_writes_three_equal_parts_that_add_up() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "curtainwall",
                "arrangement",
                "stacked",
                "parts",
                "3",
                "0,0",
                "6000,0",
                "",
            ],
        );
        let values = the_wall(&doc).values;
        assert_eq!(arrangement_of(&values), Arrangement::Stacked);
        let parts = full_parts_of(&values);
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| matches!(p.size, PartSize::Percent(_))));
        let total: f64 = bands(3000.0, &parts.iter().map(|p| p.size).collect::<Vec<_>>())
            .iter()
            .map(|b| b.length)
            .sum();
        assert!((total - 3000.0).abs() < 1e-9);
    }

    #[test]
    fn the_default_single_wall_has_no_parts_list() {
        let mut doc = Document::default();
        run(&mut doc, &["curtainwall", "0,0", "6000,0", ""]);
        assert!(full_parts_of(&the_wall(&doc).values).is_empty());
    }
}
