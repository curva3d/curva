//! `Slab` (spec `docs/specs/slabs.md`): click the corners of the outline and press Enter, or choose
//! `Curves` and pick closed polylines, where one inside another is a hole. After each outline's
//! Enter the command asks for the next one, until an Enter with no corners ends it. The preview is the real
//! slab. Options: `Offset`, up or down from the height drawn on, and `Reference`, the face that
//! sits there.

use super::wall::OFFSET;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::slab_walls::{Edge, FOLLOWS, record_value, walls_outline};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Shape;
use curva_document::follows_walls::FollowsWalls;
use curva_document::levels::OnLevel;
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point};

const REFERENCE: &str = "Reference";
const CURVES: &str = "Curves";
const START: &str = "prompt.slab.start";
const NEXT: &str = "prompt.slab.next";
const FROM_WALLS: &str = "FromWalls";
const EDGE: &str = "Edge";
const WALLS: &str = "prompt.slab.walls";
/// The `Edge` option's names: the outer face of the walls, their centre line, or their inner face.
const EDGES: [&str; 3] = ["Outer", "Center", "Inner"];

/// The `Reference` option's names, with OPO's own for each.
const FACES: [(&str, &str); 3] = [
    ("Top", "top"),
    ("CoreTop", "core_top"),
    ("Bottom", "bottom"),
];

/// The recipe.
#[derive(Default)]
pub struct Slab;

/// A slab's outline and the holes in it.
struct Floor {
    outline: Vec<Point>,
    holes: Vec<Vec<Point>>,
    /// The curve each hole was picked from, by hole number, so the hole follows it.
    hole_curves: Vec<u64>,
}

