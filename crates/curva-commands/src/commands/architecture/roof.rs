//! `Roof` (spec `docs/specs/roofs.md`, steps 2 and 3): click the corners of a rectangle, at any
//! angle, or of an L (six corners, for a hip), and press Enter. Or choose `Curves` and pick closed
//! polylines: one inside another is a hole. Or choose `3Point`: the start and end of one edge, then
//! how far the roof reaches from it. The preview is the real roof. Options: `Type`, Shed,
//! Gable or Hip, and `Slope`, in degrees.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::roof_overhang;
use curva_architecture::roofs::{self, ROOF_TYPE, Values};
use curva_architecture::slabs;
use curva_document::levels::OnLevel;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

use super::slab::{Floor, picked};

const TYPE: &str = "Type";
/// The default height of a wall, in millimetres, when a storey has no level above it.
const DEFAULT_WALL_MM: f64 = 3000.0;
const SLOPE: &str = "Slope";
const CURVES: &str = "Curves";
const THREE_POINT: &str = "3Point";
const TWO_CORNERS: &str = "Corners";
const HEIGHT: &str = "Height";
const OVERHANG: &str = "Overhang";
const ALIGNMENT: &str = "Alignment";
const ELEVATION: &str = "Elevation";
const LOAD_BEARING: &str = "Load bearing";
const RIDGE: &str = "Ridge";

/// The ridge choices for a gable: the longer side, or along x or y of the roof.
const RIDGES: [&str; 3] = ["Auto", "Along", "Across"];

/// The alignment choices, with OPO's `reference` name for each.
const ALIGNMENTS: [(&str, &str); 4] = [
    ("Top", "top"),
    ("Core top", "core_top"),
    ("Centre", "centre"),
    ("Bottom", "bottom"),
];

/// The `Type` option's names, with OPO's own for each.
const FORMS: [(&str, &str); 3] = [("Shed", "shed"), ("Gable", "gable"), ("Hip", "hip")];

/// The four corners of a rectangle on the plan, from two opposite corners, in order around it.
/// Empty while there are fewer than two, or when the two are in line.
fn two_corners(points: &[Point]) -> Vec<Point> {
    let [a, b, ..] = points else {
        return Vec::new();
    };
    if a[0] == b[0] || a[1] == b[1] {
        return Vec::new();
    }
    vec![*a, [b[0], a[1], a[2]], *b, [a[0], b[1], a[2]]]
}

/// The four corners of a roof drawn by three points: the start and end of one edge, then the third
/// point, which sets how far the roof reaches from that edge, on the side it is picked. Empty
/// while fewer than three points are given, or the edge has no length or the third point lies on it.
fn three_point_corners(points: &[Point]) -> Vec<Point> {
    let [a, b, c] = match points {
        [a, b, c, ..] => [*a, *b, *c],
        _ => return Vec::new(),
    };
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length == 0.0 {
        return Vec::new();
    }
    // The unit normal to the edge, and how far the third point lies along it.
    let normal = [-dy / length, dx / length];
    let width = (c[0] - a[0]) * normal[0] + (c[1] - a[1]) * normal[1];
    if width == 0.0 {
        return Vec::new();
    }
    let across = |p: Point| -> Point { [p[0] + normal[0] * width, p[1] + normal[1] * width, p[2]] };
    vec![a, b, across(b), across(a)]
}

/// The recipe.
#[derive(Default)]
pub struct Roof;

