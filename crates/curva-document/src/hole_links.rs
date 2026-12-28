//! A slab's holes made from curves follow them (object memory): each hole keeps the curve it was
//! made from, in [`OpoObject::hole_curves`], and when that curve moves or changes, the hole is
//! remade from it in the same step. A curve moved partly or fully outside its slab leaves the hole
//! at its last valid outline, marked with [`HOLE_OUT_OF_DATE`] on the slab, and keeps the link: moved
//! back inside, the hole follows again. A hole whose curve is gone keeps its outline and loses its
//! link. A copy made with its curve links to the copied curve; a copy made alone has none.

use crate::blocks::{PLACED_AS_IS, Placement, followed_by, placed};
use crate::opo::{BOUNDARY, OpoObject};
use crate::{Document, Shape};
use curva_kernel::Point;
use std::sync::Arc;

/// The user text key a slab carries while one of its holes' curves lies outside it.
pub const HOLE_OUT_OF_DATE: &str = ".curva.hole.out_of_date";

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

/// Whether `p` is inside the closed outline `poly`, in plan (even-odd rule).
fn inside(poly: &[Point], p: Point) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Whether the plan segments `a`-`b` and `c`-`d` cross.
fn crosses(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    (side(a, b, c) * side(a, b, d)) < 0.0 && (side(c, d, a) * side(c, d, b)) < 0.0
}

/// Whether a hole's `ring` lies in the slab's `outline`: every corner inside and no edge crossing.
fn fits(outline: &[Point], ring: &[Point]) -> bool {
    if outline.len() < 3 || !ring.iter().all(|p| inside(outline, *p)) {
        return false;
    }
    let edges = |pts: &[Point]| -> Vec<(Point, Point)> {
        (0..pts.len())
            .map(|i| (pts[i], pts[(i + 1) % pts.len()]))
            .collect()
    };
    edges(ring)
        .iter()
        .all(|(a, b)| edges(outline).iter().all(|(c, d)| !crosses(*a, *b, *c, *d)))
}

impl OpoObject {
    /// Records that hole number `hole` of this slab was made from curve `curve`.
    pub fn link_hole(&mut self, hole: usize, curve: u64) {
        if self.hole_curves.len() <= hole {
            self.hole_curves.resize(hole + 1, None);
        }
        self.hole_curves[hole] = Some(curve);
        if let Some(moved) = self.hole_moves.get_mut(hole) {
            *moved = PLACED_AS_IS;
        }
    }

    /// The move of hole number `hole` since it was linked to its curve: no move when it has none.
    fn hole_move(&self, hole: usize) -> Placement {
        self.hole_moves.get(hole).copied().unwrap_or(PLACED_AS_IS)
    }
}

impl Document {
    /// Remakes each slab hole that follows a curve from that curve as it is now. A curve outside the
    /// slab keeps the hole's last valid outline and marks the slab; a curve that is gone keeps the
    /// outline and loses its link.
    pub(crate) fn refresh_hole_links(&mut self) {
        for index in 0..self.state.objects.len() {
            let Shape::Opo(slab) = &self.state.objects[index].shape else {
                continue;
            };
            if slab.hole_curves.iter().all(Option::is_none) {
                continue;
            }
            let slab = slab.clone();
            let outline = slab.inputs.get(BOUNDARY).cloned().unwrap_or_default();
            let mut updated = slab.clone();
            let mut stale = false;
            for (hole, link) in slab.hole_curves.iter().enumerate() {
                let Some(curve) = *link else {
                    continue;
                };
                let moved = slab.hole_move(hole);
                let ring = self.state.object(curve).and_then(|o| match &o.shape {
                    Shape::Curve(c) => closed_corners(c),
                    _ => None,
                });
                let ring: Option<Vec<Point>> =
                    ring.map(|pts| pts.into_iter().map(|p| placed(p, &moved)).collect());
                match ring {
                    Some(ring) if fits(&outline, &ring) => {
                        updated.inputs.insert(hole_key(hole), ring);
                    }
                    Some(_) => stale = true,
                    None => updated.hole_curves[hole] = None,
                }
            }
            let object = &self.state.objects[index];
            let was = object.user_text.contains_key(HOLE_OUT_OF_DATE);
            if updated == slab && stale == was {
                continue;
            }
            let object = Arc::make_mut(&mut self.state.objects[index]);
            if updated != slab {
                object.shape = Shape::Opo(updated);
            }
            if stale {
                object
                    .user_text
                    .insert(HOLE_OUT_OF_DATE.to_owned(), "1".to_owned());
            } else {
                object.user_text.remove(HOLE_OUT_OF_DATE);
            }
        }
    }

    /// Records that the slabs in `moved` have moved by `change`: a hole whose curve is not in
    /// `moved` keeps following its curve, now moved by the same change. A curve moved with its slab
    /// is already where it should be, so its hole is not moved twice.
    pub(crate) fn follow_holes(&mut self, moved: &dyn Fn(u64) -> bool, change: &Placement) {
        for object in &mut self.state.objects {
            if !moved(object.id) {
                continue;
            }
            let Shape::Opo(slab) = &object.shape else {
                continue;
            };
            let links = slab.hole_curves.clone();
            if links.iter().all(|link| link.is_none_or(moved)) {
                continue;
            }
            let Shape::Opo(slab) = &mut Arc::make_mut(object).shape else {
                continue;
            };
            for (hole, link) in links.iter().enumerate() {
                let Some(curve) = *link else {
                    continue;
                };
                if moved(curve) {
                    continue;
                }
                if slab.hole_moves.len() <= hole {
                    slab.hole_moves.resize(hole + 1, PLACED_AS_IS);
                }
                slab.hole_moves[hole] = followed_by(&slab.hole_moves[hole], change);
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
