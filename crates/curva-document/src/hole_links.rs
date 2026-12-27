//! A slab's holes made from curves follow them (object memory): each hole keeps the curve it was
//! made from, in [`OpoObject::hole_curves`], and when that curve moves or changes, the hole is
//! remade from it in the same step. A hole whose curve is gone keeps its last outline and loses
//! its link. A copy made with its curve links to the copied curve; a copy made alone has none.

use crate::opo::OpoObject;
use crate::{Document, Shape};
use curva_kernel::Point;
use std::sync::Arc;

/// The input key of a slab's hole number `n`. The slab code names holes the same way
/// (`curva_architecture::slabs::hole`); the two must stay the same.
fn hole_key(n: usize) -> String {
    format!("hole {n}")
}

/// The corners of a closed polyline curve, without its repeated last point, or `None` when
/// `curve` is not one with at least three corners.
fn closed_corners(curve: &curva_kernel::Curve) -> Option<Vec<Point>> {
    let mut points = match (curve.control_points(), curve.is_closed()) {
        (Ok(points), Ok(true)) => points,
        _ => return None,
    };
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    (points.len() >= 3).then_some(points)
}

impl OpoObject {
    /// Records that hole number `hole` of this slab was made from curve `curve`.
    pub fn link_hole(&mut self, hole: usize, curve: u64) {
        if self.hole_curves.len() <= hole {
            self.hole_curves.resize(hole + 1, None);
        }
        self.hole_curves[hole] = Some(curve);
    }
}

impl Document {
    /// Remakes each slab hole that follows a curve from that curve as it is now. A hole whose
    /// curve is gone keeps its outline and loses its link.
    pub(crate) fn refresh_hole_links(&mut self) {
        for index in 0..self.state.objects.len() {
            let Shape::Opo(slab) = &self.state.objects[index].shape else {
                continue;
            };
            if slab.hole_curves.iter().all(Option::is_none) {
                continue;
            }
            let mut updated: OpoObject = slab.clone();
            for (hole, link) in slab.hole_curves.iter().enumerate() {
                let Some(curve) = *link else {
                    continue;
                };
                match self.state.object(curve).and_then(|o| match &o.shape {
                    Shape::Curve(c) => closed_corners(c),
                    _ => None,
                }) {
                    Some(ring) => {
                        updated.inputs.insert(hole_key(hole), ring);
                    }
                    None => updated.hole_curves[hole] = None,
                }
            }
            if updated != *slab {
                Arc::make_mut(&mut self.state.objects[index]).shape = Shape::Opo(updated);
            }
        }
    }

    /// Gives copy `copy` the hole links it has, to the copies of their curves: `copied` gives
    /// the copy of a curve, or `None` when that curve was not copied, and the link is cleared.
    pub(crate) fn relink_holes(&mut self, copy: u64, copied: impl Fn(u64) -> Option<u64>) {
        let Some(object) = self.state.object_mut(copy) else {
            return;
        };
        let Shape::Opo(slab) = &mut Arc::make_mut(object).shape else {
            return;
        };
        for link in &mut slab.hole_curves {
            *link = link.and_then(&copied);
        }
    }
}
