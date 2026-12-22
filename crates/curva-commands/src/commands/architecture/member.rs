//! `Column` and `Beam` (spec `docs/specs/columns-and-beams.md`, step 2). `Column`: click where it
//! stands, and it reaches up `Height`, or to the level above with `ToLevelAbove`. `Beam`: click its
//! two ends. Both show the real member as it will be placed. Options: `Profile`, `Width`, `Depth`,
//! `Justification` (where the section sits on the line) and `Roll`.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::members::{self, BEAM_TYPE, COLUMN_TYPE, Kind, Section};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH, StyleRef};
use curva_document::{Document, ObjectSize, ObjectStyle};
use curva_kernel::{Curve, Point};

const PROFILE: &str = "Profile";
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

impl Recipe for Column {
    const NAME: &'static str = "column";
    const OPTIONS: &'static [OptionDef] = COLUMN_OPTIONS;

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        choices(cx, "column", option)
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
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
        ];
        vec![StepDef::point("prompt.column.start").offering(&offered)]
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
        let mut values = section(cx, unit, "Top", "beam").values();
        let corners = corners_of(cx.doc, &path);
        for corner in &corners {
            members::set_cut(&mut values, corner.end, corner.normal);
        }
        let replace = partners_cut(cx.doc, &corners);
        let solids = members::solids(Kind::Beam, path, &values, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        if cx.previewing {
            // The beam's line, as a curve, so the preview shows in plan too.
            let mut add: Vec<Shape> = solids.into_iter().map(Shape::Body).collect();
            add.extend(Curve::line(path[0], path[1]).ok().map(Shape::Curve));
            return Ok(Made {
                add,
                replace,
                ..Made::default()
            });
        }
        let mut beam = OpoObject::new(BEAM_TYPE).with_input(PATH, path.to_vec());
        beam.values = values;
        beam.style = style_ref(cx, "beam");
        beam.level = level.map(|l| OnLevel {
            id: l.id,
            reaches_above: false,
        });
        Ok(Made {
            add: vec![Shape::Opo(beam)],
            replace,
            message: Some(Message::new("done.beam")),
            ..Made::default()
        })
    }
}

/// Ends closer than this, in metres, meet at one joint.
const JOINT: f64 = 0.01;

/// A corner that turns by less than this, in degrees, is straight: its ends stay square.
const CORNER_TURN: f64 = 20.0;

/// A beam end that meets exactly one other beam end: which end of the new beam, the plane's
/// normal (pointing out of each beam), and the other beam with its end.
struct Corner {
    end: usize,
    normal: Point,
    partner: u64,
    partner_end: usize,
}

/// The unit vector from `from` to `to`, or `None` for the same point.
fn unit_between(from: Point, to: Point) -> Option<Point> {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let len = d.iter().map(|x| x * x).sum::<f64>().sqrt();
    (len > 1e-9).then(|| d.map(|x| x / len))
}

/// The direction in which a beam with `path` leaves its `end` (0 or 1), pointing out of the beam.
fn outward(path: &[Point; 2], end: usize) -> Option<Point> {
    if end == 0 {
        unit_between(path[1], path[0])
    } else {
        unit_between(path[0], path[1])
    }
}

/// The plane normal of a corner, from each beam's outward direction there. A corner that turns by
/// `CORNER_TURN` or less is straight, and gives `None`.
fn mitre(a: Point, b: Point) -> Option<Point> {
    let sum = [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    let len = sum.iter().map(|x| x * x).sum::<f64>().sqrt();
    (len >= 2.0 * (CORNER_TURN.to_radians() / 2.0).sin()).then(|| sum.map(|x| x / len))
}

fn distance(a: Point, b: Point) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The corners the new beam makes at its two ends. An end is cut only where exactly two ends meet:
/// a third end, or a beam that runs through the joint, leaves it square.
fn corners_of(doc: &Document, path: &[Point; 2]) -> Vec<Corner> {
    let beams: Vec<(u64, [Point; 2])> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| {
            let object = doc.opo_object(o.id)?;
            if object.opo_type != BEAM_TYPE {
                return None;
            }
            let points = object.inputs.get(PATH)?;
            (points.len() == 2).then(|| (o.id, [points[0], points[1]]))
        })
        .collect();
    let mut corners = Vec::new();
    for (end, &at) in path.iter().enumerate() {
        let mut meeting = Vec::new();
        for (id, q) in &beams {
            for k in 0..2 {
                if distance(q[k], at) <= JOINT {
                    meeting.push((*id, k, *q));
                }
            }
        }
        if meeting.len() != 1 {
            continue;
        }
        let (partner, partner_end, theirs) = meeting[0];
        let (Some(own), Some(other)) = (outward(path, end), outward(&theirs, partner_end)) else {
            continue;
        };
        let Some(normal) = mitre(own, other) else {
            continue;
        };
        corners.push(Corner {
            end,
            normal,
            partner,
            partner_end,
        });
    }
    corners
}

/// The existing beams the corners cut, each as it is once cut at its end.
fn partners_cut(doc: &Document, corners: &[Corner]) -> Vec<(u64, Shape)> {
    corners
        .iter()
        .filter_map(|corner| {
            let mut partner = doc.opo_object(corner.partner)?.clone();
            members::set_cut(&mut partner.values, corner.partner_end, corner.normal);
            Some((corner.partner, Shape::Opo(partner)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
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
    fn two_beams_meeting_at_a_right_angle_are_mitred_and_a_lone_beam_is_square() {
        let mut doc = Document::default();
        run(&mut doc, &["beam", "0,0", "6000,0"]);
        run(&mut doc, &["beam", "6000,0", "6000,6000"]);
        run(&mut doc, &["beam", "12000,0", "18000,0"]);
        let beams = members(&doc, BEAM_TYPE);
        assert_eq!(beams[0].values["end_cut"], "plane");
        assert_eq!(beams[1].values["start_cut"], "plane");
        let half = std::f64::consts::FRAC_1_SQRT_2;
        assert!((beams[0].values["end_cut_nx"].as_f64().unwrap_or(0.0) - half).abs() < 1e-6);
        assert!((beams[0].values["end_cut_ny"].as_f64().unwrap_or(0.0) + half).abs() < 1e-6);
        assert!(!beams[2].values.contains_key("start_cut"));
    }
}
