//! `Clash`: finds the pairs of objects that share solid volume, and selects them. Boxes are
//! compared first, then the solids themselves, so that objects which only touch are not clashes.
//! A door in its own wall, and two walls joined at a corner, are not clashes either.

use crate::{Answer, Command, Message, Step};
use curva_architecture::walls::WALL_TYPE;
use curva_document::{Document, Shape};
use curva_kernel::{Body, Combine, Point};

/// Two walls share this much of their smaller volume, at most, when they are only joined.
const JOINT_SHARE: f64 = 0.02;

/// The smallest shared volume that counts, in cubic millimetres.
const MIN_VOLUME_MM3: f64 = 1000.0;

/// One solid taking part: its id, its body, its box, its volume, whether it is a wall, and the wall
/// a door sits in, if it is one.
pub(crate) struct Solid<'a> {
    pub id: u64,
    pub body: &'a Body,
    pub bounds: (Point, Point),
    pub volume: f64,
    pub wall: bool,
    pub host: Option<u64>,
}

/// Whether two boxes overlap by more than `tolerance` in every direction. Boxes that only touch
/// do not overlap.
pub(crate) fn boxes_overlap(a: (Point, Point), b: (Point, Point), tolerance: f64) -> bool {
    (0..3).all(|k| a.1[k].min(b.1[k]) - a.0[k].max(b.0[k]) > tolerance)
}

/// The volume two solids share, or `None` when the kernel cannot tell.
pub(crate) fn shared_volume(a: &Body, b: &Body) -> Option<f64> {
    match a.combined(b, Combine::Intersection).ok()? {
        Some(common) => common.volume().ok(),
        None => Some(0.0),
    }
}

/// Whether two solids are no clash whatever they share: one is a door in the other wall, or both
/// are walls joined at a corner, sharing only a small part of the smaller one.
fn allowed(a: &Solid<'_>, b: &Solid<'_>, shared: f64) -> bool {
    if a.host == Some(b.id) || b.host == Some(a.id) {
        return true;
    }
    a.wall && b.wall && shared <= JOINT_SHARE * a.volume.min(b.volume)
}

/// The pairs of ids that clash, in the order the solids are given. `unit_mm` is how many
/// millimetres one model unit is.
pub(crate) fn clashing_pairs(solids: &[Solid<'_>], unit_mm: f64) -> Vec<(u64, u64)> {
    let tolerance = 1.0 / unit_mm;
    let min_volume = MIN_VOLUME_MM3 / unit_mm.powi(3);
    let mut pairs = Vec::new();
    for (i, a) in solids.iter().enumerate() {
        for b in &solids[i + 1..] {
            if !boxes_overlap(a.bounds, b.bounds, tolerance) {
                continue;
            }
            let Some(shared) = shared_volume(a.body, b.body) else {
                continue;
            };
            if shared > min_volume && !allowed(a, b, shared) {
                pairs.push((a.id, b.id));
            }
        }
    }
    pairs
}

/// `Clash`: the selection's objects, or all of them when nothing is selected, checked in pairs.
#[derive(Default)]
pub struct Clash;

/// The solids the objects make: a body, or an OPO object's built copy. Built copies are left out
/// as objects of their own, so that each solid is counted once.
fn solids<'a>(doc: &'a Document, ids: &[u64]) -> Vec<Solid<'a>> {
    let objects = &doc.state().objects;
    let built: Vec<u64> = objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(opo) => opo.built,
            _ => None,
        })
        .collect();
    ids.iter()
        .filter(|&&id| !built.contains(&id))
        .filter_map(|&id| {
            let object = objects.iter().find(|o| o.id == id && !o.hidden)?;
            let (body, wall, host) = match &object.shape {
                Shape::Body(body) => (body, false, None),
                Shape::Opo(opo) => {
                    let copy = objects.iter().find(|o| Some(o.id) == opo.built)?;
                    let body = copy.shape.body()?;
                    let wall = opo.opo_type == WALL_TYPE;
                    (body, wall, opo.host.as_ref().map(|h| h.wall))
                }
                _ => return None,
            };
            let bounds = body.bounds().ok()?;
            let volume = body.volume().ok()?;
            Some(Solid {
                id,
                body,
                bounds,
                volume,
                wall,
                host,
            })
        })
        .collect()
}

impl Command for Clash {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let selected = doc.selection();
        let ids = if selected.is_empty() {
            doc.selectable()
        } else {
            selected
        };
        let unit_mm = doc.state().unit.millimetres();
        let pairs = clashing_pairs(&solids(doc, &ids), unit_mm);
        if pairs.is_empty() {
            return Step::Done(Some(Message::new("done.clash_none")));
        }
        let mut both: Vec<u64> = pairs.iter().flat_map(|&(a, b)| [a, b]).collect();
        both.sort_unstable();
        both.dedup();
        let list = pairs
            .iter()
            .map(|(a, b)| format!("{a}-{b}"))
            .collect::<Vec<_>>()
            .join(", ");
        doc.select(&both);
        Step::Done(Some(Message::with(
            "done.clash",
            vec![pairs.len().to_string(), list],
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(at: [f64; 3], size: f64) -> Body {
        Body::cuboid(at, [size, size, size]).expect("a cube")
    }

    fn solid(id: u64, body: &Body) -> Solid<'_> {
        Solid {
            id,
            body,
            bounds: body.bounds().expect("bounds"),
            volume: body.volume().expect("volume"),
            wall: false,
            host: None,
        }
    }

    #[test]
    fn boxes_that_only_touch_do_not_overlap() {
        let a = ([0.0; 3], [1.0; 3]);
        let touching = ([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]);
        let apart = ([3.0, 0.0, 0.0], [4.0, 1.0, 1.0]);
        let across = ([0.5, 0.5, 0.5], [1.5, 1.5, 1.5]);
        assert!(!boxes_overlap(a, touching, 1e-6));
        assert!(!boxes_overlap(a, apart, 1e-6));
        assert!(boxes_overlap(a, across, 1e-6));
    }

    #[test]
    fn overlapping_solids_clash_and_touching_ones_do_not() {
        let a = cube([0.0; 3], 1000.0);
        let overlapping = cube([500.0, 0.0, 0.0], 1000.0);
        let touching = cube([1000.0, 0.0, 0.0], 1000.0);
        let solids = [solid(1, &a), solid(2, &overlapping), solid(3, &touching)];
        assert_eq!(clashing_pairs(&solids, 1.0), vec![(1, 2), (2, 3)]);
    }

    #[test]
    fn a_door_in_its_own_wall_is_not_a_clash() {
        let wall = cube([0.0; 3], 1000.0);
        let door = cube([500.0, 0.0, 0.0], 500.0);
        let mut door_solid = solid(2, &door);
        door_solid.host = Some(1);
        let wall_solid = solid(1, &wall);
        assert!(clashing_pairs(&[wall_solid, door_solid], 1.0).is_empty());
    }

    #[test]
    fn walls_joined_at_a_corner_are_not_clashes_but_crossing_walls_are() {
        let a = cube([0.0; 3], 1000.0);
        let corner = cube([900.0, 900.0, 0.0], 1000.0);
        let mut joined = [solid(1, &a), solid(2, &corner)];
        joined[0].wall = true;
        joined[1].wall = true;
        assert!(clashing_pairs(&joined, 1.0).is_empty());
        let across = cube([0.0, 400.0, 0.0], 1000.0);
        let mut crossing = [solid(1, &a), solid(2, &across)];
        crossing[0].wall = true;
        crossing[1].wall = true;
        assert_eq!(clashing_pairs(&crossing, 1.0), vec![(1, 2)]);
    }
}
