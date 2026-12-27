//! `SlabSplit`: pick a slab, then a line or a closed curve in plan that cuts it. The slab becomes one
//! slab for each piece: the first (on the left of a line) keeps the slab's place and settings, the
//! others are new slabs alongside it. Holes go with the piece they lie in. A cutter that does not
//! divide the slab is refused with the reason. It is one undo step.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_architecture::slab_split::{Cutter, Piece, split};
use curva_architecture::slabs::{BOUNDARY, SLAB_TYPE, hole};
use curva_document::Shape;
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point, gap};

const SLAB: &str = "prompt.slabsplit.slab";
const CUTTER: &str = "prompt.slabsplit.cutter";

/// Points around a circle used to cut with it.
const CIRCLE_SIDES: usize = 96;

/// The recipe.
#[derive(Default)]
pub struct SlabSplit;

impl Recipe for SlabSplit {
    const NAME: &'static str = "slabsplit";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects(SLAB).one()];
        if !objects(cx, 0).is_empty() {
            steps.push(StepDef::objects(CUTTER).one().curves());
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(&slab_id), Some(&cutter_id)) = (objects(cx, 0).first(), objects(cx, 1).first())
        else {
            return Ok(Made::default());
        };
        let Some(object) = cx
            .doc
            .opo_object(slab_id)
            .filter(|o| o.opo_type == SLAB_TYPE)
        else {
            return Err(Message::new("error.slabsplit.not_slab"));
        };
        let curve = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == cutter_id)
            .and_then(|o| o.shape.curve());
        let cutter = curve
            .and_then(cutter_of)
            .ok_or_else(|| Message::new("error.slabsplit.cutter"))?;
        let outline: Vec<Point> = object
            .inputs
            .get(BOUNDARY)
            .cloned()
            .ok_or_else(|| Message::new("error.slabsplit.not_slab"))?;
        let holes: Vec<Vec<Point>> = (0..)
            .map_while(|n| object.inputs.get(&hole(n)).cloned())
            .collect();
        let pieces = split(&outline, &holes, &cutter)
            .ok_or_else(|| Message::new("error.slabsplit.no_cut"))?;
        let mut shapes = pieces.iter().map(|piece| piece_object(object, piece));
        let replace = shapes
            .next()
            .map(|first| (slab_id, Shape::Opo(first)))
            .into_iter()
            .collect();
        // The other pieces are new slabs on the same level, with the same settings.
        let derived = shapes
            .map(|shape| Derived {
                shape: Shape::Opo(shape),
                from: slab_id,
                history: None,
            })
            .collect();
        Ok(Made {
            replace,
            derived,
            message: Some(Message::new("done.slabsplit")),
            ..Made::default()
        })
    }
}

/// The cutter a curve makes: a straight line, a closed polyline or a circle. Other curves cannot
/// cut a slab yet.
fn cutter_of(curve: &Curve) -> Option<Cutter> {
    match curve {
        Curve::Line { start, end } => Some(Cutter::Line(*start, *end)),
        Curve::Polyline { points, closed } => {
            let mut points = points.clone();
            let repeated = points.len() > 1 && gap(points[0], points[points.len() - 1]) < 1e-9;
            if repeated {
                points.pop();
            }
            if (*closed || repeated) && points.len() >= 3 {
                Some(Cutter::Ring(points))
            } else if !*closed && !repeated && points.len() == 2 {
                Some(Cutter::Line(points[0], points[1]))
            } else {
                None
            }
        }
        Curve::Circle {
            centre,
            radius,
            x,
            y,
        } => {
            let ring: Vec<Point> = (0..CIRCLE_SIDES)
                .map(|i| {
                    let angle = std::f64::consts::TAU * i as f64 / CIRCLE_SIDES as f64;
                    let (c, s) = (angle.cos() * radius, angle.sin() * radius);
                    std::array::from_fn(|k| centre[k] + c * x[k] + s * y[k])
                })
                .collect();
            Some(Cutter::Ring(ring))
        }
        _ => None,
    }
}

/// A new slab for one piece: the slab's own settings and level, with the piece's outline and holes.
fn piece_object(object: &OpoObject, piece: &Piece) -> OpoObject {
    let mut slab = object.clone();
    // The holes of the slab are numbered from 0, so these are all of them.
    for n in 0.. {
        if slab.inputs.remove(&hole(n)).is_none() {
            break;
        }
    }
    slab.inputs
        .insert(BOUNDARY.to_owned(), piece.outline.clone());
    for (n, hole_points) in piece.holes.iter().enumerate() {
        slab.inputs.insert(hole(n), hole_points.clone());
    }
    slab.built = None;
    slab
}

#[cfg(test)]
mod tests {
    use super::*;

    use curva_document::Document;

    /// A slab 6 m by 4 m, drawn on the plan at height 0.
    fn slab(doc: &mut Document) -> u64 {
        let outline = vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, outline))
    }

    fn slabs(doc: &Document) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == SLAB_TYPE))
            .map(|o| o.id)
            .collect()
    }

    #[test]
    fn a_line_across_a_slab_makes_two_slabs() {
        let mut doc = Document::default();
        let floor = slab(&mut doc);
        let line = doc.add(Curve::line([2500.0, -1000.0, 0.0], [2500.0, 5000.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabsplit");
        doc.select(&[floor]);
        processor.submit(&mut doc, "");
        doc.select(&[line]);
        processor.submit(&mut doc, "");
        assert_eq!(slabs(&doc).len(), 2, "the slab is cut into two");
        assert!(
            slabs(&doc).contains(&floor),
            "the first piece keeps the slab"
        );
    }

    #[test]
    fn each_piece_keeps_the_slab_layers_and_a_hole_goes_with_its_piece() {
        let mut doc = Document::default();
        let floor = slab(&mut doc);
        let layers = serde_json::json!([{"thickness": 0.2}, {"thickness": 0.09}]);
        let hole_points = vec![
            [4000.0, 1000.0, 0.0],
            [5000.0, 1000.0, 0.0],
            [5000.0, 2000.0, 0.0],
            [4000.0, 2000.0, 0.0],
        ];
        doc.edit_opo(floor, |o| {
            o.values.insert("layers".to_owned(), layers.clone());
            o.inputs.insert(hole(0), hole_points);
        });
        let line = doc.add(Curve::line([2500.0, -1000.0, 0.0], [2500.0, 5000.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slabsplit");
        doc.select(&[floor]);
        processor.submit(&mut doc, "");
        doc.select(&[line]);
        processor.submit(&mut doc, "");
        let mut holes = 0;
        for id in slabs(&doc) {
            let piece = doc.opo_object(id).expect("a slab");
            assert_eq!(piece.values.get("layers"), Some(&layers));
            holes += (0..).map_while(|n| piece.inputs.get(&hole(n))).count();
        }
        assert_eq!(holes, 1, "the hole at 4 m goes with the piece it lies in");
    }
}
