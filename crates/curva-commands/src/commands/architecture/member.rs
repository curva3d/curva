//! `Column` and `Beam` (spec `docs/specs/columns-and-beams.md`, step 2). `Column`: click where it
//! stands, and it reaches up `Height`, or to the level above with `ToLevelAbove`. `Beam`: click its
//! two ends. Both show the real member as it will be placed. Options: `Profile`, `Width`, `Depth`,
//! `Justification` (where the section sits on the line), `Rotation`, `Elevation`, `Load bearing`
//! and `Mirror`. The section is typed or the default; no style supplies it.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::member_cuts;
use curva_architecture::member_guides;
use curva_architecture::members::{self, BEAM_TYPE, COLUMN_TYPE, Kind, Section};
use curva_architecture::roofs::ROOF_TYPE;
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
/// Whether the column goes at each crossing of the guides picked, instead of at a click.
const ON_GUIDES: &str = "OnGuides";
/// Two columns' axes this close, in millimetres, are one column.
const SAME_SPOT_MM: f64 = 5.0;
/// How far the column's top goes past its cover's lowest height.
const EXTENSION: &str = "Extension";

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
    OptionDef::distance(WIDTH, COLUMN_SIZE, false),
    OptionDef::distance(DEPTH, COLUMN_SIZE, false),
    OptionDef::distance(HEIGHT, COLUMN_HEIGHT, false),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::toggle(TO_LEVEL_ABOVE, true),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(MIRROR, false),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::toggle(COVERED, false),
    OptionDef::distance(EXTENSION, 0.0, true),
    OptionDef::toggle(ON_GUIDES, false),
    OptionDef::undo(),
];

/// The options of a beam, shared by `Beam` and `BeamFromCurves`.
pub(super) const BEAM_OPTIONS: &[OptionDef] = &[
    OptionDef::name(PROFILE, "Rectangle"),
    OptionDef::distance(WIDTH, BEAM_SIZE, false),
    OptionDef::distance(DEPTH, BEAM_SIZE, false),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::toggle(MIRROR, false),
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
        .is_some_and(|o| o.opo_type == SLAB_TYPE || o.opo_type == ROOF_TYPE);
    if !covers {
        return Err(Message::new("error.column.notslab"));
    }
    Ok(Some(Cover {
        object,
        extension: cx.number(EXTENSION),
    }))
}

/// Adds the straight segments of `curve` to `out`. A polyline gives every one of its segments,
/// a closing one included, so a polyline of two points counts too. A curve that is not straight
/// adds none.
fn straight_pieces(curve: &Curve, out: &mut Vec<[Point; 2]>) {
    match curve {
        Curve::Line { start, end } => out.push([*start, *end]),
        Curve::Polyline { points, closed } => {
            out.extend(points.windows(2).map(|pair| [pair[0], pair[1]]));
            if *closed && points.len() > 2 {
                out.push([points[points.len() - 1], points[0]]);
            }
        }
        Curve::Compound { segments } => {
            for segment in segments {
                straight_pieces(segment, out);
            }
        }
        _ => {}
    }
}

/// The straight pieces of a guide, in the model's unit. A curve that is not straight gives none.
fn guide_pieces(doc: &curva_document::Document, id: u64) -> Vec<[Point; 2]> {
    let Some(object) = doc.state().objects.iter().find(|o| o.id == id) else {
        return Vec::new();
    };
    let Shape::Curve(curve) = &object.shape else {
        return Vec::new();
    };
    let mut pieces = Vec::new();
    straight_pieces(curve, &mut pieces);
    pieces
}

/// `OnGuides`: one column at each crossing of the guides picked, all made as one step. A crossing
/// that already has a column is skipped. `Covered` does not apply here.
fn on_guides(cx: &Context<'_>) -> Result<Made, Message> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return Ok(Made::default());
    };
    if cx.previewing {
        return Ok(Made::default());
    }
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let base_z = level.map_or(0.0, |l| l.elevation) + cx.number(ELEVATION);
    let above = level.and_then(|l| cx.doc.state().levels.above(l.id));
    let to_level_above = cx.toggle(TO_LEVEL_ABOVE);
    let height = match (to_level_above, above, level) {
        (true, Some(above), Some(_)) => above.elevation - base_z,
        _ => cx.number(HEIGHT),
    };
    let pieces: Vec<[Point; 2]> = ids
        .iter()
        .flat_map(|&id| guide_pieces(cx.doc, id))
        .collect();
    let tol = SAME_SPOT_MM / unit;
    let standing: Vec<[f64; 2]> = cx
        .doc
        .state()
        .objects
        .iter()
        .filter_map(|o| cx.doc.opo_object(o.id))
        .filter(|o| o.opo_type == COLUMN_TYPE)
        .filter_map(|o| {
            o.inputs
                .get(PATH)
                .and_then(|p| p.first())
                .map(|p| [p[0], p[1]])
        })
        .collect();
    let values = section(cx, unit, "Centre").values();
    let mut add = Vec::new();
    for at in member_guides::crossings(&pieces, tol) {
        if standing
            .iter()
            .any(|q| (q[0] - at[0]).hypot(q[1] - at[1]) <= tol)
        {
            continue;
        }
        let base = [at[0], at[1], base_z];
        let top = [at[0], at[1], base_z + height];
        let mut column = OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![base, top]);
        column.values = values.clone();
        column.level = level.map(|l| OnLevel {
            id: l.id,
            reaches_above: to_level_above,
        });
        add.push(Shape::Opo(column));
    }
    if add.is_empty() {
        return Err(Message::new("error.column.nocrossing"));
    }
    let made = add.len();
    Ok(Made {
        add,
        message: Some(Message::with("done.column.guides", vec![made.to_string()])),
        ..Made::default()
    })
}

impl Recipe for Column {
    const NAME: &'static str = "column";
    const OPTIONS: &'static [OptionDef] = COLUMN_OPTIONS;

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // With `OnGuides`, the guides are picked instead of a click: a column at each crossing.
        if cx.toggle(ON_GUIDES) {
            return vec![StepDef::objects("prompt.column.guides").at_least(1)];
        }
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
            ON_GUIDES,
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
        if cx.toggle(ON_GUIDES) {
            return on_guides(cx);
        }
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

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(option)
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
