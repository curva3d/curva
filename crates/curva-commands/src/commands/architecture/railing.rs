//! `Railing` (spec `docs/specs/railings.md`): click the points of the path and press Enter, or
//! choose `FromCurves` and pick open lines and polylines. The preview is the real railing.
//! Options: `Height` of the top rail, `Elevation` of the path above the level, `Alignment` of the
//! railing on the path with a sideways `Offset`, `Infill` (balusters, rails, glass or mesh), `Style`
//! (a railing style, whose values the railing takes but for its own height, side and mount) and
//! the sizes of its parts.
//!
//! One railing object is made for each path, kept with its path and the values the options set;
//! the document builds it with `curva_architecture::builder`.

use super::wall::{ALIGNMENT, OFFSET, offset_run};
use super::wall_shapes::straight_run;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::railings::{
    self, Infill, PATH, RAILING_TYPE, RailingSettings, Values, post_size_mm,
};
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, StyleRef};
use curva_document::{Document, ObjectStyle, Shape};
use curva_kernel::{Curve, Point};

const FROM_CURVES: &str = "FromCurves";
const HEIGHT: &str = "Height";
const ELEVATION: &str = "Elevation";
const INFILL: &str = "Infill";
const STYLE: &str = "Style";
/// The kind a railing style is stored as.
const RAILING_KIND: &str = "railing";
/// The values a style holds that a railing takes from it: never its own height, side or mount.
const OWN_VALUES: [&str; 4] = ["height", "outside", "mount", "path"];
/// The first choice of `Style`: a railing made with no style, from its own numbers.
const NO_STYLE: &str = "None";
const POST_SIZE: &str = "PostSize";
const POST_SPACING: &str = "PostSpacing";
const RAIL_DIAMETER: &str = "RailDiameter";
const BALUSTER_DIAMETER: &str = "BalusterDiameter";
const BALUSTER_SPACING: &str = "BalusterSpacing";
const RAIL_LIFT: &str = "RailLift";
const RAIL_STOP_START: &str = "RailStopStart";
const RAIL_STOP_END: &str = "RailStopEnd";
const DELETE_INPUT: &str = "DeleteInput";
const LOAD_BEARING: &str = "LoadBearing";

/// The alignments VisualARQ offers for a railing on its path.
const ALIGNMENTS: [&str; 3] = ["Centre", "Right", "Left"];

/// The options a path point or a curve pick offers.
const SETTINGS: [&str; 13] = [
    HEIGHT,
    ELEVATION,
    ALIGNMENT,
    OFFSET,
    INFILL,
    STYLE,
    POST_SIZE,
    POST_SPACING,
    RAIL_DIAMETER,
    BALUSTER_DIAMETER,
    RAIL_LIFT,
    RAIL_STOP_START,
    RAIL_STOP_END,
];

/// The recipe.
#[derive(Default)]
pub struct Railing;

/// The straight runs of the curves picked for a railing, and the ids of those used. An error when
/// curves are picked but none is a straight run.
fn curve_paths(cx: &Context<'_>, used: &mut Vec<u64>) -> Result<Vec<Vec<Point>>, Message> {
    let mut paths = Vec::new();
    for &id in objects(cx, 0) {
        let curve = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve());
        if let Some(run) = curve.and_then(straight_run) {
            paths.push(run);
            used.push(id);
        }
    }
    if paths.is_empty() && !objects(cx, 0).is_empty() {
        return Err(Message::new("error.railing.straight"));
    }
    Ok(paths)
}