impl Recipe for Roof {
    const NAME: &'static str = "roof";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(TYPE, "Hip"),
        OptionDef::number(SLOPE, roofs::DEFAULT_SLOPE),
        OptionDef::distance(HEIGHT, 0.0, false),
        OptionDef::distance(OVERHANG, 0.0, false),
        OptionDef::name(ALIGNMENT, "Top"),
        OptionDef::distance(ELEVATION, 0.0, true),
        OptionDef::toggle(LOAD_BEARING, true),
        OptionDef::name(RIDGE, "Auto"),
        OptionDef::mode(CURVES),
        OptionDef::mode(THREE_POINT),
        OptionDef::mode(TWO_CORNERS),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            TYPE => Some(FORMS.iter().map(|(name, _)| (*name).to_owned()).collect()),
            ALIGNMENT => Some(
                ALIGNMENTS
                    .iter()
                    .map(|(name, _)| (*name).to_owned())
                    .collect(),
            ),
            RIDGE => Some(RIDGES.iter().map(|name| (*name).to_owned()).collect()),
            _ => None,
        }
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(CURVES) {
            let options = [
                TYPE,
                SLOPE,
                HEIGHT,
                OVERHANG,
                ALIGNMENT,
                ELEVATION,
                LOAD_BEARING,
                RIDGE,
            ];
            return vec![
                StepDef::objects("prompt.roof.curves")
                    .curves()
                    .offering(&options),
            ];
        }
        if cx.mode == Some(TWO_CORNERS) {
            // Two opposite corners of the rectangle, on the plan.
            return vec![
                StepDef::point("prompt.roof.corner.first"),
                StepDef::point("prompt.roof.corner.other"),
            ];
        }
        if cx.mode == Some(THREE_POINT) {
            // The start and end of one edge, then how far the roof reaches from it.
            return vec![
                StepDef::point("prompt.roof.edge.start"),
                StepDef::point("prompt.roof.edge.end"),
                StepDef::point("prompt.roof.width"),
            ];
        }
        let mut steps = point_run(cx, "prompt.roof.start", "prompt.roof.next", 4);
        let offered: &[&'static str] = if run_points(cx).is_empty() {
            &[
                TYPE,
                SLOPE,
                HEIGHT,
                OVERHANG,
                ALIGNMENT,
                ELEVATION,
                LOAD_BEARING,
                RIDGE,
                THREE_POINT,
                TWO_CORNERS,
                CURVES,
            ]
        } else {
            &[
                TYPE,
                SLOPE,
                HEIGHT,
                OVERHANG,
                ALIGNMENT,
                ELEVATION,
                LOAD_BEARING,
                RIDGE,
                "Undo",
            ]
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(offered);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let floors = if cx.mode == Some(CURVES) {
            picked(cx, "error.roof.closed")?
        } else {
            let points = if cx.mode == Some(TWO_CORNERS) {
                two_corners(&run_points(cx))
            } else if cx.mode == Some(THREE_POINT) {
                three_point_corners(&run_points(cx))
            } else {
                run_points(cx)
            };
            let outline = points.len() == 6 || roofs::rectangle(&points).is_some();
            if !outline {
                // Not an outline yet: while the preview runs, the sides drawn so far show; on Enter,
                // corners that cannot be an outline are refused.
                if cx.previewing {
                    let side = Curve::polyline(points, false).ok();
                    return Ok(Made {
                        add: side.map(Shape::Curve).into_iter().collect(),
                        ..Made::default()
                    });
                }
                if points.len() >= 4 {
                    return Err(Message::new("error.roof.rectangle"));
                }
                return Ok(Made::default());
            }
            vec![Floor {
                outline: points,
                holes: Vec::new(),
            }]
        };
        // Roofs are drawn on the current level, at its height.
        let level = cx.doc.state().levels.current();
        let unit = cx.doc.state().unit.millimetres();
        let values = settings(cx);
        // What the solids are built from.
        let built = values.clone();
        let mut add = Vec::new();
        for floor in floors {
            let (mut outline, mut holes) = (floor.outline, floor.holes);
            let base = if cx.typed(ELEVATION) {
                level.map(|level| level.elevation)
            } else {
                default_base(cx.doc, &outline, level, unit)
            };
            if let Some(z) = base {
                outline
                    .iter_mut()
                    .chain(holes.iter_mut().flatten())
                    .for_each(|p| p[2] = z);
            }
            // A refusal is said in a sentence, the same one the Properties panel shows.
            if let Err(refusal) = roof_overhang::check(&built, &outline) {
                return Err(Message::new(refusal.key()));
            }
            let solids = roofs::solids(&outline, &holes, &built, unit)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if cx.previewing {
                add.extend(solids.into_iter().map(Shape::Body));
                continue;
            }
            let mut roof = OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, outline);
            for (n, hole) in holes.into_iter().enumerate() {
                roof = roof.with_input(&slabs::hole(n), hole);
            }
            roof.values.clone_from(&values);
            roof.level = level.map(|level| OnLevel {
                id: level.id,
                reaches_above: false,
            });
            add.push(Shape::Opo(roof));
        }
        Ok(Made {
            add,
            message: (!cx.previewing).then(|| Message::new("done.roof")),
            ..Made::default()
        })
    }
}

