//! `RoofOpening`: openings in a roof already made. Pick the roof, then closed curves over it, and
//! they become its openings. With `Remove`, pick a point in an opening to take it away. A curve
//! that is not inside the roof, or that crosses or sits in another opening, is refused. The roof
//! keeps its id, style and level.

use crate::Message;
use crate::commands::architecture::slab::{contains, ring};
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::roof_cut::slope_under;
use curva_architecture::roof_square;
use curva_architecture::roofs::ROOF_TYPE;
use curva_architecture::slabs;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_document::{Document, Shape};
use curva_kernel::Point;

const CURVES: &str = "Curves";
const REMOVE: &str = "Remove";
/// The option for how an opening is cut: straight down, as before, or square to the slope it lies in.
const CUT: &str = "Cut";
const VERTICAL: &str = "Vertical";
const SQUARE: &str = "Square";
const SKYLIGHT: &str = "Skylight";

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
        OptionDef::name(CUT, VERTICAL),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == CUT).then(|| vec![VERTICAL.to_owned(), SQUARE.to_owned(), SKYLIGHT.to_owned()])
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let roof = StepDef::point("prompt.roofopening.roof");
        match cx.mode {
            Some(CURVES) => vec![roof, StepDef::objects("prompt.roofopening.curves").curves()],
            Some(REMOVE) => vec![roof, StepDef::point("prompt.roofopening.remove")],
            _ => vec![roof.offering(&[CURVES, REMOVE, "Undo"])],
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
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
        let cut_name = cx.name(CUT);
        let skylight = cut_name == SKYLIGHT;
        let square = cut_name == SQUARE || skylight;
        let unit = cx.doc.state().unit.millimetres();
        let mut squares = roof_square::cuts_of(&roof);
        let old_squares = squares.len();
        let mut skylights = roof_square::skylights_of(&roof);
        let old_skylights = skylights.len();
        if cx.mode == Some(REMOVE) {
            let Some(&point) = points.get(1) else {
                return Ok(Made::default());
            };
            // A point in a vertical opening, a square cut or a skylight takes that one away.
            match (
                holes.iter().position(|hole| contains(hole, point)),
                squares.iter().position(|cut| contains(cut, point)),
                skylights.iter().position(|cut| contains(cut, point)),
            ) {
                (Some(n), _, _) => {
                    holes.remove(n);
                }
                (None, Some(n), _) => {
                    squares.remove(n);
                }
                (None, None, Some(n)) => {
                    skylights.remove(n);
                }
                (None, None, None) => return Err(Message::new("error.roofopening.nohole")),
            }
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
                // A new opening, vertical, square or a skylight, must clear every other one alike.
                let taken: Vec<Vec<Point>> = holes
                    .iter()
                    .chain(squares.iter())
                    .chain(skylights.iter())
                    .cloned()
                    .collect();
                if !fits(&outline, &taken, &opening) {
                    return Err(Message::new("error.roofopening.crosses"));
                }
                if square {
                    let bodies = roof_square::roof_bodies(&roof, unit)
                        .map_err(|_| Message::new("error.roofopening.square"))?;
                    let lifted: Option<Vec<(Point, Point)>> =
                        opening.iter().map(|p| slope_under(&bodies, *p)).collect();
                    let lifted = lifted.ok_or_else(|| Message::new("error.roofopening.square"))?;
                    if !roof_square::coplanar(
                        &lifted.iter().map(|(_, on)| *on).collect::<Vec<_>>(),
                        1.0,
                    ) {
                        return Err(Message::new("error.roofopening.square"));
                    }
                    let plan_edges = curva_architecture::roofs::ridge_edges(&bodies);
                    if roof_square::crosses_edges(
                        &lifted.iter().map(|(_, on)| *on).collect::<Vec<_>>(),
                        &plan_edges,
                    ) {
                        return Err(Message::new("error.roofopening.ridge"));
                    }
                    // Every corner on one face: a square over a ridge or hip has corners on two.
                    let first = lifted[0].0;
                    if lifted
                        .iter()
                        .any(|(normal, _)| (0..3).any(|k| (normal[k] - first[k]).abs() > 1e-6))
                    {
                        return Err(Message::new("error.roofopening.ridge"));
                    }
                    let points = lifted.into_iter().map(|(_, on)| on).collect();
                    if skylight {
                        skylights.push(points);
                    } else {
                        squares.push(points);
                    }
                } else {
                    holes.push(opening);
                }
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
        for n in 0..old_squares {
            roof.inputs.remove(&roof_square::key(n));
        }
        for (n, cut) in squares.into_iter().enumerate() {
            roof.inputs.insert(roof_square::key(n), cut);
        }
        for n in 0..old_skylights {
            roof.inputs.remove(&roof_square::skylight_key(n));
        }
        for (n, cut) in skylights.into_iter().enumerate() {
            roof.inputs.insert(roof_square::skylight_key(n), cut);
        }
        Ok(Made {
            replace: vec![(id, Shape::Opo(roof))],
            message: Some(Message::new(if skylight {
                "done.roofopening.skylight"
            } else {
                "done.roofopening"
            })),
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

    /// A roof of 30 degrees, a shed falling towards its low edge, made by its outline.
    fn a_shed_roof_at_30_degrees(doc: &mut Document) -> u64 {
        run(
            doc,
            &[
                "roof",
                "type",
                "shed",
                "slope",
                "30",
                "0,0",
                "8000,0",
                "8000,6000",
                "0,6000",
                "",
            ],
        );
        roof_objects(doc)[0].0
    }

    #[test]
    fn a_square_opening_on_a_30_degree_roof_lies_on_the_slope_and_the_roof_keeps_its_id() {
        let mut doc = Document::default();
        let id = a_shed_roof_at_30_degrees(&mut doc);
        run(&mut doc, &["rectangle", "2500,2000", "3500,3000"]);
        let curves: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&o| o != id)
            .collect();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "roofopening");
        processor.submit(&mut doc, "cut");
        processor.submit(&mut doc, "square");
        processor.submit(&mut doc, "curves");
        processor.submit(&mut doc, "4000,3000");
        doc.select(&curves);
        processor.submit(&mut doc, "");
        let roofs = roof_objects(&doc);
        assert_eq!(roofs[0].0, id, "the roof keeps its id");
        let cut = &roofs[0].1.inputs[&roof_square::key(0)];
        assert_eq!(cut.len(), 4);
        assert!(
            cut.iter().all(|p| p[2] > 0.0),
            "each corner lifted onto the slope: {cut:?}"
        );
        assert!(
            !roofs[0].1.inputs.contains_key("hole 0"),
            "a square cut is not a vertical hole"
        );
    }

    #[test]
    fn a_square_opening_across_the_roof_edge_is_refused_and_the_roof_is_unchanged() {
        let mut doc = Document::default();
        let id = a_shed_roof_at_30_degrees(&mut doc);
        run(&mut doc, &["rectangle", "7500,2000", "8500,3000"]);
        let curves: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&o| o != id)
            .collect();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "roofopening");
        processor.submit(&mut doc, "cut");
        processor.submit(&mut doc, "square");
        processor.submit(&mut doc, "curves");
        processor.submit(&mut doc, "4000,3000");
        doc.select(&curves);
        processor.submit(&mut doc, "");
        let roofs = roof_objects(&doc);
        assert_eq!(roofs[0].0, id);
        assert!(!roofs[0].1.inputs.contains_key(&roof_square::key(0)));
    }

    #[test]
    fn a_square_opening_across_a_ridge_is_refused_and_the_roof_is_unchanged() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "roof",
                "type",
                "gable",
                "0,0",
                "8000,0",
                "8000,6000",
                "0,6000",
                "",
            ],
        );
        let id = roof_objects(&doc)[0].0;
        // A 1000 mm square over y = 3000, where the gable's ridge runs.
        run(&mut doc, &["rectangle", "3500,2500", "4500,3500"]);
        let curves: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&o| o != id)
            .collect();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "roofopening");
        processor.submit(&mut doc, "cut");
        processor.submit(&mut doc, "square");
        processor.submit(&mut doc, "curves");
        processor.submit(&mut doc, "1000,1000");
        doc.select(&curves);
        processor.submit(&mut doc, "");
        let roofs = roof_objects(&doc);
        assert_eq!(roofs[0].0, id);
        assert!(!roofs[0].1.inputs.contains_key(&roof_square::key(0)));
    }

    /// A point in a square cut takes the square away, and the roof keeps its id; its vertical openings stay.
    #[test]
    fn a_point_in_a_square_cut_removes_the_square_and_the_roof_keeps_its_id() {
        let mut doc = Document::default();
        let id = a_shed_roof_at_30_degrees(&mut doc);
        run(&mut doc, &["rectangle", "2500,2000", "3500,3000"]);
        let curves: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&o| o != id)
            .collect();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "roofopening");
        processor.submit(&mut doc, "cut");
        processor.submit(&mut doc, "square");
        processor.submit(&mut doc, "curves");
        processor.submit(&mut doc, "4000,3000");
        doc.select(&curves);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "remove");
        processor.submit(&mut doc, "3000,2500");
        processor.submit(&mut doc, "3000,2500");
        let roofs = roof_objects(&doc);
        assert_eq!(roofs[0].0, id, "the roof keeps its id");
        assert!(
            !roofs[0].1.inputs.contains_key(&roof_square::key(0)),
            "the square cut is taken away"
        );
    }

    /// A vertical opening that crosses a square cut is refused, and the roof is left with only its square.
    #[test]
    fn a_vertical_opening_across_a_square_cut_is_refused() {
        let mut doc = Document::default();
        let id = a_shed_roof_at_30_degrees(&mut doc);
        run(&mut doc, &["rectangle", "2500,2000", "3500,3000"]);
        let curves: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&o| o != id)
            .collect();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "roofopening");
        processor.submit(&mut doc, "cut");
        processor.submit(&mut doc, "square");
        processor.submit(&mut doc, "curves");
        processor.submit(&mut doc, "4000,3000");
        doc.select(&curves);
        processor.submit(&mut doc, "");
        run(&mut doc, &["rectangle", "3000,2500", "4000,3500"]);
        let across: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&o| o != id && !curves.contains(&o))
            .collect();
        processor.submit(&mut doc, "roofopening");
        processor.submit(&mut doc, "cut");
        processor.submit(&mut doc, "vertical");
        processor.submit(&mut doc, "curves");
        processor.submit(&mut doc, "4000,3000");
        doc.select(&across);
        processor.submit(&mut doc, "");
        let roofs = roof_objects(&doc);
        assert_eq!(roofs[0].0, id, "the roof keeps its id");
        assert!(
            !roofs[0].1.inputs.contains_key("hole 0"),
            "a vertical opening across the square is refused"
        );
    }

    /// Picks a skylight on the shed of `a_shed_roof_at_30_degrees`, over the rectangle from 2500,2000 to 3500,3000.
    fn a_skylight_over_the_shed(doc: &mut Document, roof: u64) {
        let last = doc.state().objects.iter().map(|o| o.id).max().unwrap_or(0);
        run(doc, &["rectangle", "2500,2000", "3500,3000"]);
        let curves: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&o| o > last && o != roof)
            .collect();
        let mut processor = Processor::default();
        processor.submit(doc, "roofopening");
        processor.submit(doc, "cut");
        processor.submit(doc, "skylight");
        processor.submit(doc, "curves");
        processor.submit(doc, "4000,3000");
        doc.select(&curves);
        processor.submit(doc, "");
    }

    #[test]
    fn a_point_in_a_skylight_removes_it_and_the_roof_keeps_its_id() {
        let mut doc = Document::default();
        let id = a_shed_roof_at_30_degrees(&mut doc);
        a_skylight_over_the_shed(&mut doc, id);
        assert!(
            roof_objects(&doc)[0]
                .1
                .inputs
                .contains_key(&roof_square::skylight_key(0))
        );
        let mut processor = Processor::default();
        processor.submit(&mut doc, "roofopening");
        processor.submit(&mut doc, "remove");
        processor.submit(&mut doc, "4000,3000");
        processor.submit(&mut doc, "3000,2500");
        let roofs = roof_objects(&doc);
        assert_eq!(roofs[0].0, id, "the roof keeps its id");
        assert!(
            !roofs[0]
                .1
                .inputs
                .contains_key(&roof_square::skylight_key(0))
        );
    }

    #[test]
    fn a_square_cut_across_a_skylight_is_refused_and_the_roof_is_unchanged() {
        let mut doc = Document::default();
        let id = a_shed_roof_at_30_degrees(&mut doc);
        a_skylight_over_the_shed(&mut doc, id);
        let last = doc.state().objects.iter().map(|o| o.id).max().unwrap_or(0);
        run(&mut doc, &["rectangle", "3000,2500", "4000,3500"]);
        let curves: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&o| o > last && o != id)
            .collect();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "roofopening");
        processor.submit(&mut doc, "cut");
        processor.submit(&mut doc, "square");
        processor.submit(&mut doc, "curves");
        processor.submit(&mut doc, "4000,3000");
        doc.select(&curves);
        processor.submit(&mut doc, "");
        let roofs = roof_objects(&doc);
        assert_eq!(roofs[0].0, id);
        assert!(
            roofs[0]
                .1
                .inputs
                .contains_key(&roof_square::skylight_key(0)),
            "the skylight stays"
        );
        assert!(
            !roofs[0].1.inputs.contains_key(&roof_square::key(0)),
            "no square was added"
        );
    }
}
