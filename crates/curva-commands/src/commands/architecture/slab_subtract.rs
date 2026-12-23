//! `SlabSubtract`: a closed curve drawn wholly inside a slab's outline becomes a hole in it. A curve
//! across the edge, or one that cuts the slab in two, waits for a boolean on outlines.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::slabs::{BOUNDARY, SLAB_TYPE};
use curva_kernel::{Curve, Point};

/// The slabs to cut, then the closed curves that make the holes.
#[derive(Default)]
pub struct SlabSubtract;

impl Recipe for SlabSubtract {
    const NAME: &'static str = "slabsubtract";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.slabsubtract.slab"),
            StepDef::objects("prompt.slabsubtract.curve").curves(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if objects(cx, 0).is_empty() || objects(cx, 1).is_empty() {
            return Ok(Made::default());
        }
        let mut rings = Vec::new();
        for &id in objects(cx, 1) {
            let curve = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.curve());
            let ring = curve
                .filter(|c| matches!(c.is_closed(), Ok(true)))
                .and_then(|c| c.sample().ok())
                .ok_or_else(|| Message::new("error.slabsubtract.closed"))?;
            rings.push(ring);
        }
        let mut edits = Vec::new();
        for &slab in objects(cx, 0) {
            let Some(object) = cx.doc.opo_object(slab) else {
                continue;
            };
            if object.opo_type != SLAB_TYPE {
                continue;
            }
            let Some(outline) = object.inputs.get(BOUNDARY) else {
                continue;
            };
            // A hole lies in the slab's plane, at the height of its outline.
            let height = outline.first().map_or(0.0, |p| p[2]);
            for ring in rings.iter().filter(|ring| ring_inside(ring, outline)) {
                let flat = ring.iter().map(|p| [p[0], p[1], height]).collect();
                edits.push(Edit::SlabHole(slab, flat));
            }
        }
        if edits.is_empty() {
            return Err(Message::new("error.slabsubtract.outside"));
        }
        let holes = edits.len();
        Ok(Made {
            edits,
            message: Some(Message::with(
                "done.slabsubtract.holes",
                vec![holes.to_string()],
            )),
            ..Made::default()
        })
    }
}

/// Whether every corner of `ring` lies inside `outline`, looking down on both in plan.
fn ring_inside(ring: &[Point], outline: &[Point]) -> bool {
    ring.iter().all(|p| inside_plan([p[0], p[1]], outline))
}

/// Even-odd test of a plan point against an outline's corners.
fn inside_plan(p: [f64; 2], outline: &[Point]) -> bool {
    let Some(last) = outline.len().checked_sub(1) else {
        return false;
    };
    let mut inside = false;
    let mut j = last;
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[j]);
        // Only a side that crosses the point's height can change the count, so b's height differs from a's.
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::ring_inside;
    use curva_kernel::Point;

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]]
    }

    #[test]
    fn a_ring_wholly_inside_is_a_hole_and_one_across_the_edge_is_not() {
        let outline = square(0.0, 0.0, 6000.0, 4000.0);
        assert!(ring_inside(
            &square(1000.0, 1000.0, 2000.0, 2000.0),
            &outline
        ));
        assert!(!ring_inside(
            &square(5000.0, 1000.0, 7000.0, 2000.0),
            &outline
        ));
        assert!(!ring_inside(
            &square(7000.0, 1000.0, 8000.0, 2000.0),
            &outline
        ));
    }
}
