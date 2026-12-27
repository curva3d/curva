//! `Column` and `Beam` (spec `docs/specs/columns-and-beams.md`, step 2). `Column`: click where it
//! stands, and it reaches up `Height`, or to the level above with `ToLevelAbove`. `Beam`: click its
//! two ends. Both show the real member as it will be placed. Options: `Profile`, `Width`, `Depth`,
//! `Justification` (where the section sits on the line), `Rotation`, `Elevation`, `Load bearing`
//! and `Mirror`. The section is typed or the default; no style supplies it.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::member_cuts;
use curva_architecture::members::{self, BEAM_TYPE, COLUMN_TYPE, Kind, Section};
use curva_architecture::roofs::ROOF_TYPE;
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::steel_sections;
use curva_document::levels::OnLevel;
use curva_document::opo::{Cover, OpoObject, PATH};
use curva_document::{Document, Shape};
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
/// A beam's cut at its start and at its end: square to the axis, plumb or level.
const START_CUT: &str = "Start cut";
const END_CUT: &str = "End cut";
const SECTION: &str = "Section";
const TO_LEVEL_ABOVE: &str = "ToLevelAbove";
/// Whether a slab or roof covers the column's top, picked after the point.
const COVERED: &str = "Covered";
/// How far the column's top goes past its cover's lowest height.
const EXTENSION: &str = "Extension";
const OFFSET_X: &str = "OffsetX";
const OFFSET_Y: &str = "OffsetY";
/// The mark drawn at a column's insert point in plan, and the marks it can take. `None` draws none.
const MARK: &str = "InsertMark";
const MARKS: [&str; 4] = ["None", "Axes", "Cross", "Circle"];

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
    OptionDef::distance(WIDTH, COLUMN_SIZE, false),
    OptionDef::distance(DEPTH, COLUMN_SIZE, false),
    OptionDef::distance(HEIGHT, COLUMN_HEIGHT, false),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::toggle(MIRROR, false),
    OptionDef::signed_distance(OFFSET_X, 0.0),
    OptionDef::signed_distance(OFFSET_Y, 0.0),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::name(PROFILE, "Rectangle"),
    OptionDef::name(SECTION, ""),
    OptionDef::toggle(TO_LEVEL_ABOVE, true),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::toggle(COVERED, false),
    OptionDef::distance(EXTENSION, 0.0, true),
    OptionDef::name(MARK, "None"),
    OptionDef::undo(),
];

/// The options of a beam, shared by `Beam` and `BeamFromCurves`.
pub(super) const BEAM_OPTIONS: &[OptionDef] = &[
    OptionDef::distance(WIDTH, BEAM_SIZE, false),
    OptionDef::distance(DEPTH, BEAM_SIZE, false),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::toggle(MIRROR, false),
    OptionDef::name(START_CUT, "Square"),
    OptionDef::name(END_CUT, "Square"),
    OptionDef::signed_distance(OFFSET_X, 0.0),
    OptionDef::signed_distance(OFFSET_Y, 0.0),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::name(PROFILE, "Rectangle"),
    OptionDef::name(SECTION, ""),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(LOAD_BEARING, true),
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

/// The values a member is stored with: a named standard section's own values when one is typed,
/// else the typed sizes.
fn stored_values(cx: &Context<'_>, sec: &Section) -> serde_json::Map<String, serde_json::Value> {
    let mut values = sec.values();
    if let Some(steel) = steel_sections::by_name(&cx.name(SECTION)) {
        values.extend(steel_sections::member_values(steel));
    }
    values
}

/// A beam's cut as the newest beam reads it, from the option's typed name. Only square, vertical
/// and horizontal are offered; anything else is square.
fn cut_word(cx: &Context<'_>, option: &str) -> &'static str {
    match cx.name(option).to_ascii_lowercase().as_str() {
        "vertical" => "vertical",
        "horizontal" => "horizontal",
        _ => "square",
    }
}

/// The profile and justification choices, for the options that have a list.
pub(super) fn choices(option: &str) -> Option<Vec<String>> {
    match option {
        MARK => Some(MARKS.iter().map(|name| (*name).to_owned()).collect()),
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

/// The profile names, as the command lists them.
pub(crate) fn profile_names() -> Vec<String> {
    PROFILES.iter().map(|(n, _)| (*n).to_owned()).collect()
}

/// The justification names, as the command lists them.
pub(crate) fn justification_names() -> Vec<String> {
    JUSTIFICATIONS
        .iter()
        .map(|(n, _)| (*n).to_owned())
        .collect()
}

/// The profile kind OPO stores for a profile name.
pub(crate) fn profile_kind(name: &str) -> Option<&'static str> {
    PROFILES
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, kind)| *kind)
}

/// The profile name for a stored profile kind.
pub(crate) fn profile_name(kind: &str) -> Option<&'static str> {
    PROFILES.iter().find(|(_, k)| *k == kind).map(|(n, _)| *n)
}

