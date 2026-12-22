//! `Slab` (spec `docs/specs/slabs.md`): click the corners of the outline and press Enter, or choose
//! `Curves` and pick closed polylines, where one inside another is a hole. The preview is the real
//! slab. Options: `Offset`, up or down from the height drawn on, and `Reference`, the face that
//! sits there.

use super::wall::OFFSET;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value, point_run, run_points};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point};

const REFERENCE: &str = "Reference";
const CURVES: &str = "Curves";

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
                    .curves()
                    .offering(&[OFFSET, REFERENCE]),
            ];
        }
        let mut steps = point_run(cx, "prompt.slab.start", "prompt.slab.next", 3);
        let offered: &[&'static str] = if run_points(cx).is_empty() {
            &[OFFSET, REFERENCE, CURVES]
        } else {
            &[OFFSET, REFERENCE, "Undo"]
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(offered);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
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
fn made(cx: &Context<'_>, mut floors: Vec<Floor>) -> Result<Made, Message> {
    if floors.is_empty() {
        return Ok(Made::default());
    }
    // Slabs are drawn on the current level, at its height.
    let level = cx.doc.state().levels.current();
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
    let mut add = Vec::new();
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

/// `SlabRectangle`: two opposite corners make a slab on the rectangle between them, on the current
/// level, with the same `Offset` and `Reference` as `Slab`.
#[derive(Default)]
pub struct SlabRectangle;

impl Recipe for SlabRectangle {
    const NAME: &'static str = "slabrectangle";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(REFERENCE, "Top"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == REFERENCE).then(|| FACES.iter().map(|(name, _)| (*name).to_owned()).collect())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        let offered: &[&'static str] = &[OFFSET, REFERENCE];
        vec![
            StepDef::point("prompt.slabrectangle.first").offering(offered),
            StepDef::point("prompt.slabrectangle.opposite").offering(offered),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        let Some(outline) = rectangle(a, b) else {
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

/// `SlabThreePoints`: three corners, clicked at once, make a triangular slab on the current level,
/// with the same `Offset` and `Reference` as `Slab`.
#[derive(Default)]
pub struct SlabThreePoints;

impl Recipe for SlabThreePoints {
    const NAME: &'static str = "slabthreepoints";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(REFERENCE, "Top"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == REFERENCE).then(|| FACES.iter().map(|(name, _)| (*name).to_owned()).collect())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        let offered: &[&'static str] = &[OFFSET, REFERENCE];
        vec![
            StepDef::point("prompt.slabthreepoints.first").offering(offered),
            StepDef::point("prompt.slabthreepoints.second").offering(offered),
            StepDef::point("prompt.slabthreepoints.third").offering(offered),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b), Some(c)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
            cx.values.get(2).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        // Three points on one line enclose no area, so no slab.
        let twice_area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if twice_area.abs() <= f64::EPSILON {
            return Ok(Made::default());
        }
        let z = a[2];
        let outline = vec![[a[0], a[1], z], [b[0], b[1], z], [c[0], c[1], z]];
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
    fn three_corners_make_a_triangular_slab() {
        let mut doc = Document::default();
        run(&mut doc, &["slabthreepoints", "0,0", "6000,0", "3000,4000"]);
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        assert_eq!(slabs[0].inputs["boundary"].len(), 3);
        assert!(slabs[0].built.is_some());
    }

    #[test]
    fn three_points_on_one_line_make_no_slab() {
        let mut doc = Document::default();
        run(&mut doc, &["slabthreepoints", "0,0", "3000,0", "6000,0"]);
        assert!(slabs(&doc).is_empty());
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
