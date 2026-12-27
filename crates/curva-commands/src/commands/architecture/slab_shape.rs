//! `SlabAdd` and `SlabSubtract`: a slab joined with closed curves, or cut by them.
//!
//! `SlabAdd` picks slabs and closed curves and makes the union of them: one slab for each piece,
//! with the settings of the slab picked first (or the default slab when none is picked). `SlabSubtract`
//! picks the slabs to cut, then the closed curves to cut them with, and makes the slabs left: each
//! target is replaced by its pieces, which keep the target's settings and level, and a cut that
//! leaves nothing is refused. Both work on planar regions with `geo`, from the outlines the slabs
//! already keep, which are polylines; an arc is the polyline it was divided into.

use super::slab::ring;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_document::Document;
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::OpoObject;
use curva_kernel::Point;
use geo::{BooleanOps, LineString, MultiPolygon, Polygon};

/// The option that takes the picked inputs away once their result is made.
const DELETE_INPUT: &str = "DeleteInput";

/// The planar region of a slab (its outline and holes) or of a closed curve, by object id, or
/// `None` when the object is neither.
fn region(doc: &Document, id: u64, tol: f64) -> Option<(Vec<Point>, Vec<Vec<Point>>)> {
    if let Some(slab) = doc.opo_object(id) {
        let outline = slab.inputs.get(BOUNDARY)?.clone();
        let holes = (0usize..)
            .map_while(|n| slab.inputs.get(&slabs::hole(n)).cloned())
            .collect();
        return Some((outline, holes));
    }
    let shape = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .map(|o| &o.shape)?;
    let curve = shape.curve()?;
    Some((ring(curve, tol)?, Vec::new()))
}

/// The region with this outline and these holes, as `geo` polygons.
fn region_shape(outline: &[Point], holes: &[Vec<Point>]) -> MultiPolygon<f64> {
    let line = |ring: &[Point]| {
        LineString::from(
            ring.iter()
                .map(|p| (p[0], p[1]))
                .collect::<Vec<(f64, f64)>>(),
        )
    };
    MultiPolygon::new(vec![Polygon::new(
        line(outline),
        holes.iter().map(|h| line(h)).collect(),
    )])
}

/// The outlines and holes of a region, at height `z`, each outline with at least three corners.
/// The second value counts the outlines left out for having fewer: a sliver with two or fewer
/// corners has no area, so no slab can be made from it.
fn outlines(shape: &MultiPolygon<f64>, z: f64) -> (Vec<(Vec<Point>, Vec<Vec<Point>>)>, usize) {
    let ring = |line: &LineString<f64>| -> Vec<Point> {
        let mut points: Vec<Point> = line.0.iter().map(|c| [c.x, c.y, z]).collect();
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        points
    };
    let all: Vec<(Vec<Point>, Vec<Vec<Point>>)> = shape
        .0
        .iter()
        .map(|poly| {
            let holes = poly.interiors().iter().map(|h| ring(h)).collect();
            (ring(poly.exterior()), holes)
        })
        .collect();
    let total = all.len();
    let kept: Vec<_> = all
        .into_iter()
        .filter(|(outline, _)| outline.len() >= 3)
        .collect();
    let left_out = total - kept.len();
    (kept, left_out)
}

/// The message that says how many outlines were left out, when any were.
fn left_out_message(count: usize) -> Option<Message> {
    (count > 0).then(|| Message::with("done.slab.left_out", vec![count.to_string()]))
}

