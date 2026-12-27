//! `Column` and `Beam` (spec `docs/specs/columns-and-beams.md`, step 2). `Column`: click where it
//! stands, and it reaches up `Height`, or to the level above with `ToLevelAbove`. `Beam`: click its
//! two ends. Both show the real member as it will be placed. Options: `Profile`, `Width`, `Depth`,
//! `Justification` (where the section sits on the line), `Rotation`, `Elevation`, `Load bearing`
//! and `Mirror`. `Style` and `Size` take the section from a style of the kind: a typed value wins over
//! the style, and the style over the default.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::member_cuts;
use curva_architecture::members::{self, BEAM_TYPE, COLUMN_TYPE, Kind, Section};
use curva_architecture::roofs::ROOF_TYPE;
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::steel_sections;
use curva_document::levels::OnLevel;
use curva_document::opo::{Cover, OpoObject, PATH, StyleRef};
use curva_document::{Document, ObjectSize, ObjectStyle, Shape};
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
const SECTION: &str = "Section";
const TO_LEVEL_ABOVE: &str = "ToLevelAbove";
/// Whether a slab or roof covers the column's top, picked after the point.
const COVERED: &str = "Covered";
/// How far the column's top goes past its cover's lowest height.
const EXTENSION: &str = "Extension";
const OFFSET_X: &str = "OffsetX";
const OFFSET_Y: &str = "OffsetY";
/// The style the member takes its section from, and the named size of that style.
const STYLE: &str = "Style";
const SIZE: &str = "Size";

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
    OptionDef::name(STYLE, ""),
    OptionDef::name(SIZE, ""),
    OptionDef::undo(),
];

/// The options of a beam, shared by `Beam` and `BeamFromCurves`.
pub(super) const BEAM_OPTIONS: &[OptionDef] = &[
    OptionDef::distance(WIDTH, BEAM_SIZE, false),
    OptionDef::distance(DEPTH, BEAM_SIZE, false),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::toggle(MIRROR, false),
    OptionDef::signed_distance(OFFSET_X, 0.0),
    OptionDef::signed_distance(OFFSET_Y, 0.0),
    OptionDef::distance(ELEVATION, 0.0, true),
    OptionDef::name(PROFILE, "Rectangle"),
    OptionDef::name(SECTION, ""),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::name(STYLE, ""),
    OptionDef::name(SIZE, ""),
    OptionDef::undo(),
];

/// The section the options ask for, in OPO's terms. A name not in the lists keeps `default`'s.
fn section(cx: &Context<'_>, unit: f64, default: &str, member: &str) -> Section {
    let style = style_named(cx, member);
    let size = style.as_ref().and_then(|s| named_size_of(cx, s));
    // A typed profile wins, then the style's profile, then the default.
    let typed = PROFILES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&cx.name(PROFILE)))
        .map(|(_, opo)| *opo);
    let styled = style
        .as_ref()
        .and_then(|s| s.values.get("profile_kind"))
        .and_then(|kind| kind.as_str())
        .and_then(|kind| PROFILES.iter().find(|(_, opo)| *opo == kind))
        .map(|(_, opo)| *opo);
    let profile = if cx.typed(PROFILE) {
        typed
    } else {
        styled.or(typed)
    }
    .unwrap_or("rectangle");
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
    // A typed width or depth wins; else the named size's; else the default number.
    let width = match &size {
        Some(s) if !cx.typed(WIDTH) => s.width,
        _ => cx.number(WIDTH) * unit,
    };
    let depth = match &size {
        Some(s) if !cx.typed(DEPTH) => s.height,
        _ => cx.number(DEPTH) * unit,
    };
    let taken = style
        .as_ref()
        .map(|s| members::taken_from_style(s, size.as_ref()))
        .unwrap_or_default();
    Section {
        profile,
        width,
        depth,
        justification_h,
        justification_v,
        roll: cx.number(ROLL),
        load_bearing: cx.toggle(LOAD_BEARING),
        mirror: cx.toggle(MIRROR),
        taken,
    }
}

/// The style of this member's kind that the `Style` option names, if the document has it.
fn style_named(cx: &Context<'_>, member: &str) -> Option<ObjectStyle> {
    let name = cx.name(STYLE);
    if name.is_empty() {
        return None;
    }
    cx.doc
        .object_styles()
        .iter()
        .find(|s| s.kind == member && s.name == name)
        .cloned()
}

/// The named size the options ask for, of `style`, if it has one.
fn named_size_of(cx: &Context<'_>, style: &ObjectStyle) -> Option<ObjectSize> {
    let wanted = cx.name(SIZE);
    style.sizes.iter().find(|s| s.name == wanted).cloned()
}

