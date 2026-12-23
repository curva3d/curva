//! `Column` and `Beam` (spec `docs/specs/columns-and-beams.md`, step 2). `Column`: click where it
//! stands, and it reaches up `Height`, or to the level above with `ToLevelAbove`. `Beam`: click its
//! two ends. Both show the real member as it will be placed. Options: `Profile`, `Width`, `Depth`,
//! `Justification` (where the section sits on the line), `Rotation`, `Elevation`, `Load bearing`
//! and `Mirror`. The section is typed or the default; no style supplies it.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::member_cuts;
use curva_architecture::members::{self, BEAM_TYPE, COLUMN_TYPE, Kind, Section};
use curva_architecture::steel_sections;
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::{Curve, Point};

const PROFILE: &str = "Profile";
const WIDTH: &str = "Width";
const DEPTH: &str = "Depth";
const HEIGHT: &str = "Height";
const JUSTIFICATION: &str = "Justification";
const ROLL: &str = "Rotation";
pub(super) const ELEVATION: &str = "Elevation";
const LOAD_BEARING: &str = "Load bearing";
const MIRROR: &str = "Mirror";
const SECTION: &str = "Section";
const TO_LEVEL_ABOVE: &str = "ToLevelAbove";
/// The mode that puts members on a grid of guides, at their crossings.
pub(super) const GRID: &str = "Grid";

/// The profiles, as the command names them, with OPO's own name for each.
const PROFILES: [(&str, &str); 5] = [
    ("Rectangle", "rectangle"),
    ("Circle", "circle"),
    ("IBeam", "i_section"),
    ("RectangularHollow", "rect_hollow"),
    ("CircularHollow", "circ_hollow"),
];

/// The justifications, as the command names them, with OPO's (horizontal, vertical) for each.
const JUSTIFICATIONS: [(&str, (&str, &str)); 9] = [
    ("Centre", ("centre", "centre")),
    ("Left", ("left", "centre")),
    ("Right", ("right", "centre")),
    ("Top", ("centre", "top")),
    ("Bottom", ("centre", "bottom")),
    ("Top left", ("left", "top")),
    ("Top right", ("right", "top")),
    ("Bottom left", ("left", "bottom")),
    ("Bottom right", ("right", "bottom")),
];

/// A column's and a beam's size by default, in millimetres, and a column's height.
const COLUMN_SIZE: f64 = 300.0;
const BEAM_SIZE: f64 = 300.0;
const COLUMN_HEIGHT: f64 = 2700.0;

/// The recipe for `Column`.
#[derive(Default)]
pub struct Column;

/// The recipe for `Beam`.
#[derive(Default)]
pub struct Beam;

const COLUMN_OPTIONS: &[OptionDef] = &[
    OptionDef::name(PROFILE, "Rectangle"),
    OptionDef::name(SECTION, ""),
    OptionDef::distance(WIDTH, COLUMN_SIZE, false),
    OptionDef::distance(DEPTH, COLUMN_SIZE, false),
    OptionDef::distance(HEIGHT, COLUMN_HEIGHT, false),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::toggle(TO_LEVEL_ABOVE, true),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(MIRROR, false),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::mode(GRID),
    OptionDef::undo(),
];

/// The options of a beam, shared by `BeamFromCurves`.
pub(super) const BEAM_OPTIONS: &[OptionDef] = &[
    OptionDef::name(PROFILE, "Rectangle"),
    OptionDef::name(SECTION, ""),
    OptionDef::distance(WIDTH, BEAM_SIZE, false),
    OptionDef::distance(DEPTH, BEAM_SIZE, false),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::toggle(MIRROR, false),
    OptionDef::undo(),
];

/// The options of `Beam`: the shared beam options, with `Grid`.
const BEAM_GRID_OPTIONS: &[OptionDef] = &[
    OptionDef::name(PROFILE, "Rectangle"),
    OptionDef::name(SECTION, ""),
    OptionDef::distance(WIDTH, BEAM_SIZE, false),
    OptionDef::distance(DEPTH, BEAM_SIZE, false),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::toggle(MIRROR, false),
    OptionDef::mode(GRID),
    OptionDef::undo(),
];

/// The section the options ask for, in OPO's terms. A name not in the lists keeps `default`'s.
pub(super) fn section(cx: &Context<'_>, unit: f64, default: &str) -> Section {
    let typed_profile = cx.name(PROFILE);
    let profile = PROFILES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&typed_profile))
        .map_or("rectangle", |(_, opo)| *opo);
    let typed = cx.name(JUSTIFICATION);
    let (justification_h, justification_v) = JUSTIFICATIONS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&typed))
        .or_else(|| {
            JUSTIFICATIONS
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(default))
        })
        .map_or(("centre", "centre"), |(_, pair)| *pair);
    Section {
        profile,
        width: cx.number(WIDTH) * unit,
        depth: cx.number(DEPTH) * unit,
        justification_h,
        justification_v,
        roll: cx.number(ROLL),
        load_bearing: cx.toggle(LOAD_BEARING),
        mirror: cx.toggle(MIRROR),
    }
}

