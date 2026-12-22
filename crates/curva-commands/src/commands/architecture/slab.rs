//! `Slab` (spec `docs/specs/slabs.md`): click the corners of the outline and press Enter, or choose
//! `Curves` and pick closed polylines, where one inside another is a hole, or choose `Surface` and
//! pick a flat surface or the flat face of a solid, whose inner loops are openings. The preview is
//! the real slab. Options: `Offset`, up or down from the height drawn on, and `Reference`, the face
//! that sits there.

use super::wall::OFFSET;
use crate::Message;
use crate::commands::arguments::objects;
use crate::commands::bodies_of;
use crate::commands::nurbs::curves::rectangle::from_side;
use crate::commands::nurbs::surfaces::dup_face_border::face_outlines;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value, point_run, run_points};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::OpoObject;
use curva_kernel::{Body, Curve, KernelError, Point};

const REFERENCE: &str = "Reference";
const CURVES: &str = "Curves";
const SURFACE: &str = "Surface";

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
        OptionDef::mode(SURFACE),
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
        if cx.mode == Some(SURFACE) {
            return vec![StepDef::faces("prompt.slab.surface").offering(&[OFFSET, REFERENCE])];
        }
        let mut steps = point_run(cx, "prompt.slab.start", "prompt.slab.next", 3);
        // The modes are offered only before the first corner: a typed mode name is an option there
        // and not a point, so `Surface` (and `Curves`) must be in this list to be taken.
        let offered: &[&'static str] = if run_points(cx).is_empty() {
            &[OFFSET, REFERENCE, CURVES, SURFACE]
        } else {
            &[OFFSET, REFERENCE, "Undo"]
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(offered);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(SURFACE) {
            // The slab keeps the surface's own height: the surface's level is not imposed on it.
            return made_at(cx, surface_floors(cx)?, false);
        }
        let floors = if cx.mode == Some(CURVES) {
            picked(cx)?
        } else {
            let points = run_points(cx);
            if points.len() < 3 {
                // Too few corners for a slab: the preview shows the side drawn so far.
                let side = Curve::polyline(points, false)
                    .ok()
                    .filter(|_| cx.previewing);
                return Ok(Made {
                    add: side.map(Shape::Curve).into_iter().collect(),
                    ..Made::default()
                });
            }
            vec![Floor {
                outline: points,
                holes: Vec::new(),
            }]
        };
        made(cx, floors)
    }
}

/// The slabs of these floors, drawn on the current level, with the settings the options give.
fn made(cx: &Context<'_>, floors: Vec<Floor>) -> Result<Made, Message> {
    made_at(cx, floors, true)
}

