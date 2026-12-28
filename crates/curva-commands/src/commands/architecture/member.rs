//! `Column` and `Beam` (spec `docs/specs/columns-and-beams.md`, step 2). `Column`: click where it
//! stands, and it reaches up `Height`, or to the level above with `ToLevelAbove`. `Beam`: click its
//! two ends. Both show the real member as it will be placed. Options: `Profile`, `Width`, `Depth`,
//! `Justification` (where the section sits on the line), `Rotation`, `Elevation`, `Load bearing`
//! and `Mirror`. The section is typed or the default; no style supplies it.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::member_cuts;
use curva_architecture::members::{self, BEAM_TYPE, COLUMN_TYPE, Kind, PROFILES, Section};
use curva_architecture::slabs::SLAB_TYPE;
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{Cover, OpoObject, PATH};
use curva_kernel::{Curve, Point};

const PROFILE: &str = "Profile";
const WIDTH: &str = "Width";
const DEPTH: &str = "Depth";
const HEIGHT: &str = "Height";
const JUSTIFICATION: &str = "Justification";
const ROLL: &str = "Rotation";
const ELEVATION: &str = "Elevation";
const LOAD_BEARING: &str = "Load bearing";
const MIRROR: &str = "Mirror";
const TO_LEVEL_ABOVE: &str = "ToLevelAbove";
/// Whether a slab or roof covers the column's top, picked after the point.
const COVERED: &str = "Covered";
/// How far the column's top goes past its cover's lowest height.
const EXTENSION: &str = "Extension";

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
    OptionDef::size(WIDTH, COLUMN_SIZE, false),
    OptionDef::size(DEPTH, COLUMN_SIZE, false),
    OptionDef::size(HEIGHT, COLUMN_HEIGHT, false),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::toggle(TO_LEVEL_ABOVE, true),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(MIRROR, false),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::toggle(COVERED, false),
    OptionDef::distance(EXTENSION, 0.0, true),
    OptionDef::undo(),
];

/// The options of a beam.
pub(super) const BEAM_OPTIONS: &[OptionDef] = &[
    OptionDef::name(PROFILE, "Rectangle"),
    OptionDef::size(WIDTH, BEAM_SIZE, false),
    OptionDef::size(DEPTH, BEAM_SIZE, false),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(LOAD_BEARING, true),
    // Each beam chooses its own mirror: the flip holds for this beam only, not the next one.
    OptionDef::this_run(MIRROR, false),
    OptionDef::undo(),
];

/// The section the options ask for, in OPO's terms. A name not in the lists keeps `default`'s.
fn section(cx: &Context<'_>, unit: f64, default: &str) -> Section {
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

/// The document's own profile that the Profile option names, if it names one.
fn own_profile<'a>(cx: &Context<'a>) -> Option<&'a curva_document::OwnProfile> {
    let typed = cx.name(PROFILE);
    cx.doc
        .own_profiles()
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(&typed))
}