impl Recipe for Railing {
    const NAME: &'static str = "railing";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(HEIGHT, 1000.0, false),
        OptionDef::signed_distance(ELEVATION, 0.0),
        OptionDef::name(ALIGNMENT, "Centre"),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(INFILL, "Balusters"),
        OptionDef::name(STYLE, NO_STYLE),
        OptionDef::distance(POST_SIZE, 50.0, false),
        OptionDef::distance(POST_SPACING, 1200.0, false),
        OptionDef::distance(RAIL_DIAMETER, 50.0, false),
        OptionDef::distance(BALUSTER_DIAMETER, 16.0, false),
        OptionDef::distance(BALUSTER_SPACING, 120.0, false),
        OptionDef::signed_distance(RAIL_LIFT, 0.0),
        OptionDef::distance(RAIL_STOP_START, 0.0, true),
        OptionDef::distance(RAIL_STOP_END, 0.0, true),
        OptionDef::toggle(DELETE_INPUT, false),
        OptionDef::toggle(LOAD_BEARING, false),
        OptionDef::mode(FROM_CURVES),
        OptionDef::undo(),
    ];

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            ALIGNMENT => Some(ALIGNMENTS.iter().map(|a| (*a).to_owned()).collect()),
            INFILL => Some(Infill::ALL.iter().map(|i| i.name().to_owned()).collect()),
            STYLE => Some(
                std::iter::once(NO_STYLE.to_owned())
                    .chain(
                        cx.doc
                            .object_styles()
                            .iter()
                            .filter(|s| s.kind == RAILING_KIND)
                            .map(|s| s.name.clone()),
                    )
                    .collect(),
            ),
            _ => None,
        }
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut settings = SETTINGS.to_vec();
        settings.push(BALUSTER_SPACING);
        settings.push(LOAD_BEARING);
        if cx.mode == Some(FROM_CURVES) {
            settings.push(DELETE_INPUT);
            return vec![
                StepDef::objects("prompt.railing.curves")
                    .curves()
                    .offering(&settings),
            ];
        }
        let mut steps = point_run(cx, "prompt.railing.start", "prompt.railing.next", 2);
        if run_points(cx).is_empty() {
            settings.push(FROM_CURVES);
        } else {
            settings.push("Undo");
        }
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(&settings);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut used = Vec::new();
        let paths = if cx.mode == Some(FROM_CURVES) {
            curve_paths(cx, &mut used)?
        } else {
            let points = run_points(cx);
            if points.len() < 2 {
                return Ok(Made::default());
            }
            vec![points]
        };
        if paths.is_empty() {
            return Ok(Made::default());
        }
        let unit = cx.doc.state().unit.millimetres();
        let settings = settings(cx);
        // The style's values, then the ones the person typed on top. Only typed options are in
        // `settings.values`, so a default never replaces what the style says.
        let mut values = style_values(cx.doc, &cx.name(STYLE));
        values.extend(settings.values(unit));
        // Load-bearing is kept as the wall keeps it: the value is on the railing, on or off.
        values.insert("load_bearing".into(), cx.toggle(LOAD_BEARING).into());
        // The railing lies on the path by half its post, to the side the alignment says, and
        // `Offset` moves it further.
        let side = match cx.name(ALIGNMENT).to_ascii_lowercase().as_str() {
            "right" => -0.5,
            "left" => 0.5,
            _ => 0.0,
        };
        let post = post_size_mm(&values) / unit;
        let sideways = side * post + cx.number(OFFSET);
        // Railings are drawn on the current level, `Elevation` above it.
        let level = cx.doc.state().levels.current();
        let height = level.map(|l| l.elevation);
        let mut add = Vec::new();
        for path in paths {
            let mut path = offset_run(&path, sideways)
                .ok_or_else(|| Message::new("error.offset_collapsed"))?;
            for p in &mut path {
                p[2] = height.unwrap_or(p[2]) + cx.number(ELEVATION);
            }
            if cx.previewing {
                add.extend(preview(&path, &values, unit)?);
                continue;
            }
            let mut railing = OpoObject::new(RAILING_TYPE).with_input(PATH, path);
            railing.values.clone_from(&values);
            railing.style = style_ref(cx.doc, &cx.name(STYLE));
            railing.level = level.map(|level| OnLevel {
                id: level.id,
                reaches_above: false,
            });
            add.push(Shape::Opo(railing));
        }
        let remove = if cx.toggle(DELETE_INPUT) && !cx.previewing {
            used
        } else {
            Vec::new()
        };
        Ok(Made {
            add,
            remove,
            message: (!cx.previewing).then(|| Message::new("done.railing")),
            ..Made::default()
        })
    }
}

/// What the preview of a path shows: the real railing, or the path alone when it is not one.
fn preview(path: &[Point], values: &railings::Values, unit: f64) -> Result<Vec<Shape>, Message> {
    let solids = railings::solids(path, values, unit)
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    if solids.is_empty() {
        let line = Curve::polyline(path.to_vec(), false).ok();
        return Ok(line.map(Shape::Curve).into_iter().collect());
    }
    Ok(solids.into_iter().map(Shape::Body).collect())
}