/// The (horizontal, vertical) justification OPO stores for a justification name.
pub(crate) fn justification_pair(name: &str) -> Option<(&'static str, &'static str)> {
    JUSTIFICATIONS
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, pair)| *pair)
}

/// The justification name for a stored (horizontal, vertical) pair.
pub(crate) fn justification_name(h: &str, v: &str) -> Option<&'static str> {
    JUSTIFICATIONS
        .iter()
        .find(|(_, (ph, pv))| *ph == h && *pv == v)
        .map(|(n, _)| *n)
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
        .is_some_and(|o| o.opo_type == SLAB_TYPE || o.opo_type == ROOF_TYPE);
    if !covers {
        return Err(Message::new("error.column.notslab"));
    }
    Ok(Some(Cover {
        object,
        extension: cx.number(EXTENSION),
    }))
}

/// A default length in the model's unit. The defaults are in millimetres, so a metre model starts at
/// 0.3 m, not 300 m. Options with no length default give None.
fn default_length(doc: &Document, option: &str, size: f64, height: f64) -> Option<f64> {
    let mm = doc.state().unit.millimetres();
    match option {
        WIDTH | DEPTH => Some(size / mm),
        HEIGHT => Some(height / mm),
        _ => None,
    }
}

/// Each point the run has been given, with the index of its answer.
fn placed_points(cx: &Context<'_>) -> Vec<(usize, Point)> {
    cx.values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.point().map(|p| (i, p)))
        .collect()
}

/// One column at `click`, from the options as they stand: its base at the level plus the elevation,
/// its height or its reach to the level above, and its cover's underside when one is given. Also
/// says whether a built cover was missed, so the command can say so. A preview gives its solids and
/// its plan outline instead of the column.
fn column_at(
    cx: &Context<'_>,
    click: Point,
    cover: Option<Cover>,
    previewing: bool,
) -> Result<(Vec<Shape>, bool), Message> {
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let mut base = click;
    base[2] = level.map_or(click[2], |l| l.elevation) + cx.number(ELEVATION);
    base[0] += cx.number(OFFSET_X);
    base[1] += cx.number(OFFSET_Y);
    let above = level.and_then(|l| cx.doc.state().levels.above(l.id));
    // A typed Height replaces following the level above, as it does for a wall; turn the option
    // off to use it, or leave Height out to follow the level again.
    let to_level_above = cx.toggle(TO_LEVEL_ABOVE) && !cx.typed(HEIGHT);
    let height = match (to_level_above, above, level) {
        (true, Some(above), Some(_)) => above.elevation - base[2],
        _ => cx.number(HEIGHT),
    };
    let top = [base[0], base[1], base[2] + height];
    // A covered column stands under its cover's underside on its axis, plus the extension. An axis
    // that misses a built cover keeps the column's height, and the command says so.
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
    let values = stored_values(cx, &section(cx, unit, "Centre"));
    let solids = members::solids(Kind::Column, [base, top], &values, unit)
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    if previewing {
        // The plan outline of the column, as a curve, so the preview shows in plan too. The
        // section's width and depth are in millimetres; the outline is in the model's unit.
        let sec = section(cx, unit, "Centre");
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
        return Ok((add, missed));
    }
    let mut column = OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![base, top]);
    column.values = values;
    let mark = cx.name(MARK).to_lowercase();
    if mark != "none" {
        column
            .values
            .insert("insert_mark".into(), serde_json::Value::String(mark));
    }
    column.cover = cover;
    column.level = level.map(|l| OnLevel {
        id: l.id,
        reaches_above: to_level_above,
    });
    Ok((vec![Shape::Opo(column)], missed))
}