/// Where a roof stands when no elevation is typed: the highest top of the walls under its corners,
/// else the current level's elevation plus its height to the next level, or the default wall height
/// when there is none. `None` when there is no wall and no level, so the roof keeps its drawn height.
fn default_base(
    doc: &Document,
    corners: &[Point],
    level: Option<&curva_document::levels::Level>,
    unit: f64,
) -> Option<f64> {
    if let Some(top) = curva_architecture::roofs::wall_top_under(doc, corners, unit) {
        return Some(top);
    }
    let level = level?;
    let height = doc
        .state()
        .levels
        .above(level.id)
        .map_or(DEFAULT_WALL_MM / unit, |next| {
            next.elevation - level.elevation
        });
    Some(level.elevation + height)
}

/// The settings the options ask for. Lengths are given in metres, as the roof's inputs are.
fn settings(cx: &Context<'_>) -> Values {
    let typed = cx.name(TYPE);
    let form = FORMS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&typed))
        .map_or("gable", |(_, form)| form);
    let mut values = roofs::values(form, cx.number(SLOPE));
    let metres = cx.doc.state().unit.millimetres() / curva_architecture::convert::MM;
    let placement = roofs::Placement {
        ridge_height: cx.typed(HEIGHT).then(|| cx.number(HEIGHT) * metres),
        reference: cx
            .typed(ALIGNMENT)
            .then(|| reference_of(&cx.name(ALIGNMENT))),
        elevation_offset: cx.typed(ELEVATION).then(|| cx.number(ELEVATION) * metres),
        load_bearing: cx.toggle(LOAD_BEARING),
        ridge: cx.typed(RIDGE).then(|| ridge_of(&cx.name(RIDGE))),
    };
    roofs::place(form, &mut values, &placement);
    // The overhang is remembered like the other options: zero leaves the roof as it was.
    roof_overhang::set_overhang(&mut values, cx.number(OVERHANG) * metres);
    values
}

/// OPO's `ridge_along` for a ridge choice: `Along` is x of the roof, `Across` is y, and `Auto` the longer side.
fn ridge_of(name: &str) -> &'static str {
    match name.trim().to_ascii_lowercase().as_str() {
        "along" => "x",
        "across" => "y",
        _ => "auto",
    }
}

