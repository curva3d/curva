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
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH, StyleRef};
use curva_document::{ObjectStyle, Shape};
use curva_kernel::Point;

/// The alignments, as the command lists them.
const ALIGNMENTS: [&str; 3] = ["Left", "Centre", "Right"];

/// The kind of style a curtain wall takes, as the style list names it, and the `Style` option that
/// names one. A style's values fill in the options the person did not type.
const CURTAIN_STYLE: &str = "curtain_wall";
const STYLE: &str = "Style";

/// The OPO values that no option sets: the mullion profiles, which a style always gives.
const STYLE_ONLY: &[&str] = &["mullion_depth", "mullion_width"];

/// Which OPO values each option sets, so that a style fills in only the options left untyped.
const STYLED: &[(&str, &[&str])] = &[
    (ALIGNMENT, &["alignment", "glass_plane"]),
    (OFFSET, &["glass_plane_offset"]),
    (HEIGHT, &["height"]),
    (ACROSS, &["module"]),
    (UP, &["row_size"]),
    (COLUMNS, &["columns_mode", "columns_count"]),
    (ROWS, &["rows_mode", "rows_count"]),
    (ANCHOR, &["columns_anchor", "rows_anchor"]),
    (PANEL, &["panel_place"]),
    (LEAN, &["lean"]),
];

/// The mode that makes curtain walls from picked surfaces, and the option that keeps or takes away the surfaces.
pub(super) const FROM_SURFACES: &str = "FromSurfaces";
pub(super) const DELETE_INPUT: &str = "DeleteInput";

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
        OptionDef::name(STYLE, ""),
        OptionDef::toggle(TO_ABOVE, true),
        OptionDef::mode(FROM_SURFACES),
        OptionDef::toggle(DELETE_INPUT, false),
        OptionDef::undo(),
    ];

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        if option == STYLE {
            return Some(
                cx.doc
                    .object_styles()
                    .iter()
                    .filter(|s| s.kind == CURTAIN_STYLE)
                    .map(|s| s.name.clone())
                    .collect(),
            );
        }
        let listed: &[&str] = match option {
            ALIGNMENT => &ALIGNMENTS,
            ANCHOR => &ANCHORS,
            PANEL => &PANELS,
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
                    STYLE,
                    FROM_SURFACES,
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
        let mut values = settings(cx, unit);
        let style = curtain_style(cx);
        if let Some(style) = &style {
            apply_style(cx, style, &mut values);
        }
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
            wall.style = style.as_ref().map(|style| StyleRef {
                name: style.name.clone(),
                size: None,
            });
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

/// The curtain wall style the `Style` option names, if one is named and it exists.
fn curtain_style(cx: &Context<'_>) -> Option<ObjectStyle> {
    let name = cx.name(STYLE);
    if name.is_empty() {
        return None;
    }
    cx.doc
        .object_styles()
        .iter()
        .find(|s| s.kind == CURTAIN_STYLE && s.name == name)
        .cloned()
}

/// Fills in the values of `style` that the options the person did not type set: a typed option
/// wins over the style, and the style wins over the command's default.
fn apply_style(
    cx: &Context<'_>,
    style: &ObjectStyle,
    values: &mut curva_architecture::slabs::Values,
) {
    for (option, keys) in STYLED {
        if cx.typed(option) {
            continue;
        }
        for key in *keys {
            if let Some(value) = style.values.get(*key) {
                values.insert((*key).to_owned(), value.clone());
            }
        }
    }
    // The mullion profiles have no option of their own, so a style always sets them.
    for key in STYLE_ONLY {
        if let Some(value) = style.values.get(*key) {
            values.insert((*key).to_owned(), value.clone());
        }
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

    #[test]
    fn a_curtain_wall_style_fills_the_options_not_typed_and_a_typed_one_wins() {
        let mut doc = Document::default();
        doc.add_object_style(curva_document::ObjectStyle {
            kind: "curtain_wall".into(),
            name: "Glass".into(),
            sizes: vec![],
            layers: vec![],
            next_layer_id: 0,
            extra: Default::default(),
            values: [
                ("height".to_owned(), serde_json::json!(3200.0)),
                ("lean".to_owned(), serde_json::json!(5.0)),
            ]
            .into_iter()
            .collect(),
        });
        run(
            &mut doc,
            &["curtainwall", "Style=Glass", "0,0", "6000,0", ""],
        );
        let wall = walls(&doc).remove(0);
        assert_eq!(
            wall.values["height"], 3200.0,
            "the style gives the untyped height"
        );
        assert_eq!(wall.style.as_ref().map(|s| s.name.as_str()), Some("Glass"));
        run(
            &mut doc,
            &[
                "curtainwall",
                "Style=Glass",
                "Height=2500",
                "0,1000",
                "6000,1000",
                "",
            ],
        );
        let typed = walls(&doc).pop().expect("the second wall");
        assert_eq!(
            typed.values["height"], 2500.0,
            "a typed height wins over the style"
        );
    }
}