impl Recipe for Column {
    const NAME: &'static str = "column";
    const OPTIONS: &'static [OptionDef] = COLUMN_OPTIONS;
    fn default_number(doc: &Document, _values: &[Value], option: &str) -> Option<f64> {
        default_length(doc, option, COLUMN_SIZE, COLUMN_HEIGHT)
    }

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // Each click places a column, and the command goes on until Enter, as a wall's run does. With
        // `Covered` on, one column is placed: its point, then the slab or roof that covers its top.
        let offered = [
            PROFILE,
            SECTION,
            WIDTH,
            DEPTH,
            HEIGHT,
            STYLE,
            SIZE,
            JUSTIFICATION,
            ROLL,
            LOAD_BEARING,
            COVERED,
            EXTENSION,
            "Undo",
            MIRROR,
        ];
        // ToLevelAbove is offered only with a level above to reach, as Wall offers it.
        let offered = super::wall::with_above(cx, &offered);
        if cx.toggle(COVERED) {
            return vec![
                StepDef::point("prompt.column.start").offering(&offered),
                StepDef::objects("prompt.column.cover").one(),
            ];
        }
        point_run(cx, "prompt.column.start", "prompt.column.start", 1)
            .into_iter()
            .map(|step| step.offering(&offered))
            .collect()
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let points = placed_points(cx);
        if points.is_empty() {
            return if cx.previewing {
                Ok(Made::default())
            } else {
                Err(Message::new("error.column.point"))
            };
        }
        let cover = cover_of(cx)?;
        let mut add = Vec::new();
        let mut missed = false;
        for (index, click) in points {
            // Each column keeps the options it was placed with, so a later change leaves it as it was.
            let (shapes, skipped) = column_at(&cx.at_answer(index), click, cover, cx.previewing)?;
            add.extend(shapes);
            missed |= skipped;
        }
        if cx.previewing {
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        Ok(Made {
            add,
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
    fn default_number(doc: &Document, _values: &[Value], option: &str) -> Option<f64> {
        default_length(doc, option, BEAM_SIZE, 0.0)
    }

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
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
        // A beam is a start and then an end, and the next start comes after each beam, until Enter.
        let points = clicks(cx);
        let kind = |i: usize| {
            if i % 2 == 0 {
                "prompt.beam.start"
            } else {
                "prompt.beam.end"
            }
        };
        let mut steps: Vec<StepDef> = (0..points.len())
            .map(|i| {
                let step = StepDef::point(kind(i));
                if i % 2 == 1 {
                    step.from(points[i - 1])
                } else {
                    step
                }
            })
            .collect();
        let next = points.len();
        let mut step = StepDef::point(kind(next));
        if next % 2 == 1 {
            step = step.from(points[next - 1]);
        }
        if next >= 2 && next % 2 == 0 {
            step = step.optional();
        }
        steps.push(step.offering(&offered));
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        // Each pair of points is one beam, made with the options its end was given with, so a later
        // change leaves it as it was. A start left without its end makes nothing.
        let points = placed_points(cx);
        if points.len() < 2 {
            return if cx.previewing {
                Ok(Made::default())
            } else {
                Err(Message::new("error.beam.points"))
            };
        }
        let mut add = Vec::new();
        for pair in points.chunks_exact(2) {
            let (first, second) = (pair[0].1, pair[1].1);
            let at = cx.at_answer(pair[1].0);
            add.extend(beam_shapes(&at, beam_path(&at, first, second))?);
        }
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
    // The two offsets move the beam across the plan, both of its ends alike.
    let (dx, dy) = (cx.number(OFFSET_X), cx.number(OFFSET_Y));
    let shift = |p: Point| -> Point { [p[0] + dx, p[1] + dy, p[2]] };
    [shift(lift(first)), shift(lift(second))]
}

/// The shapes of one beam on a path: the object, or while previewing its solids and its line.
pub(super) fn beam_shapes(cx: &Context<'_>, path: [Point; 2]) -> Result<Vec<Shape>, Message> {
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let mut stored = stored_values(cx, &section(cx, unit, "Centre"));
    // A new beam takes the newest object and its cuts, which the object reads by these names.
    stored.extend(members::newest_values(Kind::Beam));
    stored.extend(members::cut_values(
        cut_word(cx, START_CUT),
        cut_word(cx, END_CUT),
    ));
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
#[path = "member_tests.rs"]
mod tests;
