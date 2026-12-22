//! `CurtainWall` (spec `docs/specs/curtain-walls.md`, step 2): click the corners of a run, then
//! Enter; the command asks for the next point until Enter, and the whole run makes one wall, which
//! OPO builds around its corners. Options: `Height`, `Alignment` (Left, Centre or Right: which side
//! of the drawn line the wall lies on), `Offset` (moves the glass from the drawn line), `Across` (the
//! mullion spacing along the wall), `Up` (the row height between transoms), and `Undo`. The plan
//! draws the mullions and the glass lines; the section drawing comes later.

use super::wall::OFFSET;
use super::wall_shapes::{DELETE_INPUT, straight_run};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::curtain_walls::{self, Anchor, Bays, CURTAIN_TYPE, Rows};
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH, StyleRef};
use curva_document::{ObjectStyle, Shape};

/// The kind of style a curtain wall takes: its record's kind, as the style list names it.
const CURTAIN_STYLE: &str = "curtain_wall";
/// The `Style` option: a curtain wall style, whose values the options that are not typed take.
const STYLE: &str = "Style";

/// The OPO value each option writes, as `curtain_walls::settings` and `glazing` write them: a
/// style fills in only the options the user left untyped, and the value a style holds for an
/// option is the value the typed option would have written. `Across` writes `module` only in
/// module mode, and `Offset` is not styled (it is the glass plane, not a choice of the style).
const STYLED: &[(&str, &[&str])] = &[
    (ALIGNMENT_OPTION, &["alignment"]),
    (HEIGHT_OPTION, &["height"]),
    (ACROSS, &["module"]),
    (COLUMNS_BY, &["columns_mode"]),
    (COLUMN_COUNT, &["columns_count"]),
    (COLUMN_SIZE, &["column_size"]),
    (COLUMNS_FROM, &["columns_anchor"]),
    (ROWS_BY, &["rows_mode"]),
    (ROW_COUNT, &["rows_count"]),
    (UP, &["row_size"]),
    (ROWS_FROM, &["rows_anchor"]),
    (PANEL_PLACE, &["panel_place"]),
    (LEAN, &["lean"]),
];

/// The alignments, as the command lists them.
const ALIGNMENTS: [&str; 3] = ["Left", "Centre", "Right"];

/// The option names of the height and the alignment, as the reference table and the command line
/// show them. The values they set keep OPO's own names (`height`, `alignment`).
const HEIGHT_OPTION: &str = "Height";
const ALIGNMENT_OPTION: &str = "Alignment";

/// The mullion spacing along the wall, and the row height up it, as the options name them: a module
/// (`Across`), or a count or a size from an anchor, for the columns (`ColumnsBy`) and the rows
/// (`RowsBy`, with `Up` the row height).
const ACROSS: &str = "Across";
const UP: &str = "Up";
const COLUMNS_BY: &str = "ColumnsBy";
const COLUMN_COUNT: &str = "ColumnCount";
const COLUMN_SIZE: &str = "ColumnSize";
const COLUMNS_FROM: &str = "ColumnsFrom";
const ROWS_BY: &str = "RowsBy";
const ROW_COUNT: &str = "RowCount";
const ROWS_FROM: &str = "RowsFrom";
const PANEL_PLACE: &str = "PanelPlace";
const LEAN: &str = "Lean";

/// The anchors of a size grid, as the options list them.
const ANCHORS: [&str; 3] = ["Start", "Centre", "End"];

/// The recipe.
#[derive(Default)]
pub struct CurtainWall;

