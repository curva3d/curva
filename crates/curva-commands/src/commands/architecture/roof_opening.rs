//! `RoofOpening`: openings in a roof already made. Pick the roof, then closed curves over it, and
//! they become its openings. With `Remove`, pick a point in an opening to take it away. A curve
//! that is not inside the roof, or that crosses or sits in another opening, is refused. The roof
//! keeps its id, style and level.

use crate::Message;
use crate::commands::architecture::slab::{contains, ring};
use crate::commands::arguments::{objects, refuse_locked};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::roofs::ROOF_TYPE;
use curva_architecture::slabs;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_document::{Document, Shape};
use curva_kernel::Point;

const CURVES: &str = "Curves";
const REMOVE: &str = "Remove";

/// The points the command was given, in order: the roof, then the opening to remove.
fn clicks(cx: &Context<'_>) -> Vec<Point> {
    cx.values.iter().filter_map(|v| v.point()).collect()
}

/// The roof whose outline holds `at`, in plan.
fn roof_at(doc: &Document, at: Point) -> Option<u64> {
    doc.state().objects.iter().map(|o| o.id).find(|&id| {
        doc.opo_object(id).is_some_and(|o| {
            o.opo_type == ROOF_TYPE
                && o.inputs
                    .get(BOUNDARY)
                    .is_some_and(|outline| contains(outline, at))
        })
    })
}

/// The openings a roof holds, in their order.
fn holes_of(object: &OpoObject) -> Vec<Vec<Point>> {
    (0..)
        .map_while(|n| object.inputs.get(&slabs::hole(n)).cloned())
        .collect()
}

/// Whether the sides of two closed rings cross. Touching does not count.
fn crosses(a: &[Point], b: &[Point]) -> bool {
    let orient = |p: Point, q: Point, r: Point| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let sides = |poly: &[Point]| -> Vec<(Point, Point)> {
        poly.iter()
            .zip(poly.iter().cycle().skip(1))
            .map(|(&p, &q)| (p, q))
            .collect()
    };
    sides(a).iter().any(|&(p, q)| {
        sides(b).iter().any(|&(r, s)| {
            orient(r, s, p) * orient(r, s, q) < 0.0 && orient(p, q, r) * orient(p, q, s) < 0.0
        })
    })
}

/// Whether `hole` may be an opening of a roof with `outline` and `holes`: inside the outline, and
/// clear of the other openings, neither crossing them nor lying in one.
fn fits(outline: &[Point], holes: &[Vec<Point>], hole: &[Point]) -> bool {
    hole.iter().all(|&p| contains(outline, p))
        && !crosses(outline, hole)
        && holes.iter().all(|other| {
            !crosses(other, hole) && !contains(other, hole[0]) && !contains(hole, other[0])
        })
}

/// The recipe.
#[derive(Default)]
pub struct RoofOpening;

