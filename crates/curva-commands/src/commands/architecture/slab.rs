//! `Slab` (spec `docs/specs/slabs.md`): click the corners of the outline and press Enter, or choose
//! `Curves` and pick closed polylines, where one inside another is a hole. After each outline's
//! Enter the command asks for the next one, until an Enter with no corners ends it. The preview is the real
//! slab. Options: `Offset`, up or down from the height drawn on, and `Reference`, the face that
//! sits there.

use super::wall::OFFSET;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::loops::{
    StoredEdge, circle_of, is_curved, join, loop_edges, loop_points, pieces_of,
};
use curva_document::opo::{Edge, OpoObject};
use curva_kernel::{Curve, Point};

const REFERENCE: &str = "Reference";
const CURVES: &str = "Curves";
const START: &str = "prompt.slab.start";
const NEXT: &str = "prompt.slab.next";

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
    /// The true curve of the outline, where it is a circle; `outline` is its samples then.
    outline_curve: Option<Vec<StoredEdge>>,
    holes: Vec<Vec<Point>>,
    hole_curves: Vec<Option<Vec<StoredEdge>>>,
}

impl Recipe for Slab {
    const NAME: &'static str = "slab";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(REFERENCE, "Top"),
        OptionDef::mode(CURVES),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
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
        let floors = if cx.mode == Some(CURVES) {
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
                        outline_curve: None,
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
        for floor in &floors {
            let hole_edges: Vec<Vec<Edge>> = floor
                .holes
                .iter()
                .zip(&floor.hole_curves)
                .map(|(hole, curve)| edges_of(hole, curve.as_deref()))
                .collect();
            let solids = slabs::solids_of_loops(
                &edges_of(&floor.outline, floor.outline_curve.as_deref()),
                &hole_edges,
                &values,
                unit,
            )
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if cx.previewing {
                add.extend(solids.into_iter().map(Shape::Body));
                continue;
            }
            let mut slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, floor.outline.clone());
            if let Some(edges) = floor.outline_curve.as_ref().filter(|e| is_curved(e)) {
                slab.curves.insert(BOUNDARY.to_owned(), edges.clone());
            }
            for (n, hole) in floor.holes.iter().enumerate() {
                slab = slab.with_input(&slabs::hole(n), hole.clone());
                if let Some(Some(edges)) = floor
                    .hole_curves
                    .get(n)
                    .map(|e| e.as_ref().filter(|e| is_curved(e)))
                {
                    slab.curves.insert(slabs::hole(n), edges.clone());
                }
            }
            slab.values.clone_from(&values);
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
/// holes. Open lines, arcs and polyline pieces are joined into loops first. Fails when a picked
/// curve is not a closed flat polyline, a circle, or a piece that joins into a closed loop.
fn picked(cx: &Context<'_>) -> Result<Vec<Floor>, Message> {
    let not_closed = || Message::new("error.slab.closed");
    let mut rings: Vec<Loop> = Vec::new();
    let mut pieces = Vec::new();
    for &id in objects(cx, 0) {
        let curve = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .ok_or_else(not_closed)?;
        if let Some(edge) = circle_of(curve) {
            let stored = vec![edge];
            rings.push((loop_points(&stored), Some(stored)));
        } else if let Some(points) = ring(curve) {
            rings.push((points, None));
        } else {
            pieces.extend(pieces_of(curve).ok_or_else(not_closed)?);
        }
    }
    for stored in join(pieces).ok_or_else(not_closed)? {
        let points = loop_points(&stored);
        if points.len() < 3 {
            return Err(not_closed());
        }
        rings.push((points, Some(stored)));
    }
    // A ring lies in another when its first corner does; picked outlines do not cross.
    let inside: Vec<Vec<usize>> = (0..rings.len())
        .map(|i| {
            (0..rings.len())
                .filter(|&j| j != i && contains(&rings[j].0, rings[i].0[0]))
                .collect()
        })
        .collect();
    let floors = (0..rings.len())
        // Rings at an even depth are outlines; those one deeper are their holes.
        .filter(|&i| inside[i].len().is_multiple_of(2))
        .map(|i| {
            let is_hole =
                |h: usize| inside[h].len() == inside[i].len() + 1 && inside[h].contains(&i);
            Floor {
                outline: rings[i].0.clone(),
                outline_curve: rings[i].1.clone(),
                holes: (0..rings.len())
                    .filter(|&h| is_hole(h))
                    .map(|h| rings[h].0.clone())
                    .collect(),
                hole_curves: (0..rings.len())
                    .filter(|&h| is_hole(h))
                    .map(|h| rings[h].1.clone())
                    .collect(),
            }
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

/// A loop as its sampled corners and, when it has a curve, its stored edges.
type Loop = (Vec<Point>, Option<Vec<StoredEdge>>);

/// The kernel edges a loop is solved from: its stored edges where they have an exact form,
/// otherwise its corners as straight sides.
fn edges_of(points: &[Point], stored: Option<&[StoredEdge]>) -> Vec<Edge> {
    if let Some(edges) = stored.and_then(loop_edges) {
        return edges;
    }
    let n = points.len();
    (0..n)
        .map(|i| Edge::Line(points[i], points[(i + 1) % n]))
        .collect()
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
    use curva_document::loops::{CIRCLE_SAMPLES, StoredEdge};
    use curva_document::opo::{BOUNDARY, OpoObject};
    use curva_kernel::Curve;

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

    #[test]
    fn joined_lines_and_an_arc_make_one_slab_outline_that_keeps_its_arc() {
        let mut doc = Document::default();
        let a = doc.add(Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [1000.0, 0.0, 0.0],
        });
        let b = doc.add(Curve::Line {
            start: [1000.0, 0.0, 0.0],
            end: [1000.0, 1000.0, 0.0],
        });
        // The top side is an arc through (500, 1200) from (1000, 1000) to (0, 1000): centre (500, 475),
        // radius 725.
        let radius = 725.0;
        let x = [500.0 / radius, 525.0 / radius, 0.0];
        let y = [-525.0 / radius, 500.0 / radius, 0.0];
        let sweep = (525.0_f64).atan2(-500.0) - (525.0_f64).atan2(500.0);
        let arc = doc.add(Curve::Arc {
            centre: [500.0, 475.0, 0.0],
            radius,
            x,
            y,
            sweep,
        });
        let d = doc.add(Curve::Line {
            start: [0.0, 1000.0, 0.0],
            end: [0.0, 0.0, 0.0],
        });
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "curves");
        doc.select(&[a, b, arc, d]);
        processor.submit(&mut doc, "");
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1, "one slab from the joined pieces");
        let stored = slabs[0].curves.get(BOUNDARY).expect("its loop is kept");
        assert!(
            stored.iter().any(|e| matches!(e, StoredEdge::Arc { .. })),
            "the arc is kept"
        );
        assert!(slabs[0].built.is_some());
    }

    #[test]
    fn a_picked_circle_keeps_its_true_curve_and_is_as_wide_as_the_circle() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([0.0, 0.0, 0.0], 3000.0).expect("a circle"));
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "curves");
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1, "one slab from the circle");
        assert!(matches!(
            slabs[0].curves.get(BOUNDARY).map(Vec::as_slice),
            Some([StoredEdge::Circle { .. }])
        ));
        assert_eq!(slabs[0].inputs[BOUNDARY].len(), CIRCLE_SAMPLES);
        assert!(slabs[0].built.is_some());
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
        doc.translate(&[slab], [1000.0, 0.0, 0.0]);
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
