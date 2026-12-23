//! `Slab` (spec `docs/specs/slabs.md`): click the corners of the outline and press Enter, or choose
//! `Curves` and pick closed polylines, where one inside another is a hole. The preview is the real
//! slab. Options: `Offset`, up or down from the height drawn on, and `Reference`, the face that
//! sits there.

use super::wall::OFFSET;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_document::levels::OnLevel;
use curva_document::opo::OpoObject;
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

const REFERENCE: &str = "Reference";
const STYLE: &str = "Style";
const CURVES: &str = "Curves";

/// The slab styles the document holds, by name, with `Default` first when the document has no
/// style of that name: its layers are the template's.
fn style_names(doc: &Document) -> Vec<String> {
    let mut names: Vec<String> = doc
        .object_styles()
        .iter()
        .filter(|s| s.kind == "slab")
        .map(|s| s.name.clone())
        .collect();
    if !names.iter().any(|n| n == slabs::DEFAULT_STYLE) {
        names.insert(0, slabs::DEFAULT_STYLE.to_owned());
    }
    names
}

/// The `Reference` option's names, with OPO's own for each.
const FACES: [(&str, &str); 3] = [
    ("Top", "top"),
    ("CoreTop", "core_top"),
    ("Bottom", "bottom"),
];

/// The recipe.
#[derive(Default)]
pub struct Slab;

/// A slab's outline and the holes in it (also a roof's: see `roof.rs`).
pub(crate) struct Floor {
    pub(crate) outline: Vec<Point>,
    pub(crate) holes: Vec<Vec<Point>>,
}