impl Recipe for CurtainWall {
    const NAME: &'static str = "curtainwall";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(HEIGHT_OPTION, curtain_walls::DEFAULT_HEIGHT, false),
        OptionDef::name(ALIGNMENT_OPTION, "Centre"),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(COLUMNS_BY, "Module"),
        OptionDef::distance(ACROSS, curtain_walls::DEFAULT_ACROSS, false),
        OptionDef::number(COLUMN_COUNT, 3.0),
        OptionDef::distance(COLUMN_SIZE, curtain_walls::DEFAULT_ACROSS, false),
        OptionDef::name(COLUMNS_FROM, "Start"),
        OptionDef::name(ROWS_BY, "Size"),
        OptionDef::distance(UP, curtain_walls::DEFAULT_UP, false),
        OptionDef::number(ROW_COUNT, 3.0),
        OptionDef::name(ROWS_FROM, "Start"),
        OptionDef::name(PANEL_PLACE, "Front"),
        OptionDef::number(LEAN, 0.0),
        OptionDef::name(STYLE, ""),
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
        let words: &[&str] = if option == ALIGNMENT_OPTION {
            &ALIGNMENTS
        } else if option == COLUMNS_BY {
            &["Module", "Count", "Size"]
        } else if option == ROWS_BY {
            &["Count", "Size"]
        } else if option == COLUMNS_FROM || option == ROWS_FROM {
            &ANCHORS
        } else if option == PANEL_PLACE {
            &["Front", "Interior", "Centre", "Exterior"]
        } else {
            return None;
        };
        Some(words.iter().map(|w| (*w).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = point_run(cx, "prompt.curtain.start", "prompt.curtain.next", 2);
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(&[
                HEIGHT_OPTION,
                ALIGNMENT_OPTION,
                OFFSET,
                COLUMNS_BY,
                ACROSS,
                COLUMN_COUNT,
                COLUMN_SIZE,
                COLUMNS_FROM,
                ROWS_BY,
                UP,
                ROW_COUNT,
                ROWS_FROM,
                PANEL_PLACE,
                LEAN,
                "Undo",
            ]);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut points = run_points(cx);
        if points.len() < 2 {
            // One corner is not a wall yet; the preview shows nothing until the line is drawn.
            return Ok(Made::default());
        }
        // A closed run would need OPO to take a ring as its baseline, which is not checked yet, so
        // it is refused with the reason rather than drawn wrongly.
        let (first, last) = (points[0], points[points.len() - 1]);
        if points.len() > 2 && (first[0] - last[0]).hypot(first[1] - last[1]) < 1e-6 {
            return Err(Message::with(
                "error.geometry",
                vec!["A closed run isn't supported yet. Leave one side open.".to_owned()],
            ));
        }
        // Curtain walls are drawn on the current level, at its height.
        let level = cx.doc.state().levels.current();
        if let Some(level) = level {
            points.iter_mut().for_each(|p| p[2] = level.elevation);
        }
        let unit = cx.doc.state().unit.millimetres();
        let mut values = settings(cx, unit);
        let style = curtain_style(cx);
        if let Some(style) = &style {
            apply_style(cx, style, &mut values);
        }
        // The whole run is one wall: OPO builds its corners where the run turns.
        let mut add = Vec::new();
        if cx.previewing {
            let bodies = curtain_walls::solids_path(&points, &values, unit)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            add.extend(bodies.into_iter().map(Shape::Body));
        } else {
            let mut wall = OpoObject::new(CURTAIN_TYPE).with_input(PATH, points.clone());
            wall.values.clone_from(&values);
            wall.style = style.as_ref().map(|style| StyleRef {
                name: style.name.clone(),
                size: None,
            });
            wall.level = level.map(|level| OnLevel {
                id: level.id,
                reaches_above: false,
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

/// `CurtainWallFromCurves`: a curtain wall along each picked line or polyline, as `WallFromCurves`
/// does for walls. `DeleteInput` takes the curves away. Curves that are not straight (arcs) are
/// not taken yet: OPO takes straight segments, and the arc's joints are not wired in.
#[derive(Default)]
pub struct CurtainWallFromCurves;

impl Recipe for CurtainWallFromCurves {
    const NAME: &'static str = "curtainwallfromcurves";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(HEIGHT_OPTION, curtain_walls::DEFAULT_HEIGHT, false),
        OptionDef::name(ALIGNMENT_OPTION, "Centre"),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::toggle(DELETE_INPUT, false),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == ALIGNMENT_OPTION).then(|| ALIGNMENTS.iter().map(|w| (*w).to_owned()).collect())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.curtainwallfromcurves.curves")
                .curves()
                .offering(&[HEIGHT_OPTION, ALIGNMENT_OPTION, OFFSET, DELETE_INPUT]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let level = cx.doc.state().levels.current();
        let unit = cx.doc.state().unit.millimetres();
        let values = settings(cx, unit);
        let mut add = Vec::new();
        let mut used = Vec::new();
        for &id in objects(cx, 0) {
            let curve = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.curve());
            let Some(mut run) = curve.and_then(straight_run) else {
                continue;
            };
            used.push(id);
            if let Some(level) = level {
                run.iter_mut().for_each(|p| p[2] = level.elevation);
            }
            if cx.previewing {
                let bodies = curtain_walls::solids_path(&run, &values, unit)
                    .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
                add.extend(bodies.into_iter().map(Shape::Body));
                continue;
            }
            let mut wall = OpoObject::new(CURTAIN_TYPE).with_input(PATH, run);
            wall.values.clone_from(&values);
            wall.level = level.map(|level| OnLevel {
                id: level.id,
                reaches_above: false,
            });
            add.push(Shape::Opo(wall));
        }
        if used.is_empty() {
            return if objects(cx, 0).is_empty() {
                Ok(Made::default())
            } else {
                Err(Message::new("error.wallfromcurves.straight"))
            };
        }
        let mut made = Made {
            add,
            message: None,
            ..Made::default()
        };
        if cx.toggle(DELETE_INPUT) && !cx.previewing {
            made.remove = used;
        }
        Ok(made)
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

/// Fills in the values of `style` that the options set by hand do not: a typed option wins over the
/// style, and the style wins over the default the command set.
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
}

/// The settings the options ask for: the alignment, the glass offset, the height, and how the
/// columns and the rows divide the wall, in millimetres.
fn settings(cx: &Context<'_>, unit: f64) -> curva_architecture::slabs::Values {
    let values = curtain_walls::settings(
        &cx.name(ALIGNMENT_OPTION),
        cx.number(OFFSET) * unit,
        cx.number(HEIGHT_OPTION) * unit,
        columns(cx, unit),
        rows(cx, unit),
    );
    curtain_walls::glazing(values, panel(cx), cx.number(LEAN))
}

/// Where the panels sit in the frame, as OPO's `panel_place` names it.
fn panel(cx: &Context<'_>) -> &'static str {
    match cx.name(PANEL_PLACE).as_str() {
        "Interior" => "inside",
        "Centre" => "centre",
        "Exterior" => "outside",
        _ => "front",
    }
}

/// The columns the options ask for: a module, a count, or a size from an anchor.
fn columns(cx: &Context<'_>, unit: f64) -> Bays {
    match cx.name(COLUMNS_BY).as_str() {
        "Count" => Bays::Count(count(cx, COLUMN_COUNT)),
        "Size" => Bays::Size {
            size: cx.number(COLUMN_SIZE) * unit,
            from: anchor(&cx.name(COLUMNS_FROM)),
        },
        _ => Bays::Module(cx.number(ACROSS) * unit),
    }
}

/// The rows the options ask for: a count, or a height from an anchor.
fn rows(cx: &Context<'_>, unit: f64) -> Rows {
    match cx.name(ROWS_BY).as_str() {
        "Count" => Rows::Count(count(cx, ROW_COUNT)),
        _ => Rows::Size {
            size: cx.number(UP) * unit,
            from: anchor(&cx.name(ROWS_FROM)),
        },
    }
}

/// A whole number of bays or rows, from 1 to 40 (as OPO allows).
fn count(cx: &Context<'_>, name: &str) -> u32 {
    cx.number(name).round().clamp(1.0, 40.0) as u32
}

/// The anchor an option names.
fn anchor(name: &str) -> Anchor {
    match name {
        "Centre" => Anchor::Centre,
        "End" => Anchor::End,
        _ => Anchor::Start,
    }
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
    fn a_style_built_from_typed_options_makes_the_same_wall() {
        // A wall with the styled options typed, then a wall from a style holding the values that
        // wall has, with nothing typed: each styled value is the same in both.
        let mut typed = Document::default();
        run(
            &mut typed,
            &[
                "curtainwall",
                "0,0",
                "6000,0",
                "Height=3000",
                "Alignment=Left",
                "ColumnsBy=Count",
                "ColumnCount=4",
                "RowsBy=Size",
                "Up=1200",
                "RowsFrom=Centre",
                "PanelPlace=Interior",
                "Lean=5",
                "",
            ],
        );
        let wall = walls(&typed).remove(0);
        let values: std::collections::BTreeMap<_, _> = STYLED
            .iter()
            .flat_map(|(_, keys)| keys.iter())
            .filter_map(|key| {
                wall.values
                    .get(*key)
                    .map(|value| ((*key).to_owned(), value.clone()))
            })
            .collect();
        let mut styled = Document::default();
        styled.add_object_style(curva_document::ObjectStyle {
            kind: CURTAIN_STYLE.to_owned(),
            name: "Same".to_owned(),
            sizes: Vec::new(),
            layers: Vec::new(),
            next_layer_id: 1,
            values,
            extra: Default::default(),
        });
        run(
            &mut styled,
            &["curtainwall", "Style=Same", "0,0", "6000,0", ""],
        );
        let from_style = walls(&styled).remove(0);
        for (_, keys) in STYLED {
            for key in *keys {
                assert_eq!(
                    from_style.values.get(*key),
                    wall.values.get(*key),
                    "{key} differs"
                );
            }
        }
        assert_eq!(from_style.values["columns_mode"], "count");
    }

    #[test]
    fn a_curtain_wall_takes_its_style_values_and_names_the_style() {
        let mut doc = Document::default();
        doc.add_object_style(curva_document::ObjectStyle {
            kind: CURTAIN_STYLE.to_owned(),
            name: "Four".to_owned(),
            sizes: Vec::new(),
            layers: Vec::new(),
            next_layer_id: 1,
            values: [("columns_count".to_owned(), 4.into())]
                .into_iter()
                .collect(),
            extra: Default::default(),
        });
        run(
            &mut doc,
            &["curtainwall", "Style", "Four", "0,0", "6000,0", ""],
        );
        let wall = walls(&doc).remove(0);
        assert_eq!(wall.style.as_ref().map(|s| s.name.as_str()), Some("Four"));
        assert_eq!(wall.values["columns_count"].as_u64(), Some(4));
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
    fn a_count_of_columns_is_written_to_the_wall() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "curtainwall",
                "0,0",
                "6000,0",
                "ColumnsBy=Count",
                "ColumnCount=4",
                "",
            ],
        );
        let made = walls(&doc);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].values["columns_mode"], "count");
        assert_eq!(made[0].values["columns_count"].as_u64(), Some(4));
    }

    #[test]
    fn the_panel_place_and_the_lean_are_written_to_the_wall() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "curtainwall",
                "0,0",
                "6000,0",
                "PanelPlace=Interior",
                "Lean=5",
                "",
            ],
        );
        let made = walls(&doc);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].values["panel_place"], "inside");
        assert_eq!(made[0].values["lean"].as_f64(), Some(5.0));
    }

    #[test]
    fn a_closed_rectangle_is_refused_with_its_reason() {
        // A closed run is refused until OPO takes a ring as its baseline, so no wall is made.
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "curtainwall",
                "0,0",
                "6000,0",
                "6000,3000",
                "0,3000",
                "0,0",
                "",
            ],
        );
        assert!(walls(&doc).is_empty());
    }

    #[test]
    fn a_run_of_corners_makes_one_curtain_wall_along_all_of_them() {
        let mut doc = Document::default();
        run(&mut doc, &["curtainwall", "0,0", "6000,0", "6000,3000", ""]);
        let made = walls(&doc);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].inputs[PATH].len(), 3);
    }
}