/// The values a member is stored with: a named standard section's own values when one is typed,
/// else the typed sizes.
fn stored_values(cx: &Context<'_>, sec: &Section) -> serde_json::Map<String, serde_json::Value> {
    let mut values = sec.values();
    if let Some(steel) = steel_sections::by_name(&cx.name(SECTION)) {
        values.extend(steel_sections::member_values(steel));
    }
    values
}

/// The profile and justification choices, for the options that have a list.
pub(super) fn choices(option: &str) -> Option<Vec<String>> {
    match option {
        PROFILE => Some(PROFILES.iter().map(|(n, _)| (*n).to_owned()).collect()),
        JUSTIFICATION => Some(
            JUSTIFICATIONS
                .iter()
                .map(|(n, _)| (*n).to_owned())
                .collect(),
        ),
        _ => None,
    }
}

/// The points the clicks have given so far.
fn clicks(cx: &Context<'_>) -> Vec<Point> {
    cx.values.iter().filter_map(|v| v.point()).collect()
}

impl Recipe for Column {
    const NAME: &'static str = "column";
    const OPTIONS: &'static [OptionDef] = COLUMN_OPTIONS;

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(GRID) {
            return vec![StepDef::objects("prompt.column.grid").curves()];
        }
        // One click places it, as a door or a window is placed.
        let offered = [
            PROFILE,
            SECTION,
            WIDTH,
            DEPTH,
            HEIGHT,
            TO_LEVEL_ABOVE,
            JUSTIFICATION,
            ROLL,
            LOAD_BEARING,
            "Undo",
            MIRROR,
        ];
        vec![StepDef::point("prompt.column.start").offering(&offered)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(GRID) {
            return super::member_grid::grid_columns(cx);
        }
        let Some(&click) = clicks(cx).first() else {
            return Ok(Made::default());
        };
        let unit = cx.doc.state().unit.millimetres();
        let level = cx.doc.state().levels.current();
        let [base, top] = column_path(cx, click);
        let to_level_above = cx.toggle(TO_LEVEL_ABOVE);
        let sec = section(cx, unit, "Centre");
        let values = stored_values(cx, &sec);
        let solids = members::solids(Kind::Column, [base, top], &values, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        if cx.previewing {
            // The plan outline of the column, as a curve, so the preview shows in plan too. The
            // section's width and depth are in millimetres; the outline is in the model's unit.
            let (w, d) = (sec.width / unit / 2.0, sec.depth / unit / 2.0);
            let (x, y) = (base[0], base[1]);
            let outline = Curve::polyline(
                vec![
                    [x - w, y - d, base[2]],
                    [x + w, y - d, base[2]],
                    [x + w, y + d, base[2]],
                    [x - w, y + d, base[2]],
                ],
                true,
            )
            .ok();
            let mut add: Vec<Shape> = solids.into_iter().map(Shape::Body).collect();
            add.extend(outline.map(Shape::Curve));
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let mut column = OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![base, top]);
        column.values = values;
        column.level = level.map(|l| OnLevel {
            id: l.id,
            reaches_above: to_level_above,
        });
        Ok(Made {
            add: vec![Shape::Opo(column)],
            message: Some(Message::new("done.column")),
            ..Made::default()
        })
    }
}

/// A column's path standing at a plan point: from its level plus the elevation, up its height. With
/// `ToLevelAbove` and a level above, it reaches that level; otherwise it is `Height` tall. Points
/// are in the model's unit, as the rest of the document's.
pub(super) fn column_path(cx: &Context<'_>, at: Point) -> [Point; 2] {
    let level = cx.doc.state().levels.current();
    // A column with no level stands at the point's height plus the elevation.
    let mut base = at;
    base[2] = level.map_or(at[2], |l| l.elevation) + cx.number(ELEVATION);
    let above = level.and_then(|l| cx.doc.state().levels.above(l.id));
    let height = match (cx.toggle(TO_LEVEL_ABOVE), above, level) {
        (true, Some(above), Some(_)) => above.elevation - base[2],
        _ => cx.number(HEIGHT),
    };
    [base, [base[0], base[1], base[2] + height]]
}

/// A column object on a path, with the section the options give and its level.
pub(super) fn column_object(cx: &Context<'_>, path: [Point; 2]) -> OpoObject {
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let mut column = OpoObject::new(COLUMN_TYPE).with_input(PATH, path.to_vec());
    column.values = stored_values(cx, &section(cx, unit, "Centre"));
    column.level = level.map(|l| OnLevel {
        id: l.id,
        reaches_above: cx.toggle(TO_LEVEL_ABOVE),
    });
    column
}

impl Recipe for Beam {
    const NAME: &'static str = "beam";
    const OPTIONS: &'static [OptionDef] = BEAM_GRID_OPTIONS;

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(GRID) {
            return vec![StepDef::objects("prompt.beam.grid").curves()];
        }
        let offered = [
            PROFILE,
            SECTION,
            WIDTH,
            DEPTH,
            JUSTIFICATION,
            ROLL,
            ELEVATION,
            LOAD_BEARING,
            "Undo",
        ];
        let points = clicks(cx);
        match points.as_slice() {
            [] => vec![StepDef::point("prompt.beam.start").offering(&offered)],
            [first] => vec![
                StepDef::point("prompt.beam.start"),
                StepDef::point("prompt.beam.end")
                    .from(*first)
                    .offering(&offered),
            ],
            _ => vec![
                StepDef::point("prompt.beam.start"),
                StepDef::point("prompt.beam.end"),
            ],
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(GRID) {
            return super::member_grid::grid_beams(cx);
        }
        let [first, second] = clicks(cx)[..] else {
            return Ok(Made::default());
        };
        let path = beam_path(cx, first, second);
        let add = beam_shapes(cx, path)?;
        if cx.previewing {
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        Ok(Made {
            add,
            message: Some(Message::new("done.beam")),
            ..Made::default()
        })
    }
}

/// A beam's path from two points: at its level plus the elevation, keeping the slope of the points.
/// Each point is as far above the first as it was, so a flat beam stays flat.
pub(super) fn beam_path(cx: &Context<'_>, first: Point, second: Point) -> [Point; 2] {
    let level = cx.doc.state().levels.current();
    // The beam's height above its level: its path is at the level plus this.
    let elevation = cx.number(ELEVATION);
    let lift = |p: Point| -> Point {
        let base = level.map_or(first[2], |l| l.elevation) + elevation;
        [p[0], p[1], base + (p[2] - first[2])]
    };
    [lift(first), lift(second)]
}

/// The shapes of one beam on a path: the object, or while previewing its solids and its line.
pub(super) fn beam_shapes(cx: &Context<'_>, path: [Point; 2]) -> Result<Vec<Shape>, Message> {
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let stored = stored_values(cx, &section(cx, unit, "Centre"));
    // The corner cuts are worked out from the geometry when built, and never stored.
    let values = member_cuts::with_corner_cuts(cx.doc, None, &path, &stored);
    let solids = members::solids(Kind::Beam, path, &values, unit)
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    if cx.previewing {
        // The beam's line, as a curve, so the preview shows in plan too.
        let mut add: Vec<Shape> = solids.into_iter().map(Shape::Body).collect();
        add.extend(Curve::line(path[0], path[1]).ok().map(Shape::Curve));
        return Ok(add);
    }
    let mut beam = OpoObject::new(BEAM_TYPE).with_input(PATH, path.to_vec());
    beam.values = stored;
    beam.level = level.map(|l| OnLevel {
        id: l.id,
        reaches_above: false,
    });
    Ok(vec![Shape::Opo(beam)])
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use curva_document::opo::PATH;
    use curva_kernel::Point;

    fn members(doc: &Document, opo_type: &str) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == opo_type)
            .cloned()
            .collect()
    }