/// The settings the options ask for: only what was typed differs from the type's own.
fn settings(cx: &Context<'_>) -> RailingSettings {
    let typed = |name: &str| cx.typed(name).then(|| cx.number(name));
    RailingSettings {
        infill: Infill::named(&cx.name(INFILL)).unwrap_or_default(),
        height: typed(HEIGHT),
        post_size: typed(POST_SIZE),
        rail_diameter: typed(RAIL_DIAMETER),
        baluster_diameter: typed(BALUSTER_DIAMETER),
        baluster_spacing: typed(BALUSTER_SPACING),
        post_spacing: typed(POST_SPACING),
        rail_lift: typed(RAIL_LIFT),
        rail_stop_start: typed(RAIL_STOP_START),
        rail_stop_end: typed(RAIL_STOP_END),
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::railings::RAILING_TYPE;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use curva_kernel::Curve;

    fn railings(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == RAILING_TYPE)
            .cloned()
            .collect()
    }

    #[test]
    fn points_and_enter_make_a_railing_of_the_types_own() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["railing", "0,0", "3000,0", "3000,2000", ""]);
        assert!(!processor.is_running());
        let made = railings(&doc);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].inputs["path"].len(), 3);
        assert!(made[0].values.is_empty(), "{:?}", made[0].values);
        assert!(made[0].built.is_some());
    }

    #[test]
    fn load_bearing_is_an_option_kept_with_the_railing() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["railing", "LoadBearing", "yes", "0,0", "3000,0", ""],
        );
        assert_eq!(railings(&doc)[0].values["load_bearing"], true);
    }

    #[test]
    fn height_elevation_and_style_are_kept_with_the_railing() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "railing",
                "height",
                "1100",
                "elevation",
                "250",
                "style",
                "glass",
                "0,0",
                "3000,0",
                "",
            ],
        );
        let made = railings(&doc);
        assert_eq!(made[0].values["height"], 1.1);
        assert_eq!(made[0].values["infill"], "glass");
        assert_eq!(made[0].inputs["path"][0][2], 250.0);
    }

    #[test]
    fn alignment_and_offset_move_the_railing_off_the_path() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "railing",
                "alignment",
                "left",
                "offset",
                "100",
                "0,0",
                "3000,0",
                "",
            ],
        );
        // Left of a path along x is +y: half the 50 mm post, then the offset.
        let path = &railings(&doc)[0].inputs["path"];
        assert!((path[0][1] - 125.0).abs() < 1e-6, "{path:?}");
        let mut doc = Document::default();
        run(
            &mut doc,
            &["railing", "alignment", "right", "0,0", "3000,0", ""],
        );
        let path = &railings(&doc)[0].inputs["path"];
        assert!((path[0][1] + 25.0).abs() < 1e-6, "{path:?}");
    }

    #[test]
    fn a_handrail_style_keeps_a_wall_handrail() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["railing", "style", "handrail", "0,0", "3000,0", ""],
        );
        assert_eq!(railings(&doc)[0].values["mount"], "wall");
    }

    #[test]
    fn from_curves_makes_a_railing_for_each_curve() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [4000.0, 0.0, 0.0]).unwrap());
        let poly = doc.add(
            Curve::polyline(
                vec![
                    [0.0, 3000.0, 0.0],
                    [2000.0, 3000.0, 0.0],
                    [2000.0, 5000.0, 0.0],
                ],
                false,
            )
            .unwrap(),
        );
        let circle = doc.add(Curve::circle([0.0, -9000.0, 0.0], 1000.0).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "fromcurves");
        processor.submit(&mut doc, "deleteinput");
        doc.select(&[line, poly, circle]);
        processor.submit(&mut doc, "");
        assert_eq!(railings(&doc).len(), 2);
        let left: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        assert!(left.contains(&circle) && !left.contains(&line) && !left.contains(&poly));
    }

    #[test]
    fn a_railing_is_drawn_on_the_current_level_and_moves_with_it() {
        let mut doc = Document::default();
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        doc.set_current_level(first);
        run(
            &mut doc,
            &["railing", "elevation", "100", "0,0", "3000,0", ""],
        );
        let railing = railings(&doc).remove(0);
        assert_eq!(railing.level.map(|l| l.id), Some(first));
        assert_eq!(railing.inputs["path"][0][2], 3100.0);
        doc.set_level_elevation(first, 3500.0);
        assert_eq!(railings(&doc)[0].inputs["path"][1][2], 3600.0);
    }

    #[test]
    fn the_preview_shows_the_railing_before_it_is_made() {
        let mut doc = Document::default();
        let mut processor = crate::Processor::default();
        for typed in ["railing", "0,0"] {
            processor.submit(&mut doc, typed);
        }
        let shown = processor.preview(&doc, Some([3000.0, 0.0, 0.0]), "");
        assert!(!shown.is_empty());
        assert!(doc.state().objects.is_empty());
    }
}

