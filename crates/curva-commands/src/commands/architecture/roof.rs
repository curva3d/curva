//! `Roof` (spec `docs/specs/roofs.md`, steps 2 and 3): click the corners of a rectangle, at any
//! angle, or of an L (six corners, for a hip), and press Enter. Or choose `Curves` and pick closed
//! polylines: one inside another is a hole. Or choose `3Point`: the start and end of one edge, then
//! how far the roof reaches from it. The preview is the real roof. Options: `Type`, Shed,
//! Gable or Hip, and `Slope`, in degrees.

use crate::Message;
use crate::recipe::{
    Context, Edit, Made, OptionDef, Recipe, StepDef, Value, point_run, run_points,
};
use curva_architecture::roof_overhang;
use curva_architecture::roofs::{self, ROOF_TYPE, Values};
use curva_architecture::slabs;
use curva_document::levels::OnLevel;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

use super::roof_flat::{self, FALL, FLAT, PARAPET, PARAPET_HEIGHT, PARAPET_THICKNESS};
use super::roof_settings::settings;
use super::slab::{Floor, picked};
use curva_architecture::flat_roofs;

pub(super) const TYPE: &str = "Type";
pub(super) const SLOPE: &str = "Slope";
pub(super) const CURVES: &str = "Curves";
pub(super) const THREE_POINT: &str = "3Point";
pub(super) const TWO_CORNERS: &str = "Corners";
pub(super) const HEIGHT: &str = "Height";
pub(super) const OVERHANG: &str = "Overhang";
pub(super) const ALIGNMENT: &str = "Alignment";
pub(super) const ELEVATION: &str = "Elevation";
pub(super) const LOAD_BEARING: &str = "Load bearing";
pub(super) const RIDGE: &str = "Ridge";
/// Whether the roof is linked to its level: on takes the level it is drawn on, off takes none.
const LINK_LEVEL: &str = "LinkToLevels";
/// The text a roof shows in a table or a tag: its description, and its tag.
const DESCRIPTION: &str = "Description";
/// The option that names the roofs made: each gets this as its own name, as a schedule lists it.
const NAME_OPTION: &str = "Name";
const TAG: &str = "Tag";

/// The ridge choices for a gable: the longer side, or along x or y of the roof.
const RIDGES: [&str; 3] = ["Auto", "LongSide", "ShortSide"];

/// The alignment choices, with OPO's `reference` name for each.
pub(super) const ALIGNMENTS: [(&str, &str); 4] = [
    ("Top", "top"),
    ("Core top", "core_top"),
    ("Centre", "centre"),
    ("Bottom", "bottom"),
];