    #[test]
    fn a_column_is_drawn_on_the_current_level_and_moves_with_it() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        doc.set_current_level(first);
        run(&mut doc, &["column", "2000,1000"]);
        let id = doc.state().objects.last().expect("the column").id;
        let column = members(&doc, "IfcColumn").remove(0);
        assert_eq!(column.level.map(|l| l.id), Some(first));
        assert_eq!(column.inputs["path"][0][2], 3000.0);
        doc.set_level_elevation(first, 3500.0);
        assert_eq!(members(&doc, "IfcColumn")[0].inputs["path"][0][2], 3500.0);
        assert!(doc.put_on_level(id, Some(ground)));
        assert_eq!(members(&doc, "IfcColumn")[0].inputs["path"][0][2], 0.0);
    }

    #[test]
    fn a_beam_is_drawn_on_the_current_level_and_moves_with_it() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        doc.set_current_level(first);
        run(&mut doc, &["beam", "0,0", "6000,0"]);
        let id = doc.state().objects.last().expect("the beam").id;
        let beam = members(&doc, "IfcBeam").remove(0);
        assert_eq!(beam.level.map(|l| l.id), Some(first));
        assert_eq!(beam.inputs["path"][0][2], 3000.0);
        doc.set_level_elevation(first, 3500.0);
        assert_eq!(members(&doc, "IfcBeam")[0].inputs["path"][0][2], 3500.0);
        assert!(doc.put_on_level(id, Some(ground)));
        assert_eq!(members(&doc, "IfcBeam")[0].inputs["path"][0][2], 0.0);
    }

    #[test]
    fn a_click_makes_a_column_that_stands_on_its_point() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["column", "2000,1000"]);
        assert!(!processor.is_running());
        let columns = members(&doc, "IfcColumn");
        assert_eq!(columns.len(), 1);
        assert_eq!(columns[0].inputs["path"][0], [2000.0, 1000.0, 0.0]);
        assert_eq!(columns[0].inputs["path"][1], [2000.0, 1000.0, 2700.0]);
        assert!(columns[0].built.is_some());
    }

    #[test]
    fn two_clicks_make_a_beam_between_them() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["beam", "0,0", "6000,0"]);
        assert!(!processor.is_running());
        let beams = members(&doc, "IfcBeam");
        assert_eq!(beams.len(), 1);
        assert_eq!(beams[0].inputs["path"][0], [0.0, 0.0, 0.0]);
        assert_eq!(beams[0].inputs["path"][1], [6000.0, 0.0, 0.0]);
        assert!(beams[0].built.is_some());
    }

    #[test]
    fn a_column_keeps_its_profile_and_height() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["column", "profile", "circle", "height", "4000", "0,0"],
        );
        let columns = members(&doc, "IfcColumn");
        assert_eq!(columns.len(), 1);
        assert_eq!(columns[0].values["profile_kind"], "circle");
        assert_eq!(columns[0].inputs["path"][1], [0.0, 0.0, 4000.0]);
    }

    /// Each corner is a justification of its own: top left is left across and top down.
    #[test]
    fn a_column_justified_at_a_corner_keeps_both_its_places() {
        let mut doc = Document::default();
        run(&mut doc, &["column", "justification", "top left", "0,0"]);
        let columns = members(&doc, "IfcColumn");
        assert_eq!(columns[0].values["justification_h"], "left");
        assert_eq!(columns[0].values["justification_v"], "top");
    }

    #[test]
    fn a_beam_keeps_its_justification() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["beam", "justification", "bottom", "0,0", "6000,0"],
        );
        let beams = members(&doc, "IfcBeam");
        assert_eq!(beams[0].values["justification_v"], "bottom");
    }

    fn beam_path(doc: &Document) -> [Point; 2] {
        let id = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|id| doc.opo_object(*id).is_some_and(|o| o.opo_type == BEAM_TYPE))
            .expect("a beam");
        let points = doc
            .opo_object(id)
            .and_then(|o| o.inputs.get(PATH))
            .expect("a path");
        [points[0], points[1]]
    }

    #[test]
    fn a_beam_with_an_elevation_stands_that_far_above_its_level() {
        let mut doc = Document::default();
        run(&mut doc, &["beam", "elevation", "2700", "0,0", "6000,0"]);
        let [a, b] = beam_path(&doc);
        assert!((a[2] - 2700.0).abs() < 1e-6);
        assert!((b[2] - 2700.0).abs() < 1e-6);
    }

    #[test]
    fn a_beam_without_an_elevation_is_where_it_was() {
        let mut doc = Document::default();
        run(&mut doc, &["beam", "0,0", "6000,0"]);
        let [a, b] = beam_path(&doc);
        assert!(a[2].abs() < 1e-6 && b[2].abs() < 1e-6);
    }

    #[test]
    fn a_sloped_beam_keeps_its_slope_with_the_elevation_added() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["beam", "elevation", "2700", "0,0,0", "6000,0,600"],
        );
        let [a, b] = beam_path(&doc);
        assert!((a[2] - 2700.0).abs() < 1e-6);
        assert!((b[2] - 3300.0).abs() < 1e-6);
    }

    #[test]
    fn a_column_takes_a_named_steel_section() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["column", "section", "IPE 300", "height", "4000", "0,0"],
        );
        let columns = members(&doc, "IfcColumn");
        assert_eq!(columns[0].values["section"], "IPE 300");
        assert_eq!(columns[0].values["profile_kind"], "i_section");
        assert!((columns[0].values["depth"].as_f64().unwrap() - 0.3).abs() < 1e-9);
        assert!((columns[0].values["flange_thickness"].as_f64().unwrap() - 0.0107).abs() < 1e-9);
    }
}
