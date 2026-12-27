//! Railings on a slab's sides. A railing keeps the slab it follows and the sides it runs along,
//! and stands a set distance inside them: when the slab's outline, height or level changes, the
//! railing follows, as a door follows its wall. A side that goes keeps the railing's last path and
//! marks it lost; a slab that goes leaves the railing where it stands, as a free one.

use crate::opo::{BOUNDARY, PATH};
use crate::{Document, Shape};
use curva_kernel::{Point, offset_run};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A side of a slab: its ring (0 is the outline, `n` the hole `n - 1`) and the index of its edge
/// in that ring, from the ring's point at that index to the next.
pub type Side = (usize, usize);

/// The slab a railing follows, and the sides of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OnSlab {
    /// The slab, by id.
    pub slab: u64,
    /// The sides it runs along, in ring order: those next to each other make one run.
    pub sides: Vec<Side>,
    /// How far inside the sides it stands, in the model's unit.
    pub inset: f64,
    /// How far above the slab's level, in the model's unit (the railing's `BaseOffset`).
    pub base: f64,
    /// Whether one of its sides has gone: it keeps its last path until one comes back.
    #[serde(default, skip_serializing_if = "is_false")]
    pub lost: bool,
}

fn is_false(flag: &bool) -> bool {
    !*flag
}

/// Why a railing cannot be put on its slab now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gone {
    /// The slab is not there, or has no outline.
    Slab,
    /// A side is not there, or the sides are not one run of one ring.
    Side,
    /// The sides turn round at this inset, as a wall's run would.
    Collapsed,
}

/// The input of a slab's hole `n`, as the architecture's slab defines it.
fn hole(n: usize) -> String {
    format!("hole {n}")
}

/// A ring without its closing point.
fn open(points: &[Point]) -> Vec<Point> {
    let mut ring = points.to_vec();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    ring
}

/// The rings of a slab: its outline first, then each hole, each without its closing point. Empty
/// when `slab` is not a slab with an outline.
#[must_use]
pub fn rings(doc: &Document, slab: u64) -> Vec<Vec<Point>> {
    let Some(object) = doc.opo_object(slab) else {
        return Vec::new();
    };
    let Some(outline) = object.inputs.get(BOUNDARY) else {
        return Vec::new();
    };
    let mut rings = vec![open(outline)];
    rings.extend((0..).map_while(|n| object.inputs.get(&hole(n)).map(|h| open(h))));
    rings
}

/// Whether a ring turns anticlockwise in plan.
fn anticlockwise(ring: &[Point]) -> bool {
    let twice: f64 = ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum();
    twice > 0.0
}

/// The path a railing follows along `on`'s sides, now: the sides' run, moved inside the slab by the
/// inset and set at the slab's level plus the base. Sides of one ring, next to each other, make one
/// run; the whole ring, with its closing point, makes a closed one.
///
/// # Errors
///
/// [`Gone::Slab`] when the slab is not there, [`Gone::Side`] when a side is not, or the sides are
/// not one run of one ring, and [`Gone::Collapsed`] when the inset turns the run round.
pub fn path_of(doc: &Document, on: &OnSlab) -> Result<Vec<Point>, Gone> {
    let slab = doc.opo_object(on.slab).ok_or(Gone::Slab)?;
    let rings = rings(doc, on.slab);
    let (first_ring, first_edge) = *on.sides.first().ok_or(Gone::Side)?;
    let ring = rings.get(first_ring).ok_or(Gone::Side)?;
    let n = ring.len();
    if n < 3 {
        return Err(Gone::Slab);
    }
    // One run: the sides of one ring, each the next after the one before.
    let mut run = Vec::with_capacity(on.sides.len() + 1);
    for (i, &(ring_index, edge)) in on.sides.iter().enumerate() {
        if ring_index != first_ring || edge >= n || edge != (first_edge + i) % n {
            return Err(Gone::Side);
        }
        run.push(ring[edge]);
    }
    let last = (first_edge + on.sides.len()) % n;
    run.push(ring[last]);
    // The outline keeps the slab inside its left when anticlockwise; a hole keeps it on its right.
    let inside_left = anticlockwise(ring) == (first_ring == 0);
    let signed = if inside_left { on.inset } else { -on.inset };
    let mut path = offset_run(&run, signed).ok_or(Gone::Collapsed)?;
    let level = slab
        .level
        .and_then(|on_level| doc.state().levels.get(on_level.id))
        .map(|level| level.elevation);
    for p in &mut path {
        p[2] = level.unwrap_or(p[2]) + on.base;
    }
    Ok(path)
}

impl Document {
    /// Puts each railing on a slab's sides back on them, from the slab as it is now. A side gone
    /// keeps the last path and is marked lost; a slab gone leaves the railing where it is, free.
    pub(crate) fn follow_slabs(&mut self) {
        for index in 0..self.state.objects.len() {
            let Shape::Opo(object) = &self.state.objects[index].shape else {
                continue;
            };
            let Some(on) = object.on_slab.clone() else {
                continue;
            };
            let mut updated = object.clone();
            match path_of(self, &on) {
                Ok(path) => {
                    updated.inputs.insert(PATH.to_owned(), path);
                    updated.level = self.opo_object(on.slab).and_then(|s| s.level);
                    updated.on_slab = Some(OnSlab { lost: false, ..on });
                }
                Err(Gone::Slab) => updated.on_slab = None,
                Err(Gone::Side | Gone::Collapsed) => {
                    updated.on_slab = Some(OnSlab { lost: true, ..on });
                }
            }
            if updated != *object {
                Arc::make_mut(&mut self.state.objects[index]).shape = Shape::Opo(updated);
            }
        }
    }
}