impl Recipe for RoofOpening {
    const NAME: &'static str = "roofopening";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(CURVES),
        OptionDef::mode(REMOVE),
        OptionDef::undo(),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let roof = StepDef::point("prompt.roofopening.roof");
        match cx.mode {
            Some(CURVES) => vec![roof, StepDef::objects("prompt.roofopening.curves").curves()],
            Some(REMOVE) => vec![roof, StepDef::point("prompt.roofopening.remove")],
            _ => vec![roof.offering(&[CURVES, REMOVE, "Undo"])],
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        refuse_locked(cx, objects(cx, 0))?;
        if cx.previewing {
            return Ok(Made::default());
        }
        let points = clicks(cx);
        let Some(&at) = points.first() else {
            return Ok(Made::default());
        };
        let Some(id) = roof_at(cx.doc, at) else {
            return Err(Message::new("error.roofopening.noroof"));
        };
        let Some(original) = cx.doc.opo_object(id) else {
            return Ok(Made::default());
        };
        let mut roof = original.clone();
        let outline = roof.inputs.get(BOUNDARY).cloned().unwrap_or_default();
        let mut holes = holes_of(&roof);
        let old_count = holes.len();
        if cx.mode == Some(REMOVE) {
            let Some(&point) = points.get(1) else {
                return Ok(Made::default());
            };
            let Some(n) = holes.iter().position(|hole| contains(hole, point)) else {
                return Err(Message::new("error.roofopening.nohole"));
            };
            holes.remove(n);
        } else if cx.mode == Some(CURVES) {
            for &curve in objects(cx, 1) {
                let opening = cx
                    .doc
                    .state()
                    .objects
                    .iter()
                    .find(|o| o.id == curve)
                    .and_then(|o| o.shape.curve())
                    .and_then(ring);
                let Some(opening) = opening else {
                    return Err(Message::new("error.roof.closed"));
                };
                if !fits(&outline, &holes, &opening) {
                    return Err(Message::new("error.roofopening.crosses"));
                }
                holes.push(opening);
            }
        } else {
            return Ok(Made::default());
        }
        // The openings sit at the roof's height, as its outline does.
        let height = outline.first().map_or(0.0, |p| p[2]);
        for hole in &mut holes {
            for p in hole.iter_mut() {
                p[2] = height;
            }
        }
        for n in 0..old_count {
            roof.inputs.remove(&slabs::hole(n));
        }
        for (n, hole) in holes.into_iter().enumerate() {
            roof.inputs.insert(slabs::hole(n), hole);
        }
        Ok(Made {
            replace: vec![(id, Shape::Opo(roof))],
            message: Some(Message::new("done.roofopening")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Processor;
    use crate::commands::run;

    fn square(x: f64, y: f64, side: f64) -> Vec<Point> {
        vec![
            [x, y, 0.0],
            [x + side, y, 0.0],
            [x + side, y + side, 0.0],
            [x, y + side, 0.0],
        ]
    }

    fn roof_objects(doc: &Document) -> Vec<(u64, OpoObject)> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id).map(|r| (o.id, r.clone())))
            .filter(|(_, r)| r.opo_type == ROOF_TYPE)
            .collect()
    }

    /// A 6 × 4 m roof, made by its outline; returns its id.
    fn a_roof(doc: &mut Document) -> u64 {
        run(
            doc,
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
        roof_objects(doc)[0].0
    }

    /// Picks the curves drawn after `before` as openings of the roof at 3000,2000.
    fn open_over_the_roof(doc: &mut Document, before: u64) {
        let curves: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&o| o != before)
            .collect();
        let mut processor = Processor::default();
        processor.submit(doc, "roofopening");
        processor.submit(doc, "curves");
        processor.submit(doc, "3000,2000");
        doc.select(&curves);
        processor.submit(doc, "");
    }

    #[test]
    fn an_opening_fits_inside_the_outline() {
        let outline = square(0.0, 0.0, 6000.0);
        assert!(fits(&outline, &[], &square(1000.0, 1000.0, 1000.0)));
    }

    #[test]
    fn an_opening_crossing_the_outline_is_refused() {
        let outline = square(0.0, 0.0, 6000.0);
        assert!(!fits(&outline, &[], &square(5500.0, 1000.0, 1000.0)));
    }

    #[test]
    fn an_opening_crossing_or_inside_another_is_refused() {
        let outline = square(0.0, 0.0, 6000.0);
        let first = vec![square(1000.0, 1000.0, 1000.0)];
        assert!(!fits(&outline, &first, &square(1500.0, 1500.0, 1000.0)));
        assert!(!fits(&outline, &first, &square(1200.0, 1200.0, 200.0)));
        assert!(fits(&outline, &first, &square(3000.0, 1000.0, 500.0)));
    }

    #[test]
    fn a_closed_curve_is_added_to_a_roof_already_made_and_the_roof_keeps_its_id() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
        open_over_the_roof(&mut doc, id);
        let roofs = roof_objects(&doc);
        assert_eq!(roofs.len(), 1, "still one roof");
        assert_eq!(roofs[0].0, id, "the roof keeps its id");
        assert_eq!(roofs[0].1.inputs["hole 0"].len(), 4);
    }

    #[test]
    fn a_point_in_an_opening_removes_it_and_the_roof_keeps_its_id() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
        open_over_the_roof(&mut doc, id);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "roofopening");
        processor.submit(&mut doc, "remove");
        processor.submit(&mut doc, "3000,2000");
        processor.submit(&mut doc, "1500,1500");
        let roofs = roof_objects(&doc);
        assert_eq!(roofs[0].0, id, "the roof keeps its id");
        assert!(!roofs[0].1.inputs.contains_key("hole 0"));
    }

    #[test]
    fn a_curve_across_the_roof_edge_is_refused_and_the_roof_is_unchanged() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        run(&mut doc, &["rectangle", "5500,1000", "6500,2000"]);
        open_over_the_roof(&mut doc, id);
        let roofs = roof_objects(&doc);
        assert_eq!(roofs[0].0, id);
        assert!(!roofs[0].1.inputs.contains_key("hole 0"));
    }
}