/// The profile choices: the library's, then the names of the document's own profiles.
pub(super) fn choices_with_own(cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
    let mut list = choices(option)?;
    if option == PROFILE {
        list.extend(cx.doc.own_profiles().iter().map(|p| p.name.clone()));
    }
    Some(list)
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

/// The slab or roof that covers a column's top, when `Covered` is on and one was picked after the
/// point: its link, with the extension in the model's unit. Only a slab or a roof covers.
fn cover_of(cx: &Context<'_>) -> Result<Option<Cover>, Message> {
    if !cx.toggle(COVERED) {
        return Ok(None);
    }
    let Some(Value::Objects(ids)) = cx.values.get(1) else {
        return Ok(None);
    };
    let Some(&object) = ids.first() else {
        return Ok(None);
    };
    let covers = cx
        .doc
        .opo_object(object)
        .is_some_and(|o| o.opo_type == SLAB_TYPE);
    if !covers {
        return Err(Message::new("error.column.notslab"));
    }
    Ok(Some(Cover {
        object,
        extension: cx.number(EXTENSION),
    }))
}

impl Recipe for Column {
    const NAME: &'static str = "column";
    const OPTIONS: &'static [OptionDef] = COLUMN_OPTIONS;

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices_with_own(cx, option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // One click places it, as a door or a window is placed.
        let offered = [
            PROFILE,
            WIDTH,
            DEPTH,
            HEIGHT,
            TO_LEVEL_ABOVE,
            JUSTIFICATION,
            ROLL,
            LOAD_BEARING,
            COVERED,
            EXTENSION,
            "Undo",
            MIRROR,
        ];
        let mut steps = vec![StepDef::point("prompt.column.start").offering(&offered)];
        if cx.toggle(COVERED) {
            // With `Covered` on, the slab or roof that covers the top is picked after the point.
            steps.push(StepDef::objects("prompt.column.cover").one());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&click) = clicks(cx).first() else {
            return Ok(Made::default());
        };
        let unit = cx.doc.state().unit.millimetres();
        let level = cx.doc.state().levels.current();
        let mut base = click;
        // The base is at the level plus the elevation, as a beam's path is; a column with no level
        // stands at the point's height plus it.
        base[2] = level.map_or(click[2], |l| l.elevation) + cx.number(ELEVATION);
        // `ToLevelAbove` with a level above reaches it; otherwise the column is `Height` tall.
        // Points are in the model's unit, as the rest of the document's.
        let above = level.and_then(|l| cx.doc.state().levels.above(l.id));
        let to_level_above = cx.toggle(TO_LEVEL_ABOVE);
        let height = match (to_level_above, above, level) {
            (true, Some(above), Some(_)) => above.elevation - base[2],
            _ => cx.number(HEIGHT),
        };
        let top = [base[0], base[1], base[2] + height];
        let cover = cover_of(cx)?;
        // A covered column stands under its cover's underside on its axis, plus the extension. An
        // axis that misses a built cover keeps the column's height, and the command says so.
        let mut missed = false;
        let top = match cover {
            Some(c) => match cx.doc.cover_underside(c.object, base[0], base[1]) {
                Some(low) if low + c.extension > base[2] => [base[0], base[1], low + c.extension],
                Some(_) => top,
                None => {
                    missed = cx
                        .doc
                        .opo_object(c.object)
                        .is_some_and(|o| o.built.is_some());
                    top
                }
            },
            None => top,
        };
        let sec = section(cx, unit, "Centre");
        let values = sec.values();
        let own = own_profile(cx);
        let solids = match own {
            Some(profile) => {
                curva_architecture::own_body::solids_with(profile, [base, top], unit, &values)
            }
            None => members::solids(Kind::Column, [base, top], &values, unit),
        }
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        if cx.previewing {
            // The plan outline of the column: the outline of its built solids, so the preview shows
            // the real section, its notch and its holes, as the placed column does.
            let mut add: Vec<Shape> = solids.into_iter().map(Shape::Body).collect();
            let outline = curva_architecture::members::outline_curves(&add);
            add.extend(outline.into_iter().map(Shape::Curve));
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let mut column = OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![base, top]);
        column.values = values;
        column.own_profile = own.map(|profile| profile.id);
        column.cover = cover;
        column.level = level.map(|l| OnLevel {
            id: l.id,
            reaches_above: to_level_above,
        });
        Ok(Made {
            add: vec![Shape::Opo(column)],
            message: Some(Message::new(if missed {
                "done.column.missed"
            } else {
                "done.column"
            })),
            ..Made::default()
        })
    }
}

impl Recipe for Beam {
    const NAME: &'static str = "beam";
    const OPTIONS: &'static [OptionDef] = BEAM_OPTIONS;

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices_with_own(cx, option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let offered = [
            PROFILE,
            WIDTH,
            DEPTH,
            JUSTIFICATION,
            ROLL,
            ELEVATION,
            LOAD_BEARING,
            MIRROR,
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
    let stored = section(cx, unit, "Centre").values();
    // The corner cuts are worked out from the geometry when built, and never stored.
    let values = member_cuts::with_corner_cuts(cx.doc, None, &path, &stored);
    let own = own_profile(cx);
    let solids = match own {
        Some(profile) => curva_architecture::own_body::solids_with(profile, path, unit, &values),
        None => members::solids(Kind::Beam, path, &values, unit),
    }
    .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    if cx.previewing {
        // The beam's line, as a curve, so the preview shows in plan too.
        let mut add: Vec<Shape> = solids.into_iter().map(Shape::Body).collect();
        add.extend(Curve::line(path[0], path[1]).ok().map(Shape::Curve));
        return Ok(add);
    }
    let mut beam = OpoObject::new(BEAM_TYPE).with_input(PATH, path.to_vec());
    beam.values = stored;
    beam.own_profile = own.map(|profile| profile.id);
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
    use curva_architecture::slabs;
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_document::Document;
    use curva_document::Unit;
    use curva_document::opo::PATH;
    use curva_document::opo::{BOUNDARY, Kept, OpoObject};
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

    /// The span along `axis` of object `id`'s built copy, in the model's unit.
    fn span(built: &[curva_document::opo::Rebuilt], id: u64, axis: usize) -> f64 {
        let copy = built.iter().find(|r| r.object == id).expect("a built copy");
        let Some(curva_document::Shape::Body(body)) = copy.shapes.as_ref().map(|s| &s[0]) else {
            panic!("a member is a body");
        };
        let (lo, hi) = body.bounds().expect("bounds");
        hi[axis] - lo[axis]
    }

    /// A 3 m column and a 5 m beam drawn in a millimetre model and in a metre model. Drawn, the
    /// column is 0 to 3000 high and the beam 0 to 5000 long in mm (0 to 3 and 0 to 5 in metres),
    /// the points as the document keeps them. Rebuilt, and saved and reopened, they keep those.
    #[test]
    fn a_3_m_column_and_a_5_m_beam_drawn_keep_their_length_in_mm_and_metres() {
        for (unit, scale) in [(Unit::Millimetres, 1000.0), (Unit::Metres, 1.0)] {
            let mut doc = Document::default();
            doc.set_unit(unit, false);
            let height = (3.0 * scale).to_string();
            let beam_end = format!("{},0", 5.0 * scale);
            run(&mut doc, &["column", "height", height.as_str(), "0,0"]);
            run(&mut doc, &["beam", "0,0", beam_end.as_str()]);
            let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
            let (column, beam) = (
                members(&doc, "IfcColumn").remove(0),
                members(&doc, "IfcBeam").remove(0),
            );
            assert_eq!(column.inputs[PATH][1], [0.0, 0.0, 3.0 * scale], "{unit:?}");
            assert_eq!(beam.inputs[PATH][1], [5.0 * scale, 0.0, 0.0], "{unit:?}");
            // Saved as the file keeps a member, and reopened: the path is as drawn.
            let reopened = Kept::from_text(&Kept::of(&column, "member", None).to_text());
            let reopened = reopened.expect("reopened");
            assert_eq!(reopened.object.inputs[PATH][1], [0.0, 0.0, 3.0 * scale]);
            let built = curva_architecture::builder::rebuild(&doc, &ids);
            let (height_units, run_units) = (span(&built, ids[0], 2), span(&built, ids[1], 0));
            assert!(
                (height_units - 3.0 * scale).abs() < 1e-6 * scale,
                "{unit:?}: {height_units}"
            );
            assert!(
                (run_units - 5.0 * scale).abs() < 1e-6 * scale,
                "{unit:?}: {run_units}"
            );
        }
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

    /// A square cover of `side` at height `z` (a slab or a roof), built as the document builds it.
    fn cover(doc: &mut Document, kind: &str, side: f64, z: f64) -> u64 {
        curva_document::opo::set_builder(curva_architecture::builder::rebuild);
        let square = vec![
            [-side, -side, z],
            [side, -side, z],
            [side, side, z],
            [-side, side, z],
        ];
        let id = doc.add_opo(OpoObject::new(kind).with_input(BOUNDARY, square));
        doc.refresh_history();
        id
    }

    fn column_id(doc: &Document) -> u64 {
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == COLUMN_TYPE)
            })
            .expect("a column")
    }

    fn column_top(doc: &Document) -> f64 {
        members(doc, COLUMN_TYPE).remove(0).inputs[PATH][1][2]
    }

    #[test]
    fn a_column_under_a_slab_stops_at_the_slabs_underside_on_its_axis() {
        let mut doc = Document::default();
        let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
        let mut processor = run(&mut doc, &["column", "covered", "0,0"]);
        doc.select(&[plate]);
        processor.submit(&mut doc, "");
        let low = doc
            .cover_underside(plate, 0.0, 0.0)
            .expect("the slab is built under the axis");
        assert!(low < 3000.0 && low > 2500.0, "underside {low}");
        assert!((column_top(&doc) - low).abs() < 1e-6);
        let column = members(&doc, COLUMN_TYPE).remove(0);
        assert_eq!(column.cover.map(|c| c.object), Some(plate));
    }

    #[test]
    fn a_column_covered_by_something_that_is_not_a_slab_or_roof_is_not_made() {
        let mut doc = Document::default();
        run(&mut doc, &["column", "0,0"]);
        let id = column_id(&doc);
        doc.select(&[id]);
        run(&mut doc, &["column", "covered", "0,3000"]);
        assert_eq!(members(&doc, COLUMN_TYPE).len(), 1);
    }

    #[test]
    fn an_axis_that_misses_the_cover_keeps_the_columns_height() {
        let mut plain = Document::default();
        run(&mut plain, &["column", "5000,5000"]);
        let height = column_top(&plain);
        let mut doc = Document::default();
        let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
        let mut processor = run(&mut doc, &["column", "covered", "5000,5000"]);
        doc.select(&[plate]);
        processor.submit(&mut doc, "");
        assert!((column_top(&doc) - height).abs() < 1e-6);
        let column = members(&doc, COLUMN_TYPE).remove(0);
        assert_eq!(column.cover.map(|c| c.object), Some(plate));
    }

    #[test]
    fn in_a_metre_model_a_column_stops_under_its_cover_plus_the_extension() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let plate = cover(&mut doc, SLAB_TYPE, 1.0, 2.6);
        let mut processor = run(&mut doc, &["column", "covered", "extension", "0.05", "0,0"]);
        doc.select(&[plate]);
        processor.submit(&mut doc, "");
        let low = doc
            .cover_underside(plate, 0.0, 0.0)
            .expect("the slab is built under the axis");
        assert!(low < 2.6 && low > 2.3, "underside {low}");
        let cover = members(&doc, COLUMN_TYPE).remove(0).cover.expect("covered");
        assert!((cover.extension - 0.05).abs() < 1e-9);
        assert!((column_top(&doc) - (low + 0.05)).abs() < 1e-9);
    }

    #[test]
    fn a_copied_column_keeps_its_cover_only_when_the_cover_is_copied_too() {
        let mut doc = Document::default();
        let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
        let mut processor = run(&mut doc, &["column", "covered", "0,0"]);
        doc.select(&[plate]);
        processor.submit(&mut doc, "");
        let column = column_id(&doc);
        let copies = doc.copy(&[column, plate], [5000.0, 0.0, 0.0]);
        let new_column = copies
            .iter()
            .copied()
            .find(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == COLUMN_TYPE)
            })
            .expect("the copied column");
        let new_plate = copies
            .iter()
            .copied()
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == SLAB_TYPE))
            .expect("the copied slab");
        let linked = doc.opo_object(new_column).and_then(|o| o.cover);
        assert_eq!(linked.map(|c| c.object), Some(new_plate));
        let alone = doc.copy(&[column], [9000.0, 0.0, 0.0]);
        let unlinked = doc.opo_object(alone[0]).and_then(|o| o.cover);
        assert_eq!(unlinked, None);
    }

    #[test]
    fn a_deleted_cover_unlinks_its_column_which_keeps_its_top_until_undo() {
        let mut doc = Document::default();
        let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
        let mut processor = run(&mut doc, &["column", "covered", "extension", "50", "0,0"]);
        doc.select(&[plate]);
        processor.submit(&mut doc, "");
        let column = column_id(&doc);
        let top = column_top(&doc);
        let before = doc.state().clone();
        doc.remove(&[plate]);
        doc.refresh_history();
        doc.record_change(before);
        let gone = doc.opo_object(column).expect("the column stays");
        assert_eq!(gone.cover, None);
        assert!((column_top(&doc) - top).abs() < 1e-6);
        assert!(doc.undo());
        let back = doc.opo_object(column).and_then(|o| o.cover);
        assert_eq!(back.map(|c| c.object), Some(plate));
    }

    #[test]
    fn raising_the_slab_moves_its_column_and_one_undo_puts_it_back() {
        let mut doc = Document::default();
        let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
        let mut processor = run(&mut doc, &["column", "covered", "0,0"]);
        doc.select(&[plate]);
        processor.submit(&mut doc, "");
        let before_top = column_top(&doc);
        let before = doc.state().clone();
        doc.edit_opo(plate, |o| o.values = slabs::values("top", 500.0));
        doc.refresh_history();
        doc.record_change(before);
        assert!((column_top(&doc) - before_top - 500.0).abs() < 1e-6);
        assert!(doc.undo());
        assert!((column_top(&doc) - before_top).abs() < 1e-6);
    }

    #[test]
    fn a_200_mm_slab_with_its_top_at_3000_stops_the_column_at_2800() {
        let mut doc = Document::default();
        let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
        doc.edit_opo(plate, |o| o.values = slabs::bare_concrete("top", 0.0, 0.2));
        doc.refresh_history();
        let mut processor = run(&mut doc, &["column", "covered", "0,0"]);
        doc.select(&[plate]);
        processor.submit(&mut doc, "");
        assert!(
            (column_top(&doc) - 2800.0).abs() < 1e-6,
            "top {}",
            column_top(&doc)
        );
    }

    #[test]
    fn a_slab_aligned_by_its_bottom_at_3000_stops_the_column_at_3000() {
        let mut doc = Document::default();
        let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
        doc.edit_opo(plate, |o| {
            o.values = slabs::bare_concrete("bottom", 0.0, 0.2)
        });
        doc.refresh_history();
        let mut processor = run(&mut doc, &["column", "covered", "0,0"]);
        doc.select(&[plate]);
        processor.submit(&mut doc, "");
        assert!(
            (column_top(&doc) - 3000.0).abs() < 1e-6,
            "top {}",
            column_top(&doc)
        );
    }
}

/// The shapes of one curved beam, from its three points: start, middle and end. Its path is the
/// chord between the ends, and the arc is kept beside it as the beam's stored curve, so an older
/// Curva shows a straight beam between the same ends and this one builds the arc.
pub(super) fn beam_arc_shapes(
    cx: &Context<'_>,
    [start, through, end]: [Point; 3],
) -> Result<Vec<Shape>, Message> {
    let path = beam_path(cx, start, end);
    // beam_path lifts every point by one shift, so the middle point takes the same shift.
    let shift = path[0][2] - start[2];
    let through = [through[0], through[1], through[2] + shift];
    let mut shapes = beam_shapes(cx, path)?;
    if !cx.previewing {
        for shape in shapes.iter_mut() {
            if let Shape::Opo(beam) = shape {
                if beam.opo_type == BEAM_TYPE {
                    beam.curves.insert(
                        PATH.to_owned(),
                        vec![curva_document::loops::StoredEdge::Arc {
                            start: path[0],
                            through,
                            end: path[1],
                        }],
                    );
                }
            }
        }
    }
    Ok(shapes)
}