/// The area of a piece in plan: its outline less its holes, in the model's unit squared. It is only
/// used to rank pieces, so the unit does not change the result.
fn piece_area(outline: &[Point], holes: &[Vec<Point>]) -> f64 {
    let shoelace = |ring: &[Point]| {
        let n = ring.len();
        (0..n)
            .map(|i| {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            .abs()
            / 2.0
    };
    shoelace(outline) - holes.iter().map(|h| shoelace(h)).sum::<f64>()
}

/// A new slab with this outline and holes, the settings of the slab it comes from, and a level.
fn slab_object(
    outline: Vec<Point>,
    holes: Vec<Vec<Point>>,
    values: &slabs::Values,
    level: Option<OnLevel>,
) -> OpoObject {
    let mut slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, outline);
    for (n, hole) in holes.into_iter().enumerate() {
        slab = slab.with_input(&slabs::hole(n), hole);
    }
    slab.values.clone_from(values);
    slab.level = level;
    slab
}

/// The level a slab keeps from the object it comes from: its own level, not reaching above.
fn level_of(doc: &Document, id: u64) -> Option<OnLevel> {
    doc.opo_object(id).and_then(|o| o.level).map(|l| OnLevel {
        id: l.id,
        reaches_above: false,
    })
}

/// The recipe that adds closed curves and slabs together.
#[derive(Default)]
pub struct SlabAdd;

impl Recipe for SlabAdd {
    const NAME: &'static str = "SlabAdd";
    const OPTIONS: &'static [OptionDef] =
        &[OptionDef::toggle(DELETE_INPUT, true), OptionDef::undo()];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.slab.add.slabs")
                .optional()
                .offering(&[DELETE_INPUT, "Undo"]),
            StepDef::objects("prompt.slab.add.curves")
                .optional()
                .offering(&[DELETE_INPUT, "Undo"]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let unit = cx.doc.state().unit.millimetres();
        let tol = 1.0 / unit;
        let slabs_picked = objects(cx, 0);
        let curves = objects(cx, 1);
        let mut joined = MultiPolygon(Vec::new());
        let mut source: Option<u64> = None;
        for &id in slabs_picked.iter().chain(curves.iter()) {
            let Some((outline, holes)) = region(cx.doc, id, tol) else {
                continue;
            };
            if source.is_none() && cx.doc.opo_object(id).is_some() {
                source = Some(id);
            }
            joined = joined.union(&region_shape(&outline, &holes));
        }
        if joined.0.is_empty() {
            if cx.previewing {
                return Ok(Made::default());
            }
            return Err(Message::new("error.slab.add_nothing"));
        }
        // The new slabs take the first slab's settings and level, or the default on the current level.
        let (values, level, z) = match source {
            Some(id) => {
                let slab = cx.doc.opo_object(id);
                let z = slab
                    .and_then(|o| o.inputs.get(BOUNDARY))
                    .and_then(|o| o.first())
                    .map_or(0.0, |p| p[2]);
                let values = slab.map(|o| o.values.clone()).unwrap_or_default();
                (values, level_of(cx.doc, id), z)
            }
            None => {
                let current = cx.doc.state().levels.current();
                let z = current.map_or(0.0, |l| l.elevation);
                let level = current.map(|l| OnLevel {
                    id: l.id,
                    reaches_above: false,
                });
                (slabs::values("top", 0.0), level, z)
            }
        };
        // The largest piece keeps the first slab's object and id, so its name and groups stay
        // attached; the other pieces are new. Without DeleteInput nothing is changed in place.
        let delete = cx.toggle(DELETE_INPUT);
        let in_place = if delete { source } else { None };
        let (mut pieces, left_out) = outlines(&joined, z);
        pieces.sort_by(|a, b| piece_area(&b.0, &b.1).total_cmp(&piece_area(&a.0, &a.1)));
        let mut pieces = pieces.into_iter();
        let mut replace = Vec::new();
        if let Some(id) = in_place {
            if let Some((outline, holes)) = pieces.next() {
                replace.push((id, Shape::Opo(slab_object(outline, holes, &values, level))));
            }
        }
        let add = pieces
            .map(|(outline, holes)| Shape::Opo(slab_object(outline, holes, &values, level)))
            .collect();
        let remove = if delete {
            slabs_picked
                .iter()
                .chain(curves.iter())
                .copied()
                .filter(|id| Some(*id) != in_place)
                .collect()
        } else {
            Vec::new()
        };
        Ok(Made {
            add,
            replace,
            remove,
            message: left_out_message(left_out),
            ..Made::default()
        })
    }
}

/// The recipe that cuts slabs with closed curves.
#[derive(Default)]
pub struct SlabSubtract;

impl Recipe for SlabSubtract {
    const NAME: &'static str = "SlabSubtract";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::undo()];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.slab.subtract.slabs").offering(&["Undo"]),
            StepDef::objects("prompt.slab.subtract.curves")
                .optional()
                .offering(&["Undo"]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let unit = cx.doc.state().unit.millimetres();
        let tol = 1.0 / unit;
        let targets = objects(cx, 0);
        let mut cut = MultiPolygon(Vec::new());
        for &id in objects(cx, 1) {
            if let Some((outline, holes)) = region(cx.doc, id, tol) {
                cut = cut.union(&region_shape(&outline, &holes));
            }
        }
        let mut add = Vec::new();
        let mut replace = Vec::new();
        let mut remove = Vec::new();
        let mut any_left = false;
        let mut left_out = 0;
        for &id in targets {
            // Only slabs are cut; each is replaced by the pieces left of it.
            let (Some((outline, holes)), Some(slab)) =
                (region(cx.doc, id, tol), cx.doc.opo_object(id))
            else {
                continue;
            };
            let rest = region_shape(&outline, &holes).difference(&cut);
            let z = outline.first().map_or(0.0, |p| p[2]);
            let level = level_of(cx.doc, id);
            let (pieces, skipped) = outlines(&rest, z);
            left_out += skipped;
            any_left |= !pieces.is_empty();
            // The largest piece keeps the target's object and id; the others are new.
            let mut pieces = pieces;
            pieces.sort_by(|a, b| piece_area(&b.0, &b.1).total_cmp(&piece_area(&a.0, &a.1)));
            let mut pieces = pieces.into_iter();
            match pieces.next() {
                Some((piece, piece_holes)) => replace.push((
                    id,
                    Shape::Opo(slab_object(piece, piece_holes, &slab.values, level)),
                )),
                None => remove.push(id),
            }
            for (piece, piece_holes) in pieces {
                add.push(Shape::Opo(slab_object(
                    piece,
                    piece_holes,
                    &slab.values,
                    level,
                )));
            }
        }
        if !targets.is_empty() && !any_left {
            if cx.previewing {
                return Ok(Made::default());
            }
            return Err(Message::new("error.slab.subtract_nothing"));
        }
        Ok(Made {
            add,
            replace,
            remove,
            message: left_out_message(left_out),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::{BOUNDARY, OpoObject};

    fn slabs(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.inputs.contains_key(BOUNDARY))
            .cloned()
            .collect()
    }

    #[test]
    fn a_sliver_with_two_corners_is_counted_as_left_out() {
        use geo::{LineString, MultiPolygon, Polygon};
        // A 1000 mm square (area 1 000 000 mm²) and a line with no area, which is left out.
        let square = Polygon::new(
            LineString::from(vec![
                (0.0, 0.0),
                (1000.0, 0.0),
                (1000.0, 1000.0),
                (0.0, 1000.0),
                (0.0, 0.0),
            ]),
            vec![],
        );
        let sliver = Polygon::new(
            LineString::from(vec![(0.0, 0.0), (1000.0, 0.0), (0.0, 0.0)]),
            vec![],
        );
        let (kept, left_out) = super::outlines(&MultiPolygon::new(vec![square, sliver]), 0.0);
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(kept[0].0.len(), 4, "the closing corner is dropped");
        assert_eq!(left_out, 1);
    }

    /// The area of a ring in plan, in mm² (the unit a slab's boundary is stored in), by the shoelace
    /// formula.
    fn ring_area(ring: &[[f64; 3]]) -> f64 {
        let n = ring.len();
        let twice: f64 = (0..n)
            .map(|i| {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        twice.abs() / 2.0
    }

    #[test]
    fn joined_rectangles_make_one_slab_of_their_union() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "4000,0", "10000,4000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabadd");
        processor.submit(&mut doc, "");
        doc.select(&ids);
        processor.submit(&mut doc, "");
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1, "one slab for the union");
        // 6000 x 4000 twice, less the 2000 x 4000 they share: 40 000 000 mm2.
        let area = ring_area(&slabs[0].inputs[BOUNDARY]);
        assert!((area - 40_000_000.0).abs() < 1e-3 * 40_000_000.0, "{area}");
    }

    #[test]
    fn a_cut_inside_a_slab_leaves_it_with_a_hole() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = doc
            .state()
            .objects
            .iter()
            .find(|o| doc.opo_object(o.id).is_some())
            .map(|o| o.id)
            .unwrap();
        run(&mut doc, &["rectangle", "3000,1000", "5000,3000"]);
        let cutter = doc.state().objects.last().unwrap().id;
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabsubtract");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        doc.select(&[cutter]);
        processor.submit(&mut doc, "");
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        assert!(slabs[0].inputs.contains_key("hole 0"));
        // 6000 x 4000 less 2000 x 2000: 20 000 000 mm2.
        let area = ring_area(&slabs[0].inputs[BOUNDARY]) - ring_area(&slabs[0].inputs["hole 0"]);
        assert!((area - 20_000_000.0).abs() < 1e-3 * 20_000_000.0, "{area}");
    }

    #[test]
    fn a_cut_that_takes_the_whole_slab_is_refused_and_the_slab_stays() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = doc
            .state()
            .objects
            .iter()
            .find(|o| doc.opo_object(o.id).is_some())
            .map(|o| o.id)
            .unwrap();
        run(&mut doc, &["rectangle", "-1000,-1000", "7000,5000"]);
        let cutter = doc.state().objects.last().unwrap().id;
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabsubtract");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        doc.select(&[cutter]);
        processor.submit(&mut doc, "");
        assert_eq!(slabs(&doc).len(), 1, "the slab is not taken away");
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("takes away the whole slab")),
            "{:?}",
            processor.log()
        );
    }
}