impl Recipe for Slab {
    const NAME: &'static str = "slab";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(REFERENCE, "Top"),
        OptionDef::mode(CURVES),
        OptionDef::mode(FROM_WALLS),
        OptionDef::name(EDGE, "Outer"),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        if option == EDGE {
            return Some(EDGES.iter().map(|edge| (*edge).to_owned()).collect());
        }
        (option == REFERENCE).then(|| FACES.iter().map(|(name, _)| (*name).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(CURVES) {
            return vec![
                StepDef::objects("prompt.slab.curves")
                    .curves()
                    .offering(&[OFFSET, REFERENCE]),
            ];
        }
        if cx.mode == Some(FROM_WALLS) {
            return vec![
                StepDef::objects(WALLS)
                    .optional()
                    .offering(&[EDGE, REFERENCE]),
            ];
        }
        let values = cx.values;
        // One step for each answer so far: a corner, or the Enter that closed an outline.
        let mut steps: Vec<StepDef> = (0..values.len())
            .map(|i| {
                let starts = i == 0 || values[i - 1] == Value::Empty;
                StepDef::point(if starts { START } else { NEXT })
            })
            .collect();
        // An Enter with nothing drawn since the last outline's Enter ends the command.
        let ended = matches!(values.last(), Some(Value::Empty))
            && (values.len() == 1 || values[values.len() - 2] == Value::Empty);
        if ended {
            return steps;
        }
        let run = corners_since_enter(values);
        let pending = match values.last() {
            None => StepDef::point(START),
            // After an outline's Enter, a corner starts the next one, and an Enter ends the command.
            Some(Value::Empty) => StepDef::point(START).optional(),
            Some(_) => {
                let mut step = StepDef::point(NEXT);
                if let Some(last) = run.last() {
                    step = step.from(*last);
                }
                if run.len() >= 3 {
                    step = step.optional();
                }
                step
            }
        };
        let offered: &[&'static str] = if values.is_empty() {
            &[OFFSET, REFERENCE, CURVES]
        } else {
            &[OFFSET, REFERENCE, "Undo"]
        };
        steps.push(pending.offering(offered));
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut side: Option<Curve> = None;
        let floors = if cx.mode == Some(FROM_WALLS) {
            from_walls(cx)?
        } else if cx.mode == Some(CURVES) {
            picked(cx)?
        } else {
            let open = matches!(cx.values.last(), Some(value) if *value != Value::Empty);
            let outlines = outlines(cx.values);
            let count = outlines.len();
            let mut floors = Vec::new();
            for (i, outline) in outlines.into_iter().enumerate() {
                if outline.len() >= 3 {
                    floors.push(Floor {
                        outline,
                        holes: Vec::new(),
                        hole_curves: Vec::new(),
                    });
                } else if cx.previewing && open && i + 1 == count {
                    // Too few corners for a slab: the preview shows the side drawn so far.
                    side = Curve::polyline(outline, false).ok();
                }
            }
            floors
        };
        let mut add: Vec<Shape> = side.map(Shape::Curve).into_iter().collect();
        if floors.is_empty() {
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        // Slabs are drawn on the current level, at its height.
        let level = cx.doc.state().levels.current();
        let mut floors = floors;
        if let Some(level) = level {
            let points = floors.iter_mut().flat_map(|floor| {
                floor
                    .outline
                    .iter_mut()
                    .chain(floor.holes.iter_mut().flatten())
            });
            points.for_each(|p| p[2] = level.elevation);
        }
        let unit = cx.doc.state().unit.millimetres();
        let values = settings(cx, unit);
        // A slab made from walls keeps the record of the walls it follows.
        let follows = (cx.mode == Some(FROM_WALLS)).then(|| FollowsWalls {
            walls: walls_picked(cx),
            measure: edge_of(cx).measure(),
            offset: 0.0,
        });
        for floor in &floors {
            let solids = slabs::solids(&floor.outline, &floor.holes, &values, unit)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if cx.previewing {
                add.extend(solids.into_iter().map(Shape::Body));
                continue;
            }
            let mut slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, floor.outline.clone());
            for (n, hole) in floor.holes.iter().enumerate() {
                slab = slab.with_input(&slabs::hole(n), hole.clone());
                if let Some(&curve) = floor.hole_curves.get(n) {
                    slab.link_hole(n, curve);
                }
            }
            slab.values.clone_from(&values);
            if let Some(record) = &follows {
                slab.values.insert(FOLLOWS.to_owned(), record_value(record));
            }
            slab.level = level.map(|level| OnLevel {
                id: level.id,
                reaches_above: false,
            });
            add.push(Shape::Opo(slab));
        }
        Ok(Made {
            add,
            message: (!cx.previewing).then(|| Message::new("done.slab")),
            ..Made::default()
        })
    }
}

/// The settings the options ask for: only what differs from the type's own.
fn settings(cx: &Context<'_>, unit: f64) -> slabs::Values {
    let typed = cx.name(REFERENCE);
    let face = FACES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&typed));
    slabs::new_values(
        face.map_or("top", |(_, face)| face),
        cx.number(OFFSET) * unit,
    )
}

/// The slabs of the picked curves: each outline that lies in no other, with those inside it as its
/// holes. Fails when a picked curve is not a closed flat polyline.
fn picked(cx: &Context<'_>) -> Result<Vec<Floor>, Message> {
    let mut rings = Vec::new();
    for &id in objects(cx, 0) {
        let curve = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve());
        let ring = curve.and_then(ring);
        rings.push(ring.ok_or_else(|| Message::new("error.slab.closed"))?);
    }
    // A ring lies in another when its first corner does; picked outlines do not cross.
    let inside: Vec<Vec<usize>> = (0..rings.len())
        .map(|i| {
            (0..rings.len())
                .filter(|&j| j != i && contains(&rings[j], rings[i][0]))
                .collect()
        })
        .collect();
    let ids = objects(cx, 0);
    let floors = (0..rings.len())
        // Rings at an even depth are outlines; those one deeper are their holes.
        .filter(|&i| inside[i].len().is_multiple_of(2))
        .map(|i| Floor {
            outline: rings[i].clone(),
            holes: (0..rings.len())
                .filter(|&h| inside[h].len() == inside[i].len() + 1 && inside[h].contains(&i))
                .map(|h| rings[h].clone())
                .collect(),
            hole_curves: (0..rings.len())
                .filter(|&h| inside[h].len() == inside[i].len() + 1 && inside[h].contains(&i))
                .map(|h| ids[h])
                .collect(),
        })
        .collect();
    Ok(floors)
}

