//! `Column` and `Beam` (spec `docs/specs/columns-and-beams.md`, step 2). `Column`: click where it
//! stands, and it reaches up `Height`, or to the level above with `ToLevelAbove`. `Beam`: click its
//! two ends. Both show the real member as it will be placed. Options: `Profile`, `Width`, `Depth`,
//! `Justification` (where the section sits on the line) and `Roll`.

use crate::Message;
use crate::recipe::Value;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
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
const ROLL: &str = "Roll";
const LOAD_BEARING: &str = "Load bearing";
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
const JUSTIFICATIONS: [(&str, (&str, &str)); 5] = [
    ("Centre", ("centre", "centre")),
    ("Left", ("left", "centre")),
    ("Right", ("right", "centre")),
    ("Top", ("centre", "top")),
    ("Bottom", ("centre", "bottom")),
];

/// A column's and a beam's size by default, in millimetres, and a column's height.
const COLUMN_SIZE: f64 = 300.0;
const BEAM_SIZE: f64 = 300.0;
const COLUMN_HEIGHT: f64 = 3000.0;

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
    OptionDef::toggle(TO_LEVEL_ABOVE, false),
    OptionDef::name(JUSTIFICATION, "Centre"),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::name(STYLE, ""),
    OptionDef::name(SIZE, ""),
    OptionDef::toggle(COVERED, false),
    OptionDef::distance(EXTENSION, 0.0, true),
    OptionDef::undo(),
];

const BEAM_OPTIONS: &[OptionDef] = &[
    OptionDef::name(PROFILE, "Rectangle"),
    OptionDef::distance(WIDTH, BEAM_SIZE, false),
    OptionDef::distance(DEPTH, BEAM_SIZE, false),
    OptionDef::name(JUSTIFICATION, "Top"),
    OptionDef::number(ROLL, 0.0),
    OptionDef::toggle(LOAD_BEARING, true),
    OptionDef::name(STYLE, ""),
    OptionDef::name(SIZE, ""),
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
    // A named size of the style, when the options name one, gives the width and depth; otherwise
    // the typed numbers do.
    let (width, depth) =
        named_size(cx, member).unwrap_or((cx.number(WIDTH) * unit, cx.number(DEPTH) * unit));
    let style = style_named(cx, member);
    let size = style.as_ref().and_then(|s| named_size_of(cx, s));
    // The style's profile, when it holds one, is the member's; its material and the size's thicknesses
    // are taken too, and nothing else of the style is.
    let profile = style
        .as_ref()
        .and_then(|s| s.values.get("profile_kind"))
        .and_then(|kind| kind.as_str())
        .and_then(|kind| PROFILES.iter().find(|(_, opo)| *opo == kind))
        .map_or(profile, |(_, opo)| *opo);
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
fn choices(cx: &Context<'_>, member: &str, option: &str) -> Option<Vec<String>> {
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
            STYLE,
            SIZE,
            COVERED,
            EXTENSION,
            "Undo",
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
        if let Some(level) = level {
            base[2] = level.elevation;
        }
        // `ToLevelAbove` with a level above reaches it; otherwise the column is `Height` tall.
        // Points are in the model's unit, as the rest of the document's.
        let above = level.and_then(|l| cx.doc.state().levels.above(l.id));
        let to_level_above = cx.toggle(TO_LEVEL_ABOVE);
        let height = match (to_level_above, above, level) {
            (true, Some(above), Some(level)) => above.elevation - level.elevation,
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
        let offered = [PROFILE, WIDTH, DEPTH, JUSTIFICATION, ROLL, STYLE, SIZE];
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
        let unit = cx.doc.state().unit.millimetres();
        let level = cx.doc.state().levels.current();
        let lift = |mut p: Point| {
            if let Some(level) = level {
                p[2] = level.elevation;
            }
            p
        };
        let path = [lift(first), lift(second)];
        let stored = section(cx, unit, "Top", "beam").values();
        // The corner cuts are worked out from the geometry when built, and never stored.
        let values =
            curva_architecture::member_cuts::with_corner_cuts(cx.doc, None, &path, &stored);
        let solids = members::solids(Kind::Beam, path, &values, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        if cx.previewing {
            // The beam's line, as a curve, so the preview shows in plan too.
            let mut add: Vec<Shape> = solids.into_iter().map(Shape::Body).collect();
            add.extend(Curve::line(path[0], path[1]).ok().map(Shape::Curve));
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let mut beam = OpoObject::new(BEAM_TYPE).with_input(PATH, path.to_vec());
        beam.values = stored;
        beam.style = style_ref(cx, "beam");
        beam.level = level.map(|l| OnLevel {
            id: l.id,
            reaches_above: false,
        });
        Ok(Made {
            add: vec![Shape::Opo(beam)],
            message: Some(Message::new("done.beam")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_document::opo::BOUNDARY;
    use curva_document::opo::OpoObject;
    use curva_document::{Document, ObjectSize, ObjectStyle};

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
    fn a_click_makes_a_column_that_stands_on_its_point() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["column", "2000,1000"]);
        assert!(!processor.is_running());
        let columns = members(&doc, "IfcColumn");
        assert_eq!(columns.len(), 1);
        assert_eq!(columns[0].inputs["path"][0], [2000.0, 1000.0, 0.0]);
        assert_eq!(columns[0].inputs["path"][1], [2000.0, 1000.0, 3000.0]);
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

    #[test]
    fn a_style_gives_a_column_its_profile_material_and_size_thicknesses() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(style("column", "Steel", "Tube", 300.0)));
        doc.edit_object_style("column", "Steel", |s| {
            s.values.insert("profile_kind".into(), "circ_hollow".into());
            s.values.insert("material".into(), "steel".into());
            s.sizes[0]
                .values
                .insert("wall_thickness".into(), 0.01.into());
        });
        run(
            &mut doc,
            &["column", "style", "Steel", "size", "Tube", "0,0"],
        );
        let columns = members(&doc, "IfcColumn");
        assert_eq!(columns[0].values["profile_kind"], "circ_hollow");
        assert_eq!(columns[0].values["material"], "steel");
        assert_eq!(columns[0].values["wall_thickness"].as_f64(), Some(0.01));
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
