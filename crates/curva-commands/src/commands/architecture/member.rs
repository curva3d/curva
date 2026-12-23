//! `Column` and `Beam` (spec `docs/specs/columns-and-beams.md`, step 2). `Column`: click where it
//! stands, and it reaches up `Height`, or to the level above with `ToLevelAbove`. `Beam`: click its
//! two ends. Both show the real member as it will be placed. Options: `Profile`, `Width`, `Depth`,
//! `Justification` (where the section sits on the line) and `Rotation`.

use crate::Message;
use crate::recipe::Value;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::member_cuts;
use curva_architecture::members::{self, BEAM_TYPE, COLUMN_TYPE, Kind, Section};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{BOUNDARY, Cover, OpoObject, PATH, StyleRef};
use curva_document::{ObjectSize, ObjectStyle};
use curva_kernel::{Curve, Point};

const PROFILE: &str = "Profile";
/// Whether the column's top is covered by a slab: the slab is picked after the point.
const COVERED: &str = "Covered";
/// How far the cut goes past the column's section, in the model's unit.
const EXTENSION: &str = "Extension";
const WIDTH: &str = "Width";
const DEPTH: &str = "Depth";
const HEIGHT: &str = "Height";
const JUSTIFICATION: &str = "Justification";
const ROLL: &str = "Rotation";
const ELEVATION: &str = "Elevation";
const LOAD_BEARING: &str = "Load bearing";
const MIRROR: &str = "Mirror";
const TO_LEVEL_ABOVE: &str = "ToLevelAbove";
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
    OptionDef::name(STYLE, ""),
    OptionDef::name(SIZE, ""),
    OptionDef::toggle(COVERED, false),
    OptionDef::distance(EXTENSION, 0.0, true),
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
    OptionDef::name(STYLE, ""),
    OptionDef::name(SIZE, ""),
    OptionDef::toggle(MIRROR, false),
    OptionDef::undo(),
];