/// The railing style of this name, if the document has one.
fn railing_style<'a>(doc: &'a Document, name: &str) -> Option<&'a ObjectStyle> {
    doc.object_styles()
        .iter()
        .find(|s| s.kind == RAILING_KIND && s.name == name)
}

/// The values a railing takes from its style: all of them but its own height, side and mount.
fn style_values(doc: &Document, name: &str) -> Values {
    railing_style(doc, name)
        .map(|style| {
            style
                .values
                .iter()
                .filter(|(key, _)| !OWN_VALUES.contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// The reference to the style a railing made now takes, or none for `None`.
fn style_ref(doc: &Document, name: &str) -> Option<StyleRef> {
    railing_style(doc, name).map(|style| StyleRef {
        name: style.name.clone(),
        size: None,
    })
}

#[cfg(test)]
mod style_values_tests {
    use crate::commands::run;
    use curva_architecture::railings::RAILING_TYPE;
    use curva_document::opo::OpoObject;
    use curva_document::{Document, ObjectStyle};

    fn railing_of(doc: &Document) -> OpoObject {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .find(|o| o.opo_type == RAILING_TYPE)
            .cloned()
            .expect("a railing")
    }

    /// A railing style with a post turn of its own, and a height and side that a railing must
    /// not take from it.
    fn with_style(doc: &mut Document) {
        let mut style = ObjectStyle {
            kind: "railing".into(),
            name: "Turned".into(),
            sizes: vec![],
            layers: vec![],
            next_layer_id: 0,
            values: Default::default(),
            extra: Default::default(),
        };
        style.values.insert("post_turn".to_owned(), 0.3.into());
        style.values.insert("height".to_owned(), 5.0.into());
        style.values.insert("outside".to_owned(), "left".into());
        assert!(doc.add_object_style(style));
    }

    #[test]
    fn a_railing_takes_its_style_values_but_not_its_height_or_side() {
        let mut doc = Document::default();
        with_style(&mut doc);
        run(
            &mut doc,
            &[
                "railing", "style", "Turned", "height", "1100", "0,0", "3000,0", "",
            ],
        );
        let railing = railing_of(&doc);
        assert_eq!(railing.values["post_turn"], 0.3);
        assert_ne!(
            railing.values["height"], 5.0,
            "the style's height is not taken"
        );
        assert_ne!(
            railing.values.get("outside").and_then(|v| v.as_str()),
            Some("left")
        );
        assert_eq!(railing.style.expect("a style").name, "Turned");
    }

    #[test]
    fn a_railing_without_a_style_has_none_and_its_own_values() {
        let mut doc = Document::default();
        with_style(&mut doc);
        run(&mut doc, &["railing", "0,0", "3000,0", ""]);
        let railing = railing_of(&doc);
        assert!(railing.style.is_none());
        assert!(!railing.values.contains_key("post_turn"));
    }

    #[test]
    fn a_styles_sizes_stand_when_nothing_is_typed() {
        let mut doc = Document::default();
        let mut style = ObjectStyle {
            kind: "railing".into(),
            name: "Wide".into(),
            sizes: vec![],
            layers: vec![],
            next_layer_id: 0,
            values: Default::default(),
            extra: Default::default(),
        };
        // Metres, as OPO has them: the command's defaults are 50 mm posts and 120 mm spacing.
        style.values.insert("post_size".to_owned(), 0.08.into());
        style
            .values
            .insert("baluster_mode".to_owned(), "spacing".into());
        style
            .values
            .insert("baluster_spacing".to_owned(), 0.2.into());
        assert!(doc.add_object_style(style));
        run(&mut doc, &["railing", "style", "Wide", "0,0", "3000,0", ""]);
        let railing = railing_of(&doc);
        assert_eq!(railing.values["post_size"], 0.08);
        assert_eq!(railing.values["baluster_spacing"], 0.2);
    }
}