/// The outlines drawn so far: the corners between one Enter and the next, the open one last. An
/// Enter with no corners closes nothing.
fn outlines(values: &[Value]) -> Vec<Vec<Point>> {
    let mut outlines = Vec::new();
    let mut run = Vec::new();
    for value in values {
        if *value == Value::Empty {
            if !run.is_empty() {
                outlines.push(std::mem::take(&mut run));
            }
        } else if let Some(p) = value.point() {
            run.push(p);
        }
    }
    if !run.is_empty() {
        outlines.push(run);
    }
    outlines
}

/// The corners since the last Enter, which closed the outline before them.
fn corners_since_enter(values: &[Value]) -> Vec<Point> {
    let start = values
        .iter()
        .rposition(|v| *v == Value::Empty)
        .map_or(0, |i| i + 1);
    values[start..].iter().filter_map(Value::point).collect()
}

/// The corners of a closed flat polyline, the last not repeating the first.
fn ring(curve: &Curve) -> Option<Vec<Point>> {
    let Curve::Polyline { points, closed } = curve else {
        return None;
    };
    let mut points = points.clone();
    let repeated =
        points.len() > 1 && curva_kernel::gap(points[0], points[points.len() - 1]) < 1e-9;
    if repeated {
        points.pop();
    }
    let z = points.first()?[2];
    let flat = points.iter().all(|p| (p[2] - z).abs() < 1e-9);
    ((*closed || repeated) && flat && points.len() >= 3).then_some(points)
}