/// The section the options ask for, in OPO's terms. A name not in the lists keeps `default`'s.
fn section(cx: &Context<'_>, unit: f64, default: &str, member: &str) -> Section {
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
    // The width and depth take the typed number first; without one, the style's named size; without
    // that, the default number.
    let named = named_size(cx, member);
    let width = if cx.typed(WIDTH) {
        cx.number(WIDTH) * unit
    } else {
        named.map_or(cx.number(WIDTH) * unit, |(width, _)| width)
    };
    let depth = if cx.typed(DEPTH) {
        cx.number(DEPTH) * unit
    } else {
        named.map_or(cx.number(DEPTH) * unit, |(_, depth)| depth)
    };
    let style = style_named(cx, member);
    let size = style.as_ref().and_then(|s| named_size_of(cx, s));
    // The typed profile first; without one, the style's profile when it holds one, else the default.
    // The material and the size's thicknesses are taken from the style too, and nothing else of it.
    let style_profile = style
        .as_ref()
        .and_then(|s| s.values.get("profile_kind"))
        .and_then(|kind| kind.as_str())
        .and_then(|kind| PROFILES.iter().find(|(_, opo)| *opo == kind))
        .map(|(_, opo)| *opo);
    let profile = if cx.typed(PROFILE) {
        profile
    } else {
        style_profile.unwrap_or(profile)
    };
    let taken = style
        .as_ref()
        .map(|s| curva_architecture::members::taken_from_style(s, size.as_ref()))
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

/// The width and depth in millimetres of the named size the options ask for, when the style has it.
fn named_size(cx: &Context<'_>, member: &str) -> Option<(f64, f64)> {
    let size = cx.name(SIZE);
    if size.is_empty() {
        return None;
    }
    style_named(cx, member)?
        .sizes
        .iter()
        .find(|s| s.name == size)
        .map(|s| (s.width, s.height))
}

/// The style an object made now takes: the style the options name, with the named size when the
/// style has it, and `Other` (no size) otherwise.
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

/// The profile and justification choices, for the options that have a list; the styles of this
/// member's kind for `Style`; and the named sizes of the style named by `Style` for `Size`.
pub(super) fn choices(cx: &Context<'_>, member: &str, option: &str) -> Option<Vec<String>> {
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

/// The slab that covers a column's top, when `Covered` is on and a slab was picked: its link, with
/// the extension in metres. Nothing is linked to a slab that is not one.
fn cover_of(cx: &Context<'_>) -> Result<Option<Cover>, Message> {
    if !cx.toggle(COVERED) {
        return Ok(None);
    }
    let Some(Value::Objects(ids)) = cx.values.get(1) else {
        return Ok(None);
    };
    let Some(&slab) = ids.first() else {
        return Ok(None);
    };
    let is_slab = cx
        .doc
        .opo_object(slab)
        .is_some_and(|o| o.inputs.contains_key(BOUNDARY));
    if !is_slab {
        return Err(Message::new("error.column.notslab"));
    }
    // The model's unit to metres: the extension is kept in metres, as OPO keeps lengths.
    let unit = cx.doc.state().unit.millimetres() / 1000.0;
    Ok(Some(Cover {
        slab,
        extension: (cx.number(EXTENSION) * unit).max(0.0),
        from: 0,
    }))
}

impl Recipe for Column {
    const NAME: &'static str = "column";
    const OPTIONS: &'static [OptionDef] = COLUMN_OPTIONS;

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(cx, "column", option)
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
            STYLE,
            SIZE,
            COVERED,
            EXTENSION,
            "Undo",
            MIRROR,
        ];
        let mut steps = vec![StepDef::point("prompt.column.start").offering(&offered)];
        if cx.toggle(COVERED) {
            // With `Covered` on, the slab that covers the top is picked after the point.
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
        let sec = section(cx, unit, "Centre", "column");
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
        column.cover = cover_of(cx)?;
        column.values = values;
        column.style = style_ref(cx, "column");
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

impl Recipe for Beam {
    const NAME: &'static str = "beam";
    const OPTIONS: &'static [OptionDef] = BEAM_OPTIONS;

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(cx, "beam", option)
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
            STYLE,
            SIZE,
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
    let stored = section(cx, unit, "Centre", "beam").values();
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
    beam.style = style_ref(cx, "beam");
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
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_document::opo::BOUNDARY;
    use curva_document::opo::OpoObject;
    use curva_document::opo::PATH;
    use curva_document::{Document, ObjectSize, ObjectStyle};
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

    fn style(kind: &str, name: &str, size: &str, width: f64) -> ObjectStyle {
        ObjectStyle {
            kind: kind.into(),
            name: name.into(),
            sizes: vec![ObjectSize {
                name: size.into(),
                width,
                height: width,
                values: Default::default(),
            }],
            layers: vec![],
            next_layer_id: 0,
            extra: Default::default(),
            values: Default::default(),
        }
    }

    #[test]
    fn a_column_on_a_named_size_takes_the_size_of_its_style() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(style("column", "Concrete", "Small", 400.0)));
        run(
            &mut doc,
            &["column", "style", "Concrete", "size", "Small", "0,0"],
        );
        let columns = members(&doc, "IfcColumn");
        assert_eq!(columns.len(), 1);
        let style_ref = columns[0].style.as_ref().expect("styled");
        assert_eq!(style_ref.name, "Concrete");
        assert_eq!(style_ref.size.as_deref(), Some("Small"));
        assert!((columns[0].values["width"].as_f64().expect("width") - 0.4).abs() < 1e-9);
    }

    #[test]
    fn choosing_a_style_clears_the_size_typed_before() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(style("column", "Concrete", "Small", 400.0)));
        run(
            &mut doc,
            &[
                "column", "style", "Concrete", "size", "Small", "style", "Concrete", "0,0",
            ],
        );
        let columns = members(&doc, "IfcColumn");
        assert_eq!(columns.len(), 1);
        let style_ref = columns[0].style.as_ref().expect("styled");
        assert_eq!(style_ref.name, "Concrete");
        assert_eq!(
            style_ref.size, None,
            "the typed size is cleared by the style"
        );
    }

    #[test]
    fn a_size_typed_after_a_style_wins_again() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(style("column", "Concrete", "Small", 400.0)));
        run(
            &mut doc,
            &[
                "column", "style", "Concrete", "size", "Small", "style", "Concrete", "size",
                "Small", "0,0",
            ],
        );
        let columns = members(&doc, "IfcColumn");
        let style_ref = columns[0].style.as_ref().expect("styled");
        assert_eq!(style_ref.size.as_deref(), Some("Small"));
    }

    /// Precedence: a typed width beats the style's named size, which beats the default.
    #[test]
    fn a_typed_width_beats_the_styles_named_size() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(style("column", "Concrete", "Small", 400.0)));
        run(
            &mut doc,
            &[
                "column", "style", "Concrete", "size", "Small", "width", "250", "0,0",
            ],
        );
        let columns = members(&doc, "IfcColumn");
        assert_eq!(columns[0].values["width"], 0.25);
    }

    #[test]
    fn a_beam_on_a_style_without_that_size_keeps_its_own_numbers() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(style("beam", "Steel", "Small", 250.0)));
        run(&mut doc, &["beam", "style", "Steel", "0,0", "6000,0"]);
        let beams = members(&doc, "IfcBeam");
        assert_eq!(beams.len(), 1);
        let style_ref = beams[0].style.as_ref().expect("styled");
        assert_eq!(style_ref.name, "Steel");
        assert_eq!(
            style_ref.size, None,
            "the size is not in the style, so it is Other"
        );
        assert!((beams[0].values["width"].as_f64().expect("width") - 0.3).abs() < 1e-9);
    }

    #[test]
    fn a_member_with_no_style_has_no_style_reference() {
        let mut doc = Document::default();
        run(&mut doc, &["column", "2000,1000"]);
        assert!(members(&doc, "IfcColumn")[0].style.is_none());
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

    /// A slab over a square of `half` millimetres each way from the origin.
    fn slab(doc: &mut Document, half: f64) -> u64 {
        let outline: Vec<Point> = vec![
            [-half, -half, 0.0],
            [half, -half, 0.0],
            [half, half, 0.0],
            [-half, half, 0.0],
        ];
        doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, outline))
    }

    #[test]
    fn a_column_covered_by_a_picked_slab_is_linked_to_it_and_its_top_is_worked_out() {
        let mut doc = Document::default();
        let plate = slab(&mut doc, 1000.0);
        doc.select(&[plate]);
        run(&mut doc, &["column", "covered", "0,0"]);
        let columns = members(&doc, COLUMN_TYPE);
        assert_eq!(columns.len(), 1);
        assert_eq!(columns[0].cover.map(|c| c.slab), Some(plate));
        assert!(columns[0].values.contains_key("covered"));
    }

    #[test]
    fn a_column_covered_by_something_that_is_not_a_slab_is_not_made() {
        let mut doc = Document::default();
        run(&mut doc, &["column", "0,0"]);
        let column = members(&doc, COLUMN_TYPE)[0].clone();
        let id = doc
            .state()
            .objects
            .iter()
            .find(|o| doc.opo_object(o.id) == Some(&column))
            .map(|o| o.id)
            .expect("the column exists");
        doc.select(&[id]);
        run(&mut doc, &["column", "covered", "0,3000"]);
        assert_eq!(members(&doc, COLUMN_TYPE).len(), 1);
    }

    #[test]
    fn the_extension_is_kept_in_metres() {
        let mut doc = Document::default();
        let plate = slab(&mut doc, 1000.0);
        doc.select(&[plate]);
        run(&mut doc, &["column", "covered", "extension", "50", "0,0"]);
        let cover = members(&doc, COLUMN_TYPE)[0].cover.expect("covered");
        assert!((cover.extension - 0.05).abs() < 1e-9);
    }
}
