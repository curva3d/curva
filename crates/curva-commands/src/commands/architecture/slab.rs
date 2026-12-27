//! `Slab` (spec `docs/specs/slabs.md`): click the corners of the outline and press Enter, or choose
//! `Curves` and pick closed polylines, where one inside another is a hole. After each outline's
//! Enter the command asks for the next one, until an Enter with no corners ends it. The preview is the real
//! slab. Options: `Offset`, up or down from the height drawn on, and `Reference`, the face that
//! sits there.

use super::wall::OFFSET;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value, run_points};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::OpoObject;
use curva_document::outline_join::{RegionError, face_picks, regions};
use curva_kernel::{Curve, Point};

const REFERENCE: &str = "Reference";
const CURVES: &str = "Curves";
const THREE: &str = "3Point";
const SURFACE: &str = "FromSurface";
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
        OptionDef::mode(THREE),
        OptionDef::mode(SURFACE),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == REFERENCE).then(|| FACES.iter().map(|(name, _)| (*name).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(SURFACE) {
            return vec![StepDef::faces("prompt.slab.surface").offering(&[OFFSET, REFERENCE])];
        }
        if cx.mode == Some(THREE) {
            return vec![
                StepDef::point("prompt.slab.three.start"),
                StepDef::point("prompt.slab.three.end"),
                StepDef::point("prompt.slab.three.width"),
            ];
        }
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
        } else if cx.mode == Some(SURFACE) {
            surfaces(cx)?
        } else if cx.mode == Some(THREE) {
            let points = corners(cx);
            if points.len() < 3 {
                // Too few picks for a slab: the preview shows the side drawn so far.
                side = Curve::polyline(points, false)
                    .ok()
                    .filter(|_| cx.previewing);
                Vec::new()
            } else {
                vec![Floor {
                    outline: points,
                    holes: Vec::new(),
                }]
            }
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
            if !cx.previewing {
                return Err(Message::new("error.slab.nothing"));
            }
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

/// The corners of the slab from the picks: with `3Point`, the first two picks make an edge and the
/// third sets the width across it, as a rectangle; otherwise the picks are the corners. Fewer picks
/// than the way needs give the picks as they are, so the preview shows the side drawn so far.
fn corners(cx: &Context<'_>) -> Vec<Point> {
    let picks = run_points(cx);
    if cx.mode != Some(THREE) || picks.len() < 3 {
        return picks;
    }
    let (a, b, c) = (picks[0], picks[1], picks[2]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length < 1e-9 {
        return vec![a, b];
    }
    let normal = [-dy / length, dx / length];
    let width = (c[0] - a[0]) * normal[0] + (c[1] - a[1]) * normal[1];
    if width.abs() < 1e-9 {
        return vec![a, b];
    }
    let across = |p: Point| [p[0] + normal[0] * width, p[1] + normal[1] * width, p[2]];
    vec![a, b, across(b), across(a)]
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

/// The slabs of the picked faces: a flat and level face of a solid or a surface gives its outline
/// and holes, found from its straight edges. Fails when a picked face is not such a face.
fn surfaces(cx: &Context<'_>) -> Result<Vec<Floor>, Message> {
    let Some(Value::Faces(picked)) = cx.values.first() else {
        return Ok(Vec::new());
    };
    let mut rings = Vec::new();
    for &(id, face) in picked {
        let body = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.body())
            .ok_or_else(|| Message::new("error.slab.surface"))?;
        let lone = body
            .faces_only(&[face])
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        let curves = lone
            .edge_curves()
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        rings.extend(surface_rings(&curves)?);
    }
    Ok(floors_of(rings))
}

/// The closed outlines and holes of one surface, from its edges, when it is flat and level and its
/// edges are straight. Curved edges wait on OPO's curves.
fn surface_rings(curves: &[Curve]) -> Result<Vec<Vec<Point>>, Message> {
    let refused = || Message::new("error.slab.surface");
    let corners = straight_corners(curves).ok_or_else(refused)?;
    let z = corners.first().ok_or_else(refused)?[2];
    if corners.iter().any(|p| (p[2] - z).abs() > 1e-6) {
        return Err(refused());
    }
    let size = corners
        .iter()
        .fold(1.0_f64, |m, p| m.max(p[0].abs()).max(p[1].abs()));
    let picks = face_picks(curves, size * 1e-4);
    let plane = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let groups = regions(curves, &picks, plane, false).map_err(|e| match e {
        RegionError::Outside => refused(),
        RegionError::Join(e) => Message::with("error.geometry", vec![e.to_string()]),
    })?;
    let mut rings = Vec::new();
    for group in super::slab_cut::distinct(groups) {
        for curve in &group {
            rings.push(ring(curve).ok_or_else(refused)?);
        }
    }
    Ok(rings)
}

/// The corners of a surface's straight edges, or `None` when an edge is curved.
fn straight_corners(curves: &[Curve]) -> Option<Vec<Point>> {
    let mut corners = Vec::new();
    for curve in curves {
        match curve {
            Curve::Line { start, end } => corners.extend([*start, *end]),
            Curve::Polyline { points, .. } => corners.extend(points.iter().copied()),
            _ => return None,
        }
    }
    (!corners.is_empty()).then_some(corners)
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
    Ok(floors_of(rings))
}

/// The floors of rings: a ring lies in another when its first corner does, and the rings at an even
/// depth are outlines with those one deeper as their holes. Picked outlines do not cross.
fn floors_of(rings: Vec<Vec<Point>>) -> Vec<Floor> {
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
    floors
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
    use curva_document::Shape;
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
    fn three_points_make_a_rectangle_across_the_first_edge() {
        let mut doc = Document::default();
        run(&mut doc, &["slab", "3point", "0,0", "4000,0", "2000,1000"]);
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        let outline = &slabs[0].inputs["boundary"];
        assert_eq!(outline.len(), 4, "{outline:?}");
        assert!((outline[2][0] - 4000.0).abs() < 1e-6 && (outline[2][1] - 1000.0).abs() < 1e-6);
        assert!(outline[3][0].abs() < 1e-6 && (outline[3][1] - 1000.0).abs() < 1e-6);
    }

    #[test]
    fn a_flat_level_surface_makes_a_slab_and_stays() {
        let mut doc = Document::default();
        let outline = curva_kernel::Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [6000.0, 0.0, 0.0],
                [6000.0, 4000.0, 0.0],
                [0.0, 4000.0, 0.0],
            ],
            true,
        )
        .expect("a rectangle");
        let body = curva_kernel::Body::planar(&[outline]).expect("a surface");
        let surface = doc.add_shape(Shape::Body(body));
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "fromsurface");
        doc.select_faces(&[(surface, 0)]);
        processor.submit(&mut doc, "");
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1, "one slab from the surface");
        assert_eq!(slabs[0].inputs["boundary"].len(), 4);
        assert!(
            doc.state().objects.iter().any(|o| o.id == surface),
            "the surface is kept"
        );
    }

    #[test]
    fn a_tilted_surface_makes_no_slab() {
        let mut doc = Document::default();
        let outline = curva_kernel::Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [6000.0, 0.0, 0.0],
                [6000.0, 4000.0, 3000.0],
                [0.0, 4000.0, 3000.0],
            ],
            true,
        )
        .expect("a rectangle");
        let Ok(body) = curva_kernel::Body::planar(&[outline]) else {
            return;
        };
        let surface = doc.add_shape(Shape::Body(body));
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "fromsurface");
        doc.select_faces(&[(surface, 0)]);
        processor.submit(&mut doc, "");
        assert!(slabs(&doc).is_empty(), "a sloped surface is refused");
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

    /// The face of a box whose normal points along `z`, its sign given by `up`.
    fn box_face(body: &curva_kernel::Body, up: bool) -> usize {
        let count = body.face_count().expect("faces");
        (0..count)
            .find(|&face| {
                let normal = body
                    .face_normal_near(face, [3000.0, 2000.0, 0.0])
                    .unwrap_or([0.0, 0.0, 0.0]);
                if up {
                    normal[2] > 0.9
                } else {
                    normal[2].abs() < 0.1
                }
            })
            .expect("the box has such a face")
    }

    fn a_box(doc: &mut Document) -> (u64, curva_kernel::Body) {
        let body =
            curva_kernel::Body::cuboid([0.0, 0.0, 0.0], [6000.0, 4000.0, 3000.0]).expect("a box");
        let id = doc.add_shape(Shape::Body(body.clone()));
        (id, body)
    }

    #[test]
    fn the_top_face_of_a_box_makes_a_slab_and_the_box_stays() {
        let mut doc = Document::default();
        let (solid, body) = a_box(&mut doc);
        let top = box_face(&body, true);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "fromsurface");
        doc.select_faces(&[(solid, top)]);
        processor.submit(&mut doc, "");
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1, "one slab from the top face");
        assert_eq!(slabs[0].inputs["boundary"].len(), 4);
        assert!(
            doc.state().objects.iter().any(|o| o.id == solid),
            "the box is kept"
        );
    }

    #[test]
    fn a_face_with_a_hole_keeps_the_hole() {
        let mut doc = Document::default();
        let outer = curva_kernel::Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [6000.0, 0.0, 0.0],
                [6000.0, 4000.0, 0.0],
                [0.0, 4000.0, 0.0],
            ],
            true,
        )
        .expect("a rectangle");
        let inner = curva_kernel::Curve::polyline(
            vec![
                [1000.0, 1000.0, 0.0],
                [2000.0, 1000.0, 0.0],
                [2000.0, 2000.0, 0.0],
                [1000.0, 2000.0, 0.0],
            ],
            true,
        )
        .expect("a hole");
        let body = curva_kernel::Body::planar(&[outer, inner]).expect("a surface with a hole");
        let surface = doc.add_shape(Shape::Body(body));
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "fromsurface");
        doc.select_faces(&[(surface, 0)]);
        processor.submit(&mut doc, "");
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1, "one slab with a hole");
        assert_eq!(slabs[0].inputs["hole 0"].len(), 4);
    }

    #[test]
    fn a_side_face_of_a_box_is_refused() {
        let mut doc = Document::default();
        let (solid, body) = a_box(&mut doc);
        let side = box_face(&body, false);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "fromsurface");
        doc.select_faces(&[(solid, side)]);
        processor.submit(&mut doc, "");
        assert!(slabs(&doc).is_empty(), "a side face is not flat and level");
    }

    #[test]
    fn a_slab_from_a_face_is_one_undo_step() {
        let mut doc = Document::default();
        let (solid, body) = a_box(&mut doc);
        let top = box_face(&body, true);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "fromsurface");
        doc.select_faces(&[(solid, top)]);
        processor.submit(&mut doc, "");
        assert_eq!(slabs(&doc).len(), 1);
        assert!(doc.undo(), "one undo step");
        assert!(slabs(&doc).is_empty(), "the undo removes the slab");
        assert!(
            doc.state().objects.iter().any(|o| o.id == solid),
            "the box stays"
        );
    }

    #[test]
    fn a_selected_surface_is_its_face_when_enter_is_pressed() {
        let mut doc = Document::default();
        let outline = curva_kernel::Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [6000.0, 0.0, 0.0],
                [6000.0, 4000.0, 0.0],
                [0.0, 4000.0, 0.0],
            ],
            true,
        )
        .expect("a rectangle");
        let body = curva_kernel::Body::planar(&[outline]).expect("a surface");
        let surface = doc.add_shape(Shape::Body(body));
        doc.select(&[surface]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "fromsurface");
        processor.submit(&mut doc, "");
        assert_eq!(slabs(&doc).len(), 1, "the selected surface gives its slab");
    }

    #[test]
    fn a_selected_solid_asks_for_its_face() {
        let mut doc = Document::default();
        let (solid, body) = a_box(&mut doc);
        let top = box_face(&body, true);
        doc.select(&[solid]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "fromsurface");
        processor.submit(&mut doc, "");
        assert!(
            slabs(&doc).is_empty(),
            "a solid with many faces is not taken whole"
        );
        doc.select_faces(&[(solid, top)]);
        processor.submit(&mut doc, "");
        assert_eq!(slabs(&doc).len(), 1, "the picked face gives the slab");
    }

    #[test]
    fn a_slab_from_two_corners_says_why_nothing_was_made() {
        let mut doc = curva_document::Document::default();
        let processor = crate::commands::run(&mut doc, &["Slab", "0,0", "3000,0", ""]);
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("Pick the closed curves")),
            "{:?}",
            processor.log()
        );
        assert_eq!(doc.state().objects.len(), 0, "no slab");
    }
}