/// The slabs of these floors with the settings the options give. `levelled`: the outlines are
/// drawn at the current level's height; otherwise they keep the heights they came with.
fn made_at(cx: &Context<'_>, mut floors: Vec<Floor>, levelled: bool) -> Result<Made, Message> {
    if floors.is_empty() {
        return Ok(Made::default());
    }
    // Slabs are drawn on the current level, at its height.
    let level = cx.doc.state().levels.current();
    if let (Some(level), true) = (level, levelled) {
        let points = floors.iter_mut().flat_map(|floor| {
            floor
                .outline
                .iter_mut()
                .chain(floor.holes.iter_mut().flatten())
        });
        points.for_each(|p| p[2] = level.elevation);
    }
    let unit = cx.doc.state().unit.millimetres();
    let base = settings(cx, unit);
    // Each floor's values: the Offset option, and, for a surface kept at its own height, the offset
    // from its level, as `put_on_level` stores it: the outline at the level's height, the offset in
    // `elevation_offset`, added to the Offset option.
    let mut floor_values = Vec::new();
    for floor in &mut floors {
        let mut values = base.clone();
        if let (Some(level), false) = (level, levelled) {
            let drawn = floor.outline.first().map_or(level.elevation, |p| p[2]);
            let own = values
                .get("elevation_offset")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let offset = own + (drawn - level.elevation) * unit / 1000.0;
            for p in floor
                .outline
                .iter_mut()
                .chain(floor.holes.iter_mut().flatten())
            {
                p[2] = level.elevation;
            }
            if offset.abs() > 1e-9 {
                values.insert("elevation_offset".to_owned(), offset.into());
            } else {
                values.remove("elevation_offset");
            }
        }
        floor_values.push(values);
    }
    let mut add = Vec::new();
    for (floor, values) in floors.iter().zip(&floor_values) {
        let solids = slabs::solids(&floor.outline, &floor.holes, values, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        if cx.previewing {
            add.extend(solids.into_iter().map(Shape::Body));
            continue;
        }
        let mut slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, floor.outline.clone());
        for (n, hole) in floor.holes.iter().enumerate() {
            slab = slab.with_input(&slabs::hole(n), hole.clone());
        }
        slab.values.clone_from(values);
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

/// The floors of the picked surfaces: each flat, horizontal face gives one floor, its largest closed
/// outline the slab's outline and the others its openings. A surface that is curved, or that slopes,
/// is refused with a sentence.
fn surface_floors(cx: &Context<'_>) -> Result<Vec<Floor>, Message> {
    let Some(Value::Faces(picked)) = cx.values.first() else {
        return Ok(Vec::new());
    };
    let mut floors = Vec::new();
    for (id, face) in picked {
        let Some((_, body)) = bodies_of(cx.doc, &[*id]).into_iter().next() else {
            continue;
        };
        let fail = |e: KernelError| Message::with("error.geometry", vec![e.to_string()]);
        if !body
            .face_is_planar(*face, cx.doc.state().unit.tolerance())
            .map_err(fail)?
        {
            return Err(Message::new("error.slab.not_flat"));
        }
        if !is_horizontal(&body, *face).map_err(fail)? {
            return Err(Message::new("error.slab.not_horizontal"));
        }
        let mut loops = Vec::new();
        for curve in face_outlines(&body, *face).map_err(fail)? {
            loops.push(closed_loop(curve.sample().map_err(fail)?));
        }
        let Some(largest) =
            (0..loops.len()).max_by(|&i, &j| plan_area(&loops[i]).total_cmp(&plan_area(&loops[j])))
        else {
            return Err(Message::new("error.slab.no_outline"));
        };
        let outline = loops.remove(largest);
        floors.push(Floor {
            outline,
            holes: loops,
        });
    }
    Ok(floors)
}

/// Whether the face's normal points straight up or down.
fn is_horizontal(body: &Body, face: usize) -> Result<bool, KernelError> {
    let normal = body.face_normal_near(face, body.centroid()?)?;
    let length = normal.iter().map(|c| c * c).sum::<f64>().sqrt();
    Ok(length > f64::EPSILON && normal[2].abs() >= length * (1.0 - 1e-6))
}

/// The loop without its closing point, which a closed curve's samples repeat.
fn closed_loop(mut points: Vec<Point>) -> Vec<Point> {
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    points
}

/// The area of a closed loop seen from above, by the shoelace formula.
fn plan_area(points: &[Point]) -> f64 {
    let twice: f64 = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum();
    twice.abs() / 2.0
}

/// `SlabRectangle`: two opposite corners make a slab on the rectangle between them, on the current
/// level, with the same `Offset` and `Reference` as `Slab`. `3Point` takes a side, as Rectangle's
/// `3Point` does, and a third point for the depth, so a slab turns with a building.
#[derive(Default)]
pub struct SlabRectangle;

const THREE_POINT: &str = "3Point";

impl Recipe for SlabRectangle {
    const NAME: &'static str = "slabrectangle";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(REFERENCE, "Top"),
        OptionDef::mode(THREE_POINT),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == REFERENCE).then(|| FACES.iter().map(|(name, _)| (*name).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        // The first point offers the mode too: a typed `3Point` is an option there, as Rectangle's is.
        let offered: &[&'static str] = &[OFFSET, REFERENCE, THREE_POINT];
        if cx.mode != Some(THREE_POINT) {
            return vec![
                StepDef::point("prompt.slabrectangle.first").offering(offered),
                StepDef::point("prompt.slabrectangle.opposite").offering(&[OFFSET, REFERENCE]),
            ];
        }
        let mut steps = vec![StepDef::point("prompt.rectangle.first").offering(offered)];
        if let Some(a) = cx.values.first().and_then(Value::point) {
            steps.push(
                StepDef::point("prompt.rectangle.side_end")
                    .from(a)
                    .offering(&[]),
            );
            if let Some(b) = cx.values.get(1).and_then(Value::point) {
                steps.push(
                    StepDef::point("prompt.rectangle.opposite")
                        .from(b)
                        .offering(&[]),
                );
            }
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        let outline = if cx.mode == Some(THREE_POINT) {
            let Some(c) = cx.values.get(2).and_then(Value::point) else {
                return Ok(Made::default());
            };
            from_side(a, b, c, cx.plane())
        } else {
            rectangle(a, b)
        };
        let Some(outline) = outline else {
            return Ok(Made::default());
        };
        made(
            cx,
            vec![Floor {
                outline,
                holes: Vec::new(),
            }],
        )
    }
}

/// The corners of the rectangle with opposite corners `a` and `b` in plan, at `a`'s height, not
/// repeating the first; `None` when it has no area.
fn rectangle(a: Point, b: Point) -> Option<Vec<Point>> {
    let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
    let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
    if x1 - x0 <= f64::EPSILON || y1 - y0 <= f64::EPSILON {
        return None;
    }
    let z = a[2];
    Some(vec![[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]])
}

/// The settings the options ask for: only what differs from the type's own.
fn settings(cx: &Context<'_>, unit: f64) -> slabs::Values {
    let typed = cx.name(REFERENCE);
    let face = FACES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&typed));
    slabs::values(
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
    use super::{SLAB_TYPE, is_horizontal};
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use curva_kernel::Body;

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
        let processor = run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert!(!processor.is_running());
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        assert_eq!(slabs[0].opo_type, "IfcSlab");
        assert_eq!(slabs[0].inputs["boundary"].len(), 4);
        assert!(slabs[0].values.is_empty(), "the type's own");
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
            ],
        );
        let slabs = slabs(&doc);
        assert_eq!(slabs[0].values["reference"], "bottom");
        assert_eq!(slabs[0].values["elevation_offset"], -0.2);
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
        run(&mut doc, &["slab", "0,0", "6000,0", "6000,4000", ""]);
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
    fn two_opposite_corners_make_a_slab_of_the_rectangle_between_them() {
        let mut doc = Document::default();
        run(&mut doc, &["slabrectangle", "6000,4000", "0,0"]);
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        assert_eq!(slabs[0].opo_type, "IfcSlab");
        let boundary = &slabs[0].inputs["boundary"];
        assert_eq!(boundary.len(), 4);
        assert!(boundary.contains(&[0.0, 0.0, 0.0]));
        assert!(boundary.contains(&[6000.0, 4000.0, 0.0]));
        assert!(slabs[0].built.is_some());
    }

    #[test]
    fn a_side_and_a_depth_point_make_a_turned_slab() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["slabrectangle", "3Point", "0,0", "6000,0", "3000,4000"],
        );
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        let boundary = &slabs[0].inputs["boundary"];
        assert_eq!(boundary.len(), 4);
        assert!(boundary.contains(&[0.0, 0.0, 0.0]));
        assert!(boundary.contains(&[6000.0, 0.0, 0.0]));
    }

    #[test]
    fn a_flat_top_face_makes_a_slab_at_its_own_height() {
        let mut doc = Document::default();
        let block = Body::cuboid([0.0; 3], [2000.0, 3000.0, 1000.0]).unwrap();
        let top = (0..block.face_count().unwrap())
            .find(|&f| {
                let centre = block.centroid().unwrap();
                is_horizontal(&block, f).unwrap()
                    && block.face_normal_near(f, centre).unwrap()[2] > 0.0
            })
            .unwrap();
        let cube = doc.add_body(block);
        doc.select_faces(&[(cube, top)]);
        run(&mut doc, &["slab", "Surface", ""]);
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        assert!(
            slabs[0].inputs["boundary"]
                .iter()
                .all(|p| (p[2] - 1000.0).abs() < 1e-6)
        );
    }

    #[test]
    fn a_curved_face_makes_no_slab() {
        let mut doc = Document::default();
        let ball = doc.add_body(Body::sphere([0.0; 3], 1000.0).unwrap());
        doc.select_faces(&[(ball, 0)]);
        run(&mut doc, &["slab", "Surface", ""]);
        assert!(slabs(&doc).is_empty());
    }

    /// A slab made from the top face of a 1000 mm block on a level at 0; returns the level's id.
    fn slab_on_a_level(doc: &mut Document) -> u64 {
        let level = doc.add_level("Ground", 0.0).unwrap();
        doc.set_current_level(level);
        let block = Body::cuboid([0.0; 3], [2000.0, 3000.0, 1000.0]).unwrap();
        let top = (0..block.face_count().unwrap())
            .find(|&f| {
                let centre = block.centroid().unwrap();
                is_horizontal(&block, f).unwrap()
                    && block.face_normal_near(f, centre).unwrap()[2] > 0.0
            })
            .unwrap();
        let cube = doc.add_body(block);
        doc.select_faces(&[(cube, top)]);
        run(doc, &["slab", "Surface", ""]);
        level
    }

    /// The height the slab sits at: its outline's height plus its offset from its level.
    fn sits_at(doc: &Document) -> f64 {
        let slab = slabs(doc).remove(0);
        let z = slab.inputs["boundary"][0][2];
        let offset = slab.values.get("elevation_offset").and_then(|v| v.as_f64());
        z + offset.unwrap_or(0.0) * 1000.0
    }

    #[test]
    fn a_surface_slab_keeps_its_height_when_its_thickness_changes() {
        let mut doc = Document::default();
        slab_on_a_level(&mut doc);
        assert!((sits_at(&doc) - 1000.0).abs() < 1e-6);
        // Thickness is the first layer's, in the slab type's own layers; double it.
        let mut layers = curva_architecture::settings::parameters(SLAB_TYPE)
            .into_iter()
            .find(|p| p.name == "layers")
            .expect("a layers parameter")
            .default;
        let first = layers[0]["thickness"].as_f64().expect("a thickness");
        layers[0]["thickness"] = (first * 2.0).into();
        let id = doc.state().objects[0].id;
        doc.edit_opo(id, |slab| {
            slab.values.insert("layers".into(), layers);
        });
        assert!(
            slabs(&doc)[0].values["layers"][0]["thickness"]
                .as_f64()
                .is_some_and(|t| (t - first * 2.0).abs() < 1e-9)
        );
        assert!((sits_at(&doc) - 1000.0).abs() < 1e-6);
    }

    #[test]
    fn a_surface_slab_moves_with_its_level() {
        let mut doc = Document::default();
        let level = slab_on_a_level(&mut doc);
        assert!(doc.set_level_elevation(level, 300.0));
        assert!((sits_at(&doc) - 1300.0).abs() < 1e-6);
    }

    #[test]
    fn a_surface_slab_stores_its_offset_from_its_level() {
        let mut doc = Document::default();
        slab_on_a_level(&mut doc);
        let slab = slabs(&doc).remove(0);
        let offset = slab.values["elevation_offset"].as_f64().unwrap();
        assert!((offset * 1000.0 - 1000.0).abs() < 1e-6);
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