impl Recipe for Slab {
    const NAME: &'static str = "slab";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(REFERENCE, "Top"),
        OptionDef::name(STYLE, slabs::DEFAULT_STYLE),
        OptionDef::mode(CURVES),
        OptionDef::undo(),
    ];

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            REFERENCE => Some(FACES.iter().map(|(name, _)| (*name).to_owned()).collect()),
            STYLE => Some(style_names(cx.doc)),
            _ => None,
        }
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(CURVES) {
            return vec![
                StepDef::objects("prompt.slab.curves")
                    .curves()
                    .offering(&[OFFSET, REFERENCE, STYLE]),
            ];
        }
        let mut steps = point_run(cx, "prompt.slab.start", "prompt.slab.next", 3);
        let offered: &[&'static str] = if run_points(cx).is_empty() {
            &[OFFSET, REFERENCE, STYLE, CURVES]
        } else {
            &[OFFSET, REFERENCE, STYLE, "Undo"]
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(offered);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let floors = if cx.mode == Some(CURVES) {
            picked(cx, "error.slab.closed")?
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
        if floors.is_empty() {
            return Ok(Made::default());
        }
        if floors.iter().any(|floor| self_crosses(&floor.outline)) {
            return Err(Message::new("error.slab.self_crossing"));
        }
        // Slabs are drawn on the current level, at its height.
        // On the level its first point is in: the current one, unless that point is in a building's
        // boundary (see `Document::level_for_plan_point`).
        let level = match floors.first().and_then(|f| f.outline.first()) {
            Some(p) => cx.doc.level_for_plan_point([p[0], p[1]]),
            None => cx.doc.state().levels.current(),
        };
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
        // What the solids are built from: the style's layers, when the document holds the style.
        let built = {
            let layers = slabs::style_layers(cx.doc.object_styles(), &slabs::read_style(&values))
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            let mut built = values.clone();
            if let Some(layers) = layers {
                built.insert("layers".to_owned(), layers);
            }
            built
        };
        let mut add = Vec::new();
        for floor in &floors {
            let solids = slabs::solids(&floor.outline, &floor.holes, &built, unit)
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
    let mut values = slabs::values(
        face.map_or("top", |(_, face)| face),
        cx.number(OFFSET) * unit,
    );
    // A new slab is load bearing, as the spec says; it keeps its style by name.
    values.extend(slabs::style_values(&slabs::StyleSettings {
        style: Some(cx.name(STYLE)),
        own: slabs::Overrides::new(),
        load_bearing: Some(true),
    }));
    values
}

/// The slabs of the picked curves: each outline that lies in no other, with those inside it as its
/// holes. Fails when a picked curve is not a closed flat polyline.
pub(crate) fn picked(cx: &Context<'_>, closed: &'static str) -> Result<Vec<Floor>, Message> {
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
        rings.push(ring.ok_or_else(|| Message::new(closed))?);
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
pub(crate) fn ring(curve: &Curve) -> Option<Vec<Point>> {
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
pub(crate) fn contains(ring: &[Point], p: Point) -> bool {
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

/// Whether an outline crosses itself: two sides that are not next to each other cross inside.
fn self_crosses(outline: &[Point]) -> bool {
    let n = outline.len();
    if n < 4 {
        return false;
    }
    let side = |i: usize| (outline[i], outline[(i + 1) % n]);
    (0..n).any(|i| {
        ((i + 2)..n)
            .filter(|&j| !(i == 0 && j == n - 1))
            .any(|j| proper_cross(side(i), side(j)))
    })
}

fn proper_cross((a, b): (Point, Point), (c, d): (Point, Point)) -> bool {
    let turn = |p: Point, q: Point, r: Point| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    turn(c, d, a) * turn(c, d, b) < 0.0 && turn(a, b, c) * turn(a, b, d) < 0.0
}

#[cfg(test)]
mod tests {
    use super::{self_crosses, style_names};
    use crate::commands::run;
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_document::opo::OpoObject;
    use curva_document::{Document, ObjectLayer, ObjectStyle, Shape, Unit};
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
        let processor = run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert!(!processor.is_running());
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        assert_eq!(slabs[0].opo_type, "IfcSlab");
        assert_eq!(slabs[0].inputs["boundary"].len(), 4);
        // A new slab keeps only its style and load-bearing flag; every other setting is the type's own.
        assert!(
            slabs[0]
                .values
                .keys()
                .all(|key| key == "style" || key == "load_bearing"),
            "the type's own: {:?}",
            slabs[0].values.keys().collect::<Vec<_>>()
        );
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
    fn a_bowtie_outline_is_refused_and_a_square_is_not() {
        let square = [
            [0.0, 0.0, 0.0],
            [6.0, 0.0, 0.0],
            [6.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ];
        let bowtie = [
            [0.0, 0.0, 0.0],
            [6.0, 4.0, 0.0],
            [6.0, 0.0, 0.0],
            [0.0, 4.0, 0.0],
        ];
        assert!(!self_crosses(&square));
        assert!(self_crosses(&bowtie));
        let mut doc = Document::default();
        run(
            &mut doc,
            &["slab", "0,0", "6000,4000", "6000,0", "0,4000", ""],
        );
        assert!(slabs(&doc).is_empty(), "a crossing outline makes no slab");
    }

    fn subtract_with(cutter: Curve) -> Document {
        let mut doc = Document::default();
        crate::commands::run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = doc.state().objects.last().expect("the slab").id;
        let curve = doc.add(cutter);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabsubtract");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        doc.select(&[curve]);
        processor.submit(&mut doc, "");
        doc
    }

    #[test]
    fn a_strip_across_a_slab_cuts_it_in_two() {
        let strip = Curve::polyline(
            vec![
                [2900.0, -1000.0, 0.0],
                [3100.0, -1000.0, 0.0],
                [3100.0, 5000.0, 0.0],
                [2900.0, 5000.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let doc = subtract_with(strip);
        assert_eq!(slabs(&doc).len(), 2, "two slabs with the same style");
    }

    #[test]
    fn a_curve_across_one_edge_changes_the_outline_and_keeps_one_slab() {
        let circle = Curve::circle([6000.0, 2000.0, 0.0], 1000.0).unwrap();
        let doc = subtract_with(circle);
        assert_eq!(slabs(&doc).len(), 1);
        assert!(slabs(&doc)[0].inputs.keys().all(|k| !k.starts_with("hole")));
    }

    #[test]
    fn a_curve_that_covers_the_slab_uses_it_up() {
        let circle = Curve::circle([3000.0, 2000.0, 0.0], 20000.0).unwrap();
        let doc = subtract_with(circle);
        assert!(slabs(&doc).is_empty(), "a slab wholly used up is removed");
    }

    fn slab_ids(doc: &Document) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == SLAB_TYPE))
            .map(|o| o.id)
            .collect()
    }

    fn cut_once(doc: &mut Document, command: &str, slab: u64, curve: u64) {
        let mut processor = crate::Processor::default();
        processor.submit(doc, command);
        doc.select(&[slab]);
        processor.submit(doc, "");
        doc.select(&[curve]);
        processor.submit(doc, "");
    }

    fn holes_of(object: &OpoObject) -> usize {
        object
            .inputs
            .keys()
            .filter(|k| k.starts_with("hole"))
            .count()
    }

    #[test]
    fn slab_add_joins_an_overlapping_curve_and_refuses_one_apart() {
        let mut doc = Document::default();
        crate::commands::run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = slab_ids(&doc)[0];
        let over = doc.add(Curve::circle([6000.0, 2000.0, 0.0], 1000.0).unwrap());
        cut_once(&mut doc, "slabadd", slab, over);
        let grown = slabs(&doc);
        assert_eq!(grown.len(), 1);
        let widest = grown[0].inputs["boundary"]
            .iter()
            .fold(0.0_f64, |m, p| m.max(p[0]));
        assert!(widest > 6000.5, "the slab grew past its edge");
        let apart = doc.add(Curve::circle([20000.0, 2000.0, 0.0], 1000.0).unwrap());
        let id = slab_ids(&doc)[0];
        cut_once(&mut doc, "slabadd", id, apart);
        assert_eq!(
            slabs(&doc).len(),
            1,
            "a curve apart from the slab changes nothing"
        );
    }

    #[test]
    fn a_hole_stays_in_the_half_it_lies_in_and_a_cut_through_it_opens_it() {
        let mut doc = Document::default();
        crate::commands::run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = slab_ids(&doc)[0];
        let hole = doc.add(Curve::circle([1500.0, 2000.0, 0.0], 500.0).unwrap());
        cut_once(&mut doc, "slabsubtract", slab, hole);
        let slab = slab_ids(&doc)[0];
        let strip = doc.add(
            Curve::polyline(
                vec![
                    [4000.0, -1000.0, 0.0],
                    [5000.0, -1000.0, 0.0],
                    [5000.0, 5000.0, 0.0],
                    [4000.0, 5000.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        cut_once(&mut doc, "slabsubtract", slab, strip);
        let halves = slabs(&doc);
        assert_eq!(halves.len(), 2);
        assert_eq!(
            halves.iter().map(holes_of).sum::<usize>(),
            1,
            "the hole stays"
        );
        let across = doc.add(
            Curve::polyline(
                vec![
                    [1000.0, -1000.0, 0.0],
                    [2000.0, -1000.0, 0.0],
                    [2000.0, 5000.0, 0.0],
                    [1000.0, 5000.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        let left = slab_ids(&doc)
            .into_iter()
            .find(|&id| doc.opo_object(id).is_some_and(|o| holes_of(o) == 1))
            .expect("the half with the hole");
        cut_once(&mut doc, "slabsubtract", left, across);
        assert!(
            slabs(&doc).iter().all(|o| holes_of(o) == 0),
            "a cut through the hole opens it"
        );
    }

    #[test]
    fn a_metre_model_cuts_a_hole_at_metre_sizes() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        crate::commands::run(&mut doc, &["slab", "0,0", "6,0", "6,4", "0,4", ""]);
        let slab = slab_ids(&doc)[0];
        let hole = doc.add(Curve::circle([3000.0, 2000.0, 0.0], 500.0).unwrap());
        cut_once(&mut doc, "slabsubtract", slab, hole);
        assert_eq!(slabs(&doc).iter().map(holes_of).sum::<usize>(), 1);
    }

    #[test]
    fn slab_subtract_cuts_a_hole_for_a_circle_inside_and_says_so() {
        let mut doc = Document::default();
        crate::commands::run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = doc.state().objects.last().expect("the slab").id;
        let inside = doc.add(Curve::circle([3000.0, 2000.0, 0.0], 500.0).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabsubtract");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        doc.select(&[inside]);
        processor.submit(&mut doc, "");
        let holes = slabs(&doc)[0]
            .inputs
            .keys()
            .filter(|k| k.starts_with("hole"))
            .count();
        assert_eq!(holes, 1);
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

    fn style(kind: &str, name: &str) -> ObjectStyle {
        ObjectStyle {
            kind: kind.into(),
            name: name.into(),
            sizes: Vec::new(),
            values: Default::default(),
            layers: vec![ObjectLayer {
                id: 1,
                thickness: 0.2,
                function: "structure".into(),
                core: true,
                material: None,
            }],
            next_layer_id: 2,
            extra: Default::default(),
        }
    }

    #[test]
    fn the_slab_style_choices_are_the_document_s_slab_styles_with_default_first() {
        let mut doc = Document::default();
        assert_eq!(style_names(&doc), vec!["Default".to_owned()]);
        assert!(doc.add_object_style(style("wall", "Brick")));
        assert!(doc.add_object_style(style("slab", "Oak")));
        assert_eq!(
            style_names(&doc),
            vec!["Default".to_owned(), "Oak".to_owned()]
        );
    }
}