/// The `Type` option's names, with OPO's own for each.
pub(super) const FORMS: [(&str, &str); 3] = [("Shed", "shed"), ("Gable", "gable"), ("Hip", "hip")];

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
        OptionDef::toggle(LINK_LEVEL, true),
        OptionDef::name(NAME_OPTION, ""),
        OptionDef::name(DESCRIPTION, ""),
        OptionDef::name(TAG, ""),
        OptionDef::mode(CURVES),
        OptionDef::mode(THREE_POINT),
        OptionDef::mode(TWO_CORNERS),
        OptionDef::number(FALL, 2.0),
        OptionDef::toggle(PARAPET, true),
        OptionDef::distance(PARAPET_HEIGHT, 300.0, false),
        OptionDef::distance(PARAPET_THICKNESS, 200.0, false),
        OptionDef::undo(),
    ];

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            TYPE => Some(
                FORMS
                    .iter()
                    .map(|(name, _)| (*name).to_owned())
                    .chain(std::iter::once(FLAT.to_owned()))
                    .collect(),
            ),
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
            let options: Vec<&'static str> = [
                TYPE,
                SLOPE,
                HEIGHT,
                OVERHANG,
                ALIGNMENT,
                ELEVATION,
                LOAD_BEARING,
                RIDGE,
            ]
            .into_iter()
            .chain(roof_flat::OPTIONS)
            .collect();
            let mut steps = vec![
                StepDef::objects("prompt.roof.curves")
                    .curves()
                    .offering(&options),
            ];
            // Curves selected beforehand answer the step at once, so the options are offered once
            // more before the roof is made; curves picked at the prompt already had them on offer.
            if cx.answered_by_selection {
                steps.push(StepDef::accepting_options("prompt.roof.accept").offering(&options));
            }
            steps.extend(roof_flat::low_edge(cx));
            return steps;
        }
        if cx.mode == Some(TWO_CORNERS) {
            // Two opposite corners of the rectangle, on the plan.
            let mut steps = vec![
                StepDef::point("prompt.roof.corner.first"),
                StepDef::point("prompt.roof.corner.other"),
            ];
            steps.extend(roof_flat::low_edge(cx));
            return steps;
        }
        if cx.mode == Some(THREE_POINT) {
            // The start and end of one edge, then how far the roof reaches from it.
            let mut steps = vec![
                StepDef::point("prompt.roof.edge.start"),
                StepDef::point("prompt.roof.edge.end"),
                StepDef::point("prompt.roof.width"),
            ];
            steps.extend(roof_flat::low_edge(cx));
            return steps;
        }
        let mut steps = point_run(cx, "prompt.roof.start", "prompt.roof.next", 4);
        // A flat roof asks its low edge once the outline is ended by Enter.
        if cx.values.last() == Some(&Value::Empty) {
            steps.extend(roof_flat::low_edge(cx));
        }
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
                LINK_LEVEL,
                DESCRIPTION,
                NAME_OPTION,
                TAG,
                FALL,
                PARAPET,
                PARAPET_HEIGHT,
                PARAPET_THICKNESS,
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
            // The outline's own answers: the Low edge pick, of a flat roof, is not one of them.
            let (answers, _) = roof_flat::split(cx);
            let points = if cx.mode == Some(TWO_CORNERS) {
                two_corners(&answers)
            } else if cx.mode == Some(THREE_POINT) {
                three_point_corners(&answers)
            } else {
                answers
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
            if let Some(level) = level {
                outline
                    .iter_mut()
                    .chain(holes.iter_mut().flatten())
                    .for_each(|p| p[2] = level.elevation);
            }
            // A flat roof has its own object and settings; the pitched forms keep theirs.
            let (solids, stored) = if roof_flat::is_flat(&cx.name(TYPE)) {
                let stored = roof_flat::settings(cx, &outline);
                let solids = flat_roofs::solids(&outline, &holes, &stored, unit)
                    .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
                (solids, stored)
            } else {
                // A refusal is said in a sentence, the same one the Properties panel shows.
                if let Err(refusal) = roof_overhang::check(&built, &outline) {
                    return Err(Message::new(refusal.key()));
                }
                let solids = roofs::solids(&outline, &holes, &built, unit)
                    .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
                (solids, values.clone())
            };
            if cx.previewing {
                add.extend(solids.into_iter().map(Shape::Body));
                continue;
            }
            let mut roof = OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, outline);
            for (n, hole) in holes.into_iter().enumerate() {
                roof = roof.with_input(&slabs::hole(n), hole);
            }
            roof.values = stored;
            let linked = if cx.toggle(LINK_LEVEL) { level } else { None };
            roof.level = linked.map(|level| OnLevel {
                id: level.id,
                reaches_above: false,
            });
            for (key, option) in [("description", DESCRIPTION), ("tag", TAG)] {
                let text = cx.name(option);
                if !text.is_empty() {
                    roof.values
                        .insert(key.to_owned(), serde_json::Value::String(text));
                }
            }
            add.push(Shape::Opo(roof));
        }
        let name = cx.name(NAME_OPTION);
        let edits = if name.is_empty() {
            Vec::new()
        } else {
            vec![Edit::NameNew(name)]
        };
        Ok(Made {
            add,
            edits,
            message: (!cx.previewing).then(|| Message::new("done.roof")),
            ..Made::default()
        })
    }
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
        assert_eq!(roof.inputs["boundary"][0][2], 3000.0);
        doc.set_level_elevation(first, 3500.0);
        assert_eq!(roofs(&doc)[0].inputs["boundary"][0][2], 3500.0);
        let id = doc.state().objects.last().expect("the roof").id;
        assert!(doc.put_on_level(id, Some(ground)));
        assert_eq!(roofs(&doc)[0].inputs["boundary"][0][2], 0.0);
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
    fn curves_selected_beforehand_wait_for_one_more_enter() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        doc.select(&ids);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "roof");
        processor.submit(&mut doc, "curves");
        assert!(roofs(&doc).is_empty(), "the roof waits for Enter");
        processor.submit(&mut doc, "");
        assert_eq!(roofs(&doc).len(), 1, "one more Enter makes the roof");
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

#[cfg(test)]
mod roof_text_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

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
    fn a_roof_keeps_the_description_and_tag_it_is_given() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "description",
                "Clay tile",
                "tag",
                "R1",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        let roofs = roofs(&doc);
        assert_eq!(roofs.len(), 1);
        assert_eq!(roofs[0].values["description"], "Clay tile");
        assert_eq!(roofs[0].values["tag"], "R1");
    }
}

#[cfg(test)]
mod roof_level_link_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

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
    fn a_roof_is_linked_to_its_level_unless_the_link_is_turned_off() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        run(
            &mut doc,
            &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert_eq!(roofs(&doc)[0].level.map(|l| l.id), Some(ground));

        let mut off = Document::default();
        off.add_level("Ground floor", 0.0).unwrap();
        run(
            &mut off,
            &[
                "roof",
                "linktolevels",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        assert!(roofs(&off)[0].level.is_none());
    }
}

#[cfg(test)]
mod roof_name_tests {
    use super::ROOF_TYPE;
    use crate::commands::run;
    use curva_document::{Document, Shape};

    #[test]
    fn a_roof_takes_the_name_it_is_given() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "name",
                "Main roof",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        let roofs: Vec<&curva_document::Object> = doc
            .state()
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Opo(opo) if opo.opo_type == ROOF_TYPE))
            .collect();
        assert_eq!(roofs.len(), 1);
        assert_eq!(roofs[0].name, "Main roof");
    }
}