/// Whether `p` is inside the outline `ring`, in plan.
fn contains(ring: &[Point], p: Point) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    fn slabs(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .cloned()
            .collect()
    }

    #[test]
    fn corners_and_enter_make_a_slab() {
        let mut doc = Document::default();
        // The first Enter closes the outline; the command then waits for the next, until Enter.
        let processor = run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert!(processor.is_running());
        let processor = run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", "", ""],
        );
        assert!(!processor.is_running());
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        assert_eq!(slabs[0].opo_type, "IfcSlab");
        assert_eq!(slabs[0].inputs["boundary"].len(), 4);
        // A new slab is made with the newer object, and no other setting is changed.
        assert_eq!(slabs[0].values.len(), 1, "{:?}", slabs[0].values);
        assert_eq!(slabs[0].values["object_version"], "IfcSlab-newer");
        assert!(slabs[0].built.is_some());
    }

    #[test]
    fn the_reference_and_offset_are_kept_with_the_slab() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "slab",
                "reference",
                "bottom",
                "offset",
                "-200",
                "0,0",
                "6000,0",
                "6000,4000",
                "",
                "",
            ],
        );
        let slabs = slabs(&doc);
        assert_eq!(slabs[0].values["reference"], "bottom");
        assert_eq!(slabs[0].values["elevation_offset"], -0.2);
    }

    #[test]
    fn each_enter_asks_for_the_next_slab_until_an_enter_with_no_corners_ends_it() {
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &[
                "slab",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
                "10000,0",
                "12000,0",
                "12000,2000",
                "10000,2000",
                "",
                "",
            ],
        );
        assert!(!processor.is_running());
        assert_eq!(slabs(&doc).len(), 2, "one slab for each outline");
    }

    /// The slab made from a 6 m by 4 m outline with a 1 m square hole picked, and the hole's curve.
    fn slab_with_hole_curve(doc: &mut Document) -> (u64, u64) {
        run(doc, &["rectangle", "0,0", "6000,4000"]);
        run(doc, &["rectangle", "1000,1000", "2000,2000"]);
        let curve = doc.state().objects.last().expect("a hole curve").id;
        let mut processor = crate::Processor::default();
        processor.submit(doc, "slab");
        processor.submit(doc, "curves");
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        doc.select(&ids);
        processor.submit(doc, "");
        let slab = doc
            .state()
            .objects
            .iter()
            .find(|o| doc.opo_object(o.id).is_some())
            .expect("a slab")
            .id;
        (slab, curve)
    }

    /// Makes an edit the way a command ends: refreshed, then recorded as one undo step.
    fn one_step(doc: &mut Document, edit: impl FnOnce(&mut Document)) {
        let before = doc.state().clone();
        edit(doc);
        doc.refresh_history();
        doc.record_change(before);
    }

    /// The smallest x of the slab's first hole, in the model's millimetres.
    fn hole_min_x(doc: &Document, slab: u64) -> f64 {
        doc.opo_object(slab).expect("slab").inputs[&curva_architecture::slabs::hole(0)]
            .iter()
            .map(|p| p[0])
            .fold(f64::MAX, f64::min)
    }

    #[test]
    fn a_hole_follows_its_curve_when_reshaped_and_undo_takes_it_back() {
        // Untested in the cloud until the run: written without a build on this PC.
        let mut doc = Document::default();
        let (slab, curve) = slab_with_hole_curve(&mut doc);
        let wider = curva_kernel::Curve::polyline(
            vec![
                [500.0, 1000.0, 0.0],
                [2000.0, 1000.0, 0.0],
                [2000.0, 2000.0, 0.0],
                [500.0, 2000.0, 0.0],
            ],
            true,
        )
        .expect("a closed rectangle");
        one_step(&mut doc, |d| {
            d.replace_shape(curve, curva_document::Shape::Curve(wider))
        });
        assert!(
            (hole_min_x(&doc, slab) - 500.0).abs() < 1e-6,
            "reshaped with its curve"
        );
        assert!(doc.undo(), "the reshape is one step");
        assert!(
            (hole_min_x(&doc, slab) - 1000.0).abs() < 1e-6,
            "undo takes it back"
        );
    }

    #[test]
    fn a_hole_follows_its_curve_when_moved_and_undo_takes_it_back() {
        // Untested in the cloud until the run: written without a build on this PC.
        let mut doc = Document::default();
        let (slab, curve) = slab_with_hole_curve(&mut doc);
        assert!((hole_min_x(&doc, slab) - 1000.0).abs() < 1e-6);
        one_step(&mut doc, |d| d.translate(&[curve], [1000.0, 0.0, 0.0]));
        assert!(
            (hole_min_x(&doc, slab) - 2000.0).abs() < 1e-6,
            "moved with its curve"
        );
        assert!(doc.undo(), "the move is one step");
        assert!(
            (hole_min_x(&doc, slab) - 1000.0).abs() < 1e-6,
            "undo takes it back"
        );
    }

    #[test]
    fn a_hole_keeps_its_last_outline_when_its_curve_is_deleted_and_undo_restores_the_link() {
        // Untested in the cloud until the run: written without a build on this PC.
        let mut doc = Document::default();
        let (slab, curve) = slab_with_hole_curve(&mut doc);
        one_step(&mut doc, |d| d.remove(&[curve]));
        assert!(
            (hole_min_x(&doc, slab) - 1000.0).abs() < 1e-6,
            "the hole stays"
        );
        let object = doc.opo_object(slab).expect("slab");
        assert!(object.hole_curves[0].is_none(), "and follows nothing");
        assert!(doc.undo(), "the delete is one step");
        let object = doc.opo_object(slab).expect("slab");
        assert_eq!(object.hole_curves[0], Some(curve), "undo links it again");
    }

    #[test]
    fn a_copy_with_its_curve_follows_the_copied_curve_and_a_copy_alone_keeps_its_hole() {
        // Untested in the cloud until the run: written without a build on this PC.
        let mut doc = Document::default();
        let (slab, curve) = slab_with_hole_curve(&mut doc);
        let mut with_curve = Vec::new();
        one_step(&mut doc, |d| {
            with_curve = d.copy(&[slab, curve], [0.0, 6000.0, 0.0])
        });
        let copy_slab = with_curve
            .iter()
            .copied()
            .find(|id| doc.opo_object(*id).is_some())
            .expect("the copied slab");
        let copy_curve = with_curve
            .iter()
            .copied()
            .find(|id| doc.opo_object(*id).is_none())
            .expect("the copied curve");
        one_step(&mut doc, |d| d.translate(&[copy_curve], [500.0, 0.0, 0.0]));
        assert!(
            (hole_min_x(&doc, copy_slab) - 1500.0).abs() < 1e-6,
            "the copy follows its copy"
        );
        assert!(
            (hole_min_x(&doc, slab) - 1000.0).abs() < 1e-6,
            "the original is not moved"
        );
        assert!(doc.undo());
        let mut alone = Vec::new();
        one_step(&mut doc, |d| alone = d.copy(&[slab], [0.0, 12000.0, 0.0]));
        let alone_slab = *alone
            .iter()
            .find(|id| doc.opo_object(**id).is_some())
            .expect("the slab copy");
        one_step(&mut doc, |d| d.translate(&[curve], [1000.0, 0.0, 0.0]));
        assert!(
            (hole_min_x(&doc, alone_slab) - 1000.0).abs() < 1e-6,
            "a copy alone keeps its hole"
        );
        assert!(doc.undo());
    }

    #[test]
    fn a_hole_moves_once_when_its_slab_and_its_curve_move_together() {
        let mut doc = Document::default();
        let (slab, curve) = slab_with_hole_curve(&mut doc);
        one_step(&mut doc, |d| {
            d.translate(&[slab, curve], [1000.0, 0.0, 0.0])
        });
        assert!((hole_min_x(&doc, slab) - 2000.0).abs() < 1e-6, "moved once");
        assert!(doc.undo(), "the move is one step");
        assert!(
            (hole_min_x(&doc, slab) - 1000.0).abs() < 1e-6,
            "undo takes it back"
        );
    }

    #[test]
    fn a_hole_follows_its_slab_and_then_a_change_to_its_curve_and_undo_takes_both_back() {
        let mut doc = Document::default();
        let (slab, curve) = slab_with_hole_curve(&mut doc);
        one_step(&mut doc, |d| d.translate(&[slab], [1000.0, 0.0, 0.0]));
        assert!(
            (hole_min_x(&doc, slab) - 2000.0).abs() < 1e-6,
            "the slab takes its hole"
        );
        let wider = curva_kernel::Curve::polyline(
            vec![
                [500.0, 1000.0, 0.0],
                [2000.0, 1000.0, 0.0],
                [2000.0, 2000.0, 0.0],
                [500.0, 2000.0, 0.0],
            ],
            true,
        )
        .expect("a closed rectangle");
        one_step(&mut doc, |d| {
            d.replace_shape(curve, curva_document::Shape::Curve(wider))
        });
        assert!(
            (hole_min_x(&doc, slab) - 1500.0).abs() < 1e-6,
            "the curve's change is kept"
        );
        assert!(doc.undo());
        assert!(
            (hole_min_x(&doc, slab) - 2000.0).abs() < 1e-6,
            "undo the curve"
        );
        assert!(doc.undo());
        assert!(
            (hole_min_x(&doc, slab) - 1000.0).abs() < 1e-6,
            "undo the slab"
        );
    }

    #[test]
    fn a_curve_inside_another_is_its_hole() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "curves");
        doc.select(&ids);
        processor.submit(&mut doc, "");
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1, "one slab with a hole");
        assert_eq!(slabs[0].inputs["hole 0"].len(), 4);
        assert!(slabs[0].built.is_some());
    }

    /// A slab with a hole, moved by 1000 along x: its hole moves with it, so the hole's first corner
    /// moves by the same amount.
    #[test]
    fn a_slab_hole_moves_with_its_slab() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "curves");
        doc.select(&ids);
        processor.submit(&mut doc, "");
        let before = slabs(&doc)[0].inputs["hole 0"][0];
        let slab = doc
            .state()
            .objects
            .iter()
            .find(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|p| p.opo_type.starts_with("IfcSlab"))
            })
            .unwrap()
            .id;
        one_step(&mut doc, |d| d.translate(&[slab], [1000.0, 0.0, 0.0]));
        let after = slabs(&doc)[0].inputs["hole 0"][0];
        assert!(
            (after[0] - before[0] - 1000.0).abs() < 1e-9,
            "{before:?} {after:?}"
        );
        assert!((after[1] - before[1]).abs() < 1e-9);
    }

    #[test]
    fn a_slab_is_drawn_on_the_current_level_and_moves_with_it() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        doc.set_current_level(first);
        run(&mut doc, &["slab", "0,0", "6000,0", "6000,4000", "", ""]);
        let slab = slabs(&doc).remove(0);
        assert_eq!(slab.level.map(|l| l.id), Some(first));
        assert_eq!(slab.inputs["boundary"][0][2], 3000.0);
        doc.set_level_elevation(first, 3500.0);
        assert_eq!(slabs(&doc)[0].inputs["boundary"][2][2], 3500.0);
        let id = doc.state().objects.last().expect("the slab").id;
        assert!(doc.put_on_level(id, Some(ground)));
        assert_eq!(slabs(&doc)[0].inputs["boundary"][1][2], 0.0);
        assert!(!slabs(&doc)[0].values.contains_key("elevation_offset"));
    }

    #[test]
    fn the_preview_shows_the_slab_before_it_is_made() {
        let mut doc = Document::default();
        let mut processor = crate::Processor::default();
        for typed in ["slab", "0,0", "6000,0"] {
            processor.submit(&mut doc, typed);
        }
        let shown = processor.preview(&doc, Some([6000.0, 4000.0, 0.0]), "");
        assert!(!shown.is_empty());
        assert!(
            doc.state().objects.is_empty(),
            "the preview changed the model"
        );
    }
}

