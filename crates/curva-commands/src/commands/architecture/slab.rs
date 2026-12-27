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
use curva_document::opo::OpoObject;
use curva_kernel::{Body, Curve, Point, join};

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
    holes: Vec<Vec<Point>>,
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
                    .curves_or_surfaces()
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
        // Each floor is paired with the answer whose options it takes; a picked curve has none and
        // takes the options as they stand.
        let (floors, answers) = if cx.mode == Some(CURVES) {
            let floors = picked(cx)?;
            let answers = vec![None; floors.len()];
            (floors, answers)
        } else {
            let open = matches!(cx.values.last(), Some(value) if *value != Value::Empty);
            let runs = outline_runs(cx.values);
            let count = runs.len();
            let mut floors = Vec::new();
            let mut answers = Vec::new();
            for (i, (answer, outline)) in runs.into_iter().enumerate() {
                if outline.len() >= 3 {
                    floors.push(Floor {
                        outline,
                        holes: Vec::new(),
                    });
                    answers.push(Some(answer));
                } else if cx.previewing && open && i + 1 == count {
                    // Too few corners for a slab: the preview shows the side drawn so far.
                    side = Curve::polyline(outline, false).ok();
                }
            }
            (floors, answers)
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
        for (floor, answer) in floors.iter().zip(answers) {
            // The slab takes the options it was drawn with, so a later change leaves it as it was.
            let at = answer.map(|i| cx.at_answer(i));
            let values = settings(at.as_ref().unwrap_or(cx), unit);
            let solids = slabs::solids(&floor.outline, &floor.holes, &values, unit)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if cx.previewing {
                add.extend(solids.into_iter().map(Shape::Body));
                continue;
            }
            let mut slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, floor.outline.clone());
            for (n, hole) in floor.holes.iter().enumerate() {
                slab = slab.with_input(&slabs::hole(n), hole.clone());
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
/// holes. A picked surface gives its outline. Fails when a picked curve or surface is not closed and flat.
fn picked(cx: &Context<'_>) -> Result<Vec<Floor>, Message> {
    // A chord of a curve is within one millimetre of it, whatever the model's unit.
    let tol = 1.0 / cx.doc.state().unit.millimetres();
    let mut rings = Vec::new();
    for &id in objects(cx, 0) {
        let shape = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| &o.shape);
        let found = match shape.and_then(|s| s.curve().map(|c| ring(c, tol))) {
            Some(ring) => ring.map(|ring| vec![ring]),
            None => shape
                .and_then(|s| s.body())
                .and_then(|body| surface_rings(body, tol)),
        };
        rings.extend(found.ok_or_else(|| Message::new("error.slab.closed"))?);
    }
    // A ring lies in another when its first corner does; picked outlines do not cross.
    let inside: Vec<Vec<usize>> = (0..rings.len())
        .map(|i| {
            (0..rings.len())
                .filter(|&j| j != i && contains(&rings[j], rings[i][0]))
                .collect()
        })
        .collect();
    let floors = (0..rings.len())
        // Rings at an even depth are outlines; those one deeper are their holes.
        .filter(|&i| inside[i].len().is_multiple_of(2))
        .map(|i| Floor {
            outline: rings[i].clone(),
            holes: (0..rings.len())
                .filter(|&h| inside[h].len() == inside[i].len() + 1 && inside[h].contains(&i))
                .map(|h| rings[h].clone())
                .collect(),
        })
        .collect();
    Ok(floors)
}

/// The outlines of the corners given, each with the answer of its last corner, which is the answer
/// whose options it takes. An Enter closes an outline.
fn outline_runs(values: &[Value]) -> Vec<(usize, Vec<Point>)> {
    let mut runs = Vec::new();
    let mut run: Vec<Point> = Vec::new();
    let mut last = 0;
    for (i, value) in values.iter().enumerate() {
        if *value == Value::Empty {
            if !run.is_empty() {
                runs.push((last, std::mem::take(&mut run)));
            }
        } else if let Some(p) = value.point() {
            run.push(p);
            last = i;
        }
    }
    if !run.is_empty() {
        runs.push((last, run));
    }
    runs
}

/// The outlines of a flat surface: each of its closed loops, the outer one and any holes. A surface
/// with no closed loop is refused.
fn surface_rings(body: &Body, tol: f64) -> Option<Vec<Vec<Point>>> {
    let edges = body.edge_curves().ok()?;
    let rings: Vec<Vec<Point>> = join(&edges)
        .ok()?
        .iter()
        .filter_map(|(_, curve)| ring(curve, tol))
        .collect();
    (!rings.is_empty()).then_some(rings)
}

/// The most divisions a curve is given, so a curve that never comes within `tol` still ends.
const MAX_DIVISIONS: usize = 4096;

/// The corners of a closed flat curve from its pieces: a straight piece keeps only its two ends, so
/// a long side stays one side; a curved piece is divided within `tol`; and every joint between
/// pieces is an exact corner. A curve that is not made of pieces is divided as a whole.
fn divided_ring(curve: &Curve, tol: f64) -> Option<Vec<Point>> {
    if !curve.is_closed().ok()? {
        return None;
    }
    let mut corners: Vec<Point> = Vec::new();
    if let Curve::Compound { segments } = curve {
        for segment in segments {
            for p in piece_corners(segment, tol)? {
                if corners
                    .last()
                    .is_none_or(|q| curva_kernel::gap(*q, p) > 1e-9)
                {
                    corners.push(p);
                }
            }
        }
        // The last piece ends where the first begins: that corner is not repeated.
        if corners.len() > 1 && curva_kernel::gap(corners[0], corners[corners.len() - 1]) < 1e-9 {
            corners.pop();
        }
    } else {
        corners = chord_corners(curve, true, tol)?;
    }
    let z = corners.first()?[2];
    let flat = corners.iter().all(|p| (p[2] - z).abs() < 1e-9);
    (flat && corners.len() >= 3).then_some(corners)
}

/// The corners of one piece of a closed curve, from its start to its end, both included.
fn piece_corners(curve: &Curve, tol: f64) -> Option<Vec<Point>> {
    match curve {
        Curve::Line { start, end } => Some(vec![*start, *end]),
        Curve::Polyline { points, .. } => Some(points.clone()),
        _ => chord_corners(curve, false, tol),
    }
}

/// Corners along one curve, divided so each chord lies within `tol` of it: the midpoint of every
/// chord is compared with the curve's own midpoint between its ends, and the count doubles until
/// they agree. A closed curve gives its corners without repeating the start; an open one gives both
/// ends.
fn chord_corners(curve: &Curve, closed: bool, tol: f64) -> Option<Vec<Point>> {
    let mut segments = 4;
    loop {
        let corners = curve.divided(segments).ok()?;
        let middles = curve.divided(2 * segments).ok()?;
        let worst = (0..segments)
            .map(|i| {
                let next = if closed { (i + 1) % segments } else { i + 1 };
                let (a, b, m) = (corners[i], corners[next], middles[2 * i + 1]);
                let chord = [
                    (a[0] + b[0]) / 2.0,
                    (a[1] + b[1]) / 2.0,
                    (a[2] + b[2]) / 2.0,
                ];
                (m[0] - chord[0])
                    .hypot(m[1] - chord[1])
                    .hypot(m[2] - chord[2])
            })
            .fold(0.0_f64, f64::max);
        if worst <= tol || segments >= MAX_DIVISIONS {
            return Some(corners);
        }
        segments *= 2;
    }
}

/// The corners since the last Enter, which closed the outline before them.
fn corners_since_enter(values: &[Value]) -> Vec<Point> {
    let start = values
        .iter()
        .rposition(|v| *v == Value::Empty)
        .map_or(0, |i| i + 1);
    values[start..].iter().filter_map(Value::point).collect()
}

/// The corners of a closed flat curve, the last not repeating the first. A polyline's own corners
/// are kept; any other curve, such as an arc or a spline, is divided within `tol` of it.
fn ring(curve: &Curve, tol: f64) -> Option<Vec<Point>> {
    let Curve::Polyline { points, closed } = curve else {
        return divided_ring(curve, tol);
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

    #[test]
    fn a_slab_keeps_the_offset_it_was_drawn_with_when_a_later_offset_is_typed() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "slab",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
                "Offset",
                "300",
                "10000,0",
                "12000,0",
                "12000,2000",
                "10000,2000",
                "",
                "",
            ],
        );
        let made = slabs(&doc);
        assert_eq!(made.len(), 2);
        assert_ne!(made[0].values, made[1].values, "each keeps its own offset");
    }

    /// Built volume of a slab's solids, in the model's cubic units.
    fn slab_volume(doc: &Document, slab: u64) -> f64 {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == slab)
            .and_then(|o| o.shape.as_instance())
            .map(|i| {
                doc.instance_shapes(&i)
                    .iter()
                    .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
                    .sum()
            })
            .unwrap_or(0.0)
    }

    /// A flat rectangular surface 6 m by 4 m, picked with the Curves option: it makes a slab of the
    /// same volume as the slab drawn from the same four corners.
    #[test]
    fn a_flat_rectangular_surface_makes_the_same_slab_as_its_corners() {
        let mut drawn = Document::default();
        run(
            &mut drawn,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", "", ""],
        );
        let drawn_id = drawn
            .state()
            .objects
            .iter()
            .find(|o| drawn.opo_object(o.id).is_some())
            .expect("the slab")
            .id;
        let drawn_volume = slab_volume(&drawn, drawn_id);

        let outline = curva_kernel::Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [6000.0, 0.0, 0.0],
                [6000.0, 4000.0, 0.0],
                [0.0, 4000.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let mut doc = Document::default();
        let surface = doc.add_body(curva_kernel::Body::planar(&[outline]).unwrap());
        doc.select(&[surface]);
        run(&mut doc, &["slab", "Curves", "", ""]);
        let made = slabs(&doc);
        assert_eq!(made.len(), 1, "the surface should make one slab");
        assert_eq!(made[0].inputs["boundary"].len(), 4, "four sides");
        let id = doc
            .state()
            .objects
            .iter()
            .find(|o| doc.opo_object(o.id).is_some())
            .expect("the slab")
            .id;
        let volume = slab_volume(&doc, id);
        assert!(
            (volume - drawn_volume).abs() <= drawn_volume * 1e-6,
            "surface slab {volume}, drawn slab {drawn_volume}"
        );
    }

    /// A flat surface 6 m by 4 m with a 1 m square hole becomes a slab with the hole out: the
    /// drawn 6 m by 4 m slab less the hole's share.
    #[test]
    fn a_flat_surface_with_a_hole_makes_a_slab_with_the_hole_out() {
        let mut drawn = Document::default();
        run(
            &mut drawn,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", "", ""],
        );
        let drawn_id = drawn
            .state()
            .objects
            .iter()
            .find(|o| drawn.opo_object(o.id).is_some())
            .expect("the slab")
            .id;
        let drawn_volume = slab_volume(&drawn, drawn_id);

        let outer = curva_kernel::Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [6000.0, 0.0, 0.0],
                [6000.0, 4000.0, 0.0],
                [0.0, 4000.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let hole = curva_kernel::Curve::polyline(
            vec![
                [2500.0, 1500.0, 0.0],
                [3500.0, 1500.0, 0.0],
                [3500.0, 2500.0, 0.0],
                [2500.0, 2500.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let mut doc = Document::default();
        let surface = doc.add_body(curva_kernel::Body::planar(&[outer, hole]).unwrap());
        doc.select(&[surface]);
        run(&mut doc, &["slab", "Curves", "", ""]);
        let made = slabs(&doc);
        assert_eq!(
            made.len(),
            1,
            "the surface with a hole should make one slab"
        );
        let id = doc
            .state()
            .objects
            .iter()
            .find(|o| doc.opo_object(o.id).is_some())
            .expect("the slab")
            .id;
        let volume = slab_volume(&doc, id);
        let expected = drawn_volume * 23.0 / 24.0;
        assert!(
            (volume - expected).abs() <= expected * 1e-6,
            "slab {volume}, expected {expected}: the drawn slab {drawn_volume} less the hole"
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

#[cfg(test)]
mod curve_rings {
    use super::*;

    /// A rectangle 4000 by 2000 with its corners rounded by 300, as lines and arcs.
    #[test]
    fn a_rounded_rectangle_keeps_its_straight_sides_and_divides_only_its_arcs() {
        let rectangle = Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [4000.0, 0.0, 0.0],
                [4000.0, 2000.0, 0.0],
                [0.0, 2000.0, 0.0],
            ],
            true,
        )
        .expect("a rectangle");
        let rounded = rectangle.fillet_corners(300.0).expect("rounded corners");
        let corners = divided_ring(&rounded, 1.0).expect("a ring");
        let mut looped = corners.clone();
        looped.push(corners[0]);
        let side =
            |on: fn(&Point) -> bool| looped.windows(2).filter(|w| on(&w[0]) && on(&w[1])).count();
        assert_eq!(side(|p| p[1].abs() < 1e-6), 1, "the bottom is one side");
        assert_eq!(
            side(|p| (p[0] - 4000.0).abs() < 1e-6),
            1,
            "the right is one side"
        );
        assert_eq!(
            side(|p| (p[1] - 2000.0).abs() < 1e-6),
            1,
            "the top is one side"
        );
        assert_eq!(side(|p| p[0].abs() < 1e-6), 1, "the left is one side");
        assert!(corners.len() > 8, "the arcs are divided");
    }
}
