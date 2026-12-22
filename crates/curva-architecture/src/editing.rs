//! Editing existing walls, openings and slabs (VisualARQ's `vaWallReverse`, `vaFlip`, `vaSlabAdd`
//! and `vaSlabSubtract`): each is a small change to an object's inputs or its host place, made
//! through [`Document::edit_opo`] so it is one undo step and the object rebuilds.

use crate::doors::is_opening;
use crate::slabs::{self, SLAB_TYPE};
use crate::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::{BOUNDARY, PATH};
use curva_kernel::Point;
use geo::{Area, BooleanOps, Coord, LineString, MultiPolygon, Polygon};

/// The plan length of a path, in the model's unit.
fn plan_length(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// Reverses a wall: its path runs the other way, so its sides swap. Doors and windows in it stay
/// where they are in the building: their distance counts from the new first point, and their
/// hinge and swing sides swap with the wall's. Returns whether `wall` is a wall.
pub fn reverse_wall(doc: &mut Document, wall: u64) -> bool {
    let Some(path) = doc
        .opo_object(wall)
        .filter(|o| o.opo_type == WALL_TYPE)
        .and_then(|o| o.inputs.get(PATH).cloned())
    else {
        return false;
    };
    let length = plan_length(&path);
    for opening in doc.hosted_by(wall) {
        doc.edit_opo(opening, |o| {
            if let Some(host) = o.host.as_mut() {
                host.distance = length - host.distance;
                host.hinge_flipped = !host.hinge_flipped;
                host.swing_flipped = !host.swing_flipped;
                host.at = None;
            }
        });
    }
    doc.edit_opo(wall, |o| {
        if let Some(path) = o.inputs.get_mut(PATH) {
            path.reverse();
        }
    });
    true
}

/// Flips a door or a window to open to the other side of its wall. Returns whether `id` is one.
pub fn flip_opening(doc: &mut Document, id: u64) -> bool {
    let is = doc
        .opo_object(id)
        .is_some_and(|o| is_opening(&o.opo_type) && o.host.is_some());
    if is {
        doc.edit_opo(id, |o| {
            if let Some(host) = o.host.as_mut() {
                host.swing_flipped = !host.swing_flipped;
            }
        });
    }
    is
}

/// One slab's outline and the holes in it.
pub type Floor = (Vec<Point>, Vec<Vec<Point>>);

/// The outline and holes of a slab object, if `id` is one.
#[must_use]
pub fn floor_of(doc: &Document, id: u64) -> Option<Floor> {
    let object = doc.opo_object(id).filter(|o| o.opo_type == SLAB_TYPE)?;
    let outline = object.inputs.get(BOUNDARY)?.clone();
    let holes = (0..)
        .map_while(|n| object.inputs.get(&slabs::hole(n)).cloned())
        .collect();
    Some((outline, holes))
}

/// Sets a slab's outline and holes.
pub fn set_floor(doc: &mut Document, id: u64, (outline, holes): &Floor) {
    doc.edit_opo(id, |o| {
        o.inputs.retain(|key, _| !key.starts_with("hole "));
        o.inputs.insert(BOUNDARY.to_owned(), outline.clone());
        for (n, hole) in holes.iter().enumerate() {
            o.inputs.insert(slabs::hole(n), hole.clone());
        }
    });
}

fn line(points: &[Point]) -> LineString<f64> {
    LineString::new(points.iter().map(|p| Coord { x: p[0], y: p[1] }).collect())
}

fn polygon((outline, holes): &Floor) -> Polygon<f64> {
    Polygon::new(line(outline), holes.iter().map(|h| line(h)).collect())
}

fn points(ring: &LineString<f64>, z: f64) -> Vec<Point> {
    let mut out: Vec<Point> = ring.0.iter().map(|c| [c.x, c.y, z]).collect();
    if out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    out
}

fn floors(shape: &MultiPolygon<f64>, z: f64) -> Vec<Floor> {
    shape
        .0
        .iter()
        .filter(|p| p.unsigned_area() > 1e-9)
        .map(|p| {
            (
                points(p.exterior(), z),
                p.interiors().iter().map(|h| points(h, z)).collect(),
            )
        })
        .collect()
}

/// A slab with a closed boundary added to it (`vaSlabAdd`): the union, in plan, at the slab's
/// height. Several floors come back when the boundary does not touch the slab.
#[must_use]
pub fn add_boundary(slab: &Floor, boundary: &[Point]) -> Vec<Floor> {
    let z = slab.0.first().map_or(0.0, |p| p[2]);
    let boundary = Polygon::new(line(boundary), Vec::new());
    floors(&polygon(slab).union(&boundary), z)
}

/// A slab with a closed boundary taken out of it (`vaSlabSubtract`), projected straight down onto
/// it. A boundary inside the slab becomes a hole; one across its edge cuts it; one that splits it
/// gives several floors; one covering it all gives none.
#[must_use]
pub fn subtract_boundary(slab: &Floor, boundary: &[Point]) -> Vec<Floor> {
    let z = slab.0.first().map_or(0.0, |p| p[2]);
    let boundary = Polygon::new(line(boundary), Vec::new());
    floors(&polygon(slab).difference(&boundary), z)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, s: f64) -> Vec<Point> {
        vec![
            [x, y, 0.0],
            [x + s, y, 0.0],
            [x + s, y + s, 0.0],
            [x, y + s, 0.0],
        ]
    }

    #[test]
    fn adding_an_overlapping_square_makes_one_floor() {
        let slab = (square(0.0, 0.0, 4.0), Vec::new());
        let out = add_boundary(&slab, &square(3.0, 0.0, 4.0));
        assert_eq!(out.len(), 1);
        let area = Polygon::new(line(&out[0].0), vec![]).unsigned_area();
        assert!((area - 28.0).abs() < 1e-9);
    }

    #[test]
    fn subtracting_an_inner_square_makes_a_hole() {
        let slab = (square(0.0, 0.0, 10.0), Vec::new());
        let out = subtract_boundary(&slab, &square(2.0, 2.0, 2.0));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].1.len(), 1);
    }

    #[test]
    fn subtracting_a_strip_splits_the_slab() {
        let slab = (square(0.0, 0.0, 10.0), Vec::new());
        let strip = vec![
            [4.0, -1.0, 0.0],
            [6.0, -1.0, 0.0],
            [6.0, 11.0, 0.0],
            [4.0, 11.0, 0.0],
        ];
        assert_eq!(subtract_boundary(&slab, &strip).len(), 2);
    }

    #[test]
    fn subtracting_everything_leaves_nothing() {
        let slab = (square(1.0, 1.0, 2.0), Vec::new());
        assert!(subtract_boundary(&slab, &square(0.0, 0.0, 10.0)).is_empty());
    }
}