/// OPO's `reference` for an alignment name; `top` when the name is not one of them.
fn reference_of(name: &str) -> &'static str {
    ALIGNMENTS
        .iter()
        .find(|(shown, _)| shown.eq_ignore_ascii_case(name.trim()))
        .map_or("top", |(_, reference)| *reference)
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::{BOUNDARY, OpoObject};

    /// Three points make the roof's edge and the width from it: a 6 m edge with the third point
    /// 4 m off it gives a 6 by 4 m roof; a third point on the edge gives none.
    #[test]
    fn three_points_make_a_roof_from_an_edge_and_a_width() {
        let mut doc = Document::default();
        run(&mut doc, &["roof", "3Point", "0,0", "6000,0", "3000,4000"]);
        let made = roofs(&doc);
        assert_eq!(made.len(), 1);
        let outline = made[0].inputs.get(BOUNDARY).expect("an outline");
        assert_eq!(outline.len(), 4);
        assert!(outline.iter().any(|p| (p[1] - 4000.0).abs() < 1e-6));
        assert!(outline.iter().any(|p| p[1].abs() < 1e-6));
    }

    #[test]
    fn a_third_point_on_the_edge_makes_no_roof() {
        let mut doc = Document::default();
        run(&mut doc, &["roof", "3Point", "0,0", "6000,0", "3000,0"]);
        assert!(roofs(&doc).is_empty());
    }

    #[test]
    fn a_roof_is_drawn_on_the_current_level_and_moves_with_it() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        doc.set_current_level(first);
        run(
            &mut doc,
            &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let roof = roofs(&doc).remove(0);
        assert_eq!(roof.level.map(|l| l.id), Some(first));
        // No wall under it and no level above: it stands on the storey's default wall height, 3 m
        // above the level, so 6 m here.
        assert_eq!(roof.inputs["boundary"][0][2], 6000.0);
        doc.set_level_elevation(first, 3500.0);
        assert_eq!(roofs(&doc)[0].inputs["boundary"][0][2], 6500.0);
        let id = doc.state().objects.last().expect("the roof").id;
        // Moving it to the ground floor puts it at that level's elevation, as before.
        assert!(doc.put_on_level(id, Some(ground)));
        assert_eq!(roofs(&doc)[0].inputs["boundary"][0][2], 0.0);
    }

    /// A 6 m by 4 m box of walls on the current level, closed by the last wall.
    fn box_of_walls(doc: &mut Document) {
        run(doc, &["Wall", "0,0", "6000,0", "6000,4000", "0,4000", ""]);
        run(doc, &["Wall", "0,4000", "0,0", ""]);
    }

    /// The first roof's boundary height, in the model's unit.
    fn roof_height(doc: &Document) -> f64 {
        roofs(doc)[0].inputs["boundary"][0][2]
    }

    #[test]
    fn a_roof_on_walls_stands_on_their_top() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0).expect("a level");
        box_of_walls(&mut doc);
        run(
            &mut doc,
            &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert_eq!(
            roof_height(&doc),
            3000.0,
            "the walls are 3 m, so the roof stands on them"
        );
    }

    #[test]
    fn a_roof_over_walls_of_two_heights_stands_on_the_higher_top() {
        // Ground walls top out at 3 m; first-floor walls on the same box at 3 m rise to 6 m. The
        // roof over both takes the higher top.
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        doc.set_current_level(ground);
        box_of_walls(&mut doc);
        doc.set_current_level(first);
        box_of_walls(&mut doc);
        run(
            &mut doc,
            &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert_eq!(roof_height(&doc), 6000.0);
    }

    #[test]
    fn a_roof_with_no_walls_stands_the_storey_height_above_its_level() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        doc.add_level("First floor", 3500.0).expect("a level");
        doc.set_current_level(ground);
        run(
            &mut doc,
            &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert_eq!(
            roof_height(&doc),
            3500.0,
            "up to the next level, 3.5 m above the ground"
        );
    }

    #[test]
    fn a_roof_with_no_walls_and_no_level_above_stands_the_default_wall_height() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0).expect("a level");
        run(
            &mut doc,
            &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert_eq!(roof_height(&doc), 3000.0);
    }

    #[test]
    fn in_a_metre_model_the_roof_stands_on_walls_of_3_metres() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        doc.add_level("Ground floor", 0.0).expect("a level");
        run(&mut doc, &["Wall", "0,0", "6,0", "6,4", "0,4", ""]);
        run(&mut doc, &["Wall", "0,4", "0,0", ""]);
        run(&mut doc, &["roof", "0,0", "6,0", "6,4", "0,4", ""]);
        let height = roof_height(&doc);
        assert!(
            (height - 3.0).abs() < 1e-9,
            "3 m in a metre model, got {height}"
        );
    }

    fn roofs(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == "IfcRoof")
            .cloned()
            .collect()
    }

    #[test]
    fn four_corners_and_enter_make_a_roof_at_the_starting_slope() {
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &[
                "roof",
                "type",
                "gable",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        assert!(!processor.is_running());
        let roofs = roofs(&doc);
        assert_eq!(roofs.len(), 1);
        assert_eq!(roofs[0].inputs["boundary"].len(), 4);
        assert_eq!(roofs[0].values["slope"].as_f64(), Some(32.66));
        assert!(
            !roofs[0].values.contains_key("form"),
            "gable is the type's own"
        );
        assert!(roofs[0].built.is_some());
    }

    #[test]
    fn a_rectangle_at_an_odd_angle_is_made_where_it_was_drawn() {
        // A 6 by 4 m rectangle turned by 37 degrees, corners typed to a micrometre.
        let (c, s) = (37.0_f64.to_radians().cos(), 37.0_f64.to_radians().sin());
        let at = |x: f64, y: f64| format!("{:.6},{:.6}", x * c - y * s, x * s + y * c);
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "type",
                "hip",
                &at(0.0, 0.0),
                &at(6000.0, 0.0),
                &at(6000.0, 4000.0),
                &at(0.0, 4000.0),
                "",
            ],
        );
        let roofs = roofs(&doc);
        assert_eq!(roofs.len(), 1, "a rectangle at an odd angle is made");
        assert_eq!(roofs[0].values["form"], "hip");
        assert!(roofs[0].built.is_some());
    }

    #[test]
    fn an_l_for_a_hip_is_made_from_its_six_corners() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "type",
                "hip",
                "0,0",
                "10000,0",
                "10000,4000",
                "4000,4000",
                "4000,10000",
                "0,10000",
                "",
            ],
        );
        let roofs = roofs(&doc);
        assert_eq!(roofs.len(), 1);
        assert_eq!(roofs[0].inputs["boundary"].len(), 6);
        assert!(roofs[0].built.is_some());
    }

    #[test]
    fn a_shape_that_is_not_a_rectangle_is_not_made_into_a_roof() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "type",
                "gable",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,2000",
                "",
            ],
        );
        assert!(roofs(&doc).is_empty());
    }

    #[test]
    fn a_closed_curve_inside_the_outline_is_a_hole_of_the_roof() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "roof");
        processor.submit(&mut doc, "curves");
        doc.select(&ids);
        processor.submit(&mut doc, "");
        let roofs = roofs(&doc);
        assert_eq!(roofs.len(), 1, "one roof with a hole");
        assert_eq!(roofs[0].inputs["hole 0"].len(), 4);
        assert!(roofs[0].built.is_some());
    }

    #[test]
    fn curves_picked_at_the_prompt_make_the_roof_on_one_enter() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "roof");
        processor.submit(&mut doc, "curves");
        doc.select(&ids);
        processor.submit(&mut doc, "");
        assert_eq!(roofs(&doc).len(), 1, "one Enter makes the roof");
        assert!(doc.undo(), "the roof is one undo step");
        assert!(roofs(&doc).is_empty());
    }

    #[test]
    fn curves_selected_beforehand_make_the_roof_at_once_as_slab_does() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        doc.select(&ids);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "roof");
        processor.submit(&mut doc, "curves");
        assert_eq!(
            roofs(&doc).len(),
            1,
            "the selected curves make the roof at once"
        );
        assert!(doc.undo(), "the roof is one undo step");
        assert!(roofs(&doc).is_empty());
    }

    #[test]
    fn the_preview_shows_the_roof_before_it_is_made() {
        let mut doc = Document::default();
        let mut processor = crate::Processor::default();
        for typed in ["roof", "type", "gable", "0,0", "6000,0", "6000,4000"] {
            processor.submit(&mut doc, typed);
        }
        let shown = processor.preview(&doc, Some([0.0, 4000.0, 0.0]), "");
        assert!(!shown.is_empty());
        assert!(
            doc.state().objects.is_empty(),
            "the preview changed the model"
        );
    }

    #[test]
    fn a_roof_given_by_height_and_alignment_writes_opo_inputs() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "height",
                "3000",
                "alignment",
                "Centre",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        let roofs = roofs(&doc);
        assert_eq!(roofs.len(), 1);
        assert_eq!(roofs[0].values["slope_mode"], "height");
        assert_eq!(roofs[0].values["ridge_height"].as_f64(), Some(3.0));
        assert_eq!(roofs[0].values["reference"], "centre");
    }

    #[test]
    fn a_gable_ridge_across_runs_along_the_roofs_y_axis() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "ridge",
                "Across",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        assert_eq!(roofs(&doc)[0].values["ridge_along"], "y");
    }

    #[test]
    fn several_closed_curves_picked_make_one_roof_each_in_one_run() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "10000,0", "16000,4000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "roof");
        processor.submit(&mut doc, "curves");
        doc.select(&ids);
        processor.submit(&mut doc, "");
        assert_eq!(
            roofs(&doc).len(),
            2,
            "each picked curve makes its roof in one run"
        );
        assert!(doc.undo(), "the two roofs are one undo step");
        assert!(roofs(&doc).is_empty());
    }

    #[test]
    fn a_slope_typed_in_one_run_is_remembered_for_the_next() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "slope",
                "20",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        run(
            &mut doc,
            &[
                "roof",
                "type",
                "gable",
                "10000,0",
                "16000,0",
                "16000,4000",
                "10000,4000",
                "",
            ],
        );
        let made = roofs(&doc);
        assert_eq!(made.len(), 2);
        assert_eq!(made[0].values["slope"].as_f64(), Some(20.0));
        assert_eq!(made[1].values["slope"].as_f64(), Some(20.0), "remembered");
    }
}

#[cfg(test)]
mod two_corner_tests {
    use super::two_corners;

    #[test]
    fn two_opposite_corners_make_the_four_corners_of_their_rectangle() {
        let corners = two_corners(&[[0.0, 0.0, 0.0], [6000.0, 4000.0, 0.0]]);
        assert_eq!(
            corners,
            vec![
                [0.0, 0.0, 0.0],
                [6000.0, 0.0, 0.0],
                [6000.0, 4000.0, 0.0],
                [0.0, 4000.0, 0.0],
            ]
        );
    }

    #[test]
    fn corners_in_line_or_one_corner_make_no_roof() {
        assert!(two_corners(&[[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]).is_empty());
        assert!(two_corners(&[[0.0, 0.0, 0.0]]).is_empty());
    }
}