/// The style an object made now takes: the style the options name, with the size when the style
/// has it, and no size otherwise.
fn style_ref(cx: &Context<'_>, member: &str) -> Option<StyleRef> {
    let style = style_named(cx, member)?;
    let wanted = cx.name(SIZE);
    let size = style
        .sizes
        .iter()
        .any(|s| s.name == wanted)
        .then_some(wanted);
    Some(StyleRef {
        name: style.name,
        size,
    })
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

/// The choices of an option for this member's kind: the styles of the kind for `Style`, the named
/// sizes of the style named for `Size`, and the lists of `choices` for the rest.
fn choices_for(cx: &Context<'_>, member: &str, option: &str) -> Option<Vec<String>> {
    match option {
        STYLE => Some(
            cx.doc
                .object_styles()
                .iter()
                .filter(|s| s.kind == member)
                .map(|s| s.name.clone())
                .collect(),
        ),
        SIZE => Some(
            style_named(cx, member)
                .map(|s| s.sizes.into_iter().map(|z| z.name).collect())
                .unwrap_or_default(),
        ),
        _ => choices(option),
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

impl Recipe for Column {
    const NAME: &'static str = "column";
    const OPTIONS: &'static [OptionDef] = COLUMN_OPTIONS;
    fn default_number(doc: &Document, _values: &[Value], option: &str) -> Option<f64> {
        default_length(doc, option, COLUMN_SIZE, COLUMN_HEIGHT)
    }

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices_for(cx, "column", option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // One click places it, as a door or a window is placed; a second turns it to face the point.
        let offered = [
            PROFILE,
            SECTION,
            WIDTH,
            DEPTH,
            HEIGHT,
            STYLE,
            SIZE,
            TO_LEVEL_ABOVE,
            JUSTIFICATION,
            ROLL,
            LOAD_BEARING,
            COVERED,
            EXTENSION,
            "Undo",
            MIRROR,
        ];
        let placed = clicks(cx);
        if placed.is_empty() {
            return vec![StepDef::point("prompt.column.start").offering(&offered)];
        }
        let mut steps = vec![StepDef::point("prompt.column.start")];
        if placed.len() == 1 {
            steps.push(
                StepDef::point("prompt.column.turn")
                    .from(placed[0])
                    .optional()
                    .offering(&offered),
            );
        }
        if cx.toggle(COVERED) {
            // With `Covered` on, the slab or roof that covers the top is picked after the point.
            steps.push(StepDef::objects("prompt.column.cover").one());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let placed = clicks(cx);
        let Some(&click) = placed.first() else {
            return if cx.previewing {
                Ok(Made::default())
            } else {
                Err(Message::new("error.column.point"))
            };
        };
        let unit = cx.doc.state().unit.millimetres();
        let level = cx.doc.state().levels.current();
        let mut base = click;
        // The base is at the level plus the elevation, as a beam's path is; a column with no level
        // stands at the point's height plus it.
        base[2] = level.map_or(click[2], |l| l.elevation) + cx.number(ELEVATION);
        // The offsets move the column across the plan from its point, in the model's unit.
        base[0] += cx.number(OFFSET_X);
        base[1] += cx.number(OFFSET_Y);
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
        let mut sec = section(cx, unit, "Centre", "column");
        // The second click turns the column: its rotation is the angle from its place to that point.
        if let Some(to) = placed.get(1) {
            sec.roll += (to[1] - click[1]).atan2(to[0] - click[0]).to_degrees();
        }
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
        column.style = style_ref(cx, "column");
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
    fn default_number(doc: &Document, _values: &[Value], option: &str) -> Option<f64> {
        default_length(doc, option, BEAM_SIZE, 0.0)
    }

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices_for(cx, "beam", option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let offered = [
            PROFILE,
            SECTION,
            WIDTH,
            DEPTH,
            JUSTIFICATION,
            ROLL,
            STYLE,
            SIZE,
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
            return if cx.previewing {
                Ok(Made::default())
            } else {
                Err(Message::new("error.beam.points"))
            };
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
    // The two offsets move the beam across the plan, both of its ends alike.
    let (dx, dy) = (cx.number(OFFSET_X), cx.number(OFFSET_Y));
    let shift = |p: Point| -> Point { [p[0] + dx, p[1] + dy, p[2]] };
    [shift(lift(first)), shift(lift(second))]
}

/// The shapes of one beam on a path: the object, or while previewing its solids and its line.
pub(super) fn beam_shapes(cx: &Context<'_>, path: [Point; 2]) -> Result<Vec<Shape>, Message> {
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let stored = stored_values(cx, &section(cx, unit, "Centre", "beam"));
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
    beam.style = style_ref(cx, "beam");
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