/// The walls a FromWalls slab is made from: those picked, or else every wall on the current level,
/// or on no level when there is none.
fn walls_picked(cx: &Context<'_>) -> Vec<u64> {
    let picked = objects(cx, 0);
    if !picked.is_empty() {
        return picked.to_vec();
    }
    if let Some(level) = cx.doc.state().levels.current() {
        return cx.doc.state().levels.walls_on_level(level.id);
    }
    cx.doc
        .state()
        .objects
        .iter()
        .filter(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == WALL_TYPE))
        .map(|o| o.id)
        .collect()
}

/// The edge the `Edge` option names; the outer face when it names none.
fn edge_of(cx: &Context<'_>) -> Edge {
    match cx.name(EDGE).as_str() {
        "Center" => Edge::Center,
        "Inner" => Edge::Inner,
        _ => Edge::OuterFace,
    }
}

/// The floors of the walls picked, or of every wall on the current level when none is picked, each
/// outline at the edge the `Edge` option names. The outline is the walls' own, and the slab is then
/// made as any other slab outline is.
fn from_walls(cx: &Context<'_>) -> Result<Vec<Floor>, Message> {
    let walls = walls_picked(cx);
    let loops = walls_outline(cx.doc, &walls, edge_of(cx))
        .map_err(|e| Message::with("error.geometry", vec![e]))?;
    Ok(loops
        .into_iter()
        .map(|outline| Floor {
            outline,
            holes: Vec::new(),
        })
        .collect())
}
