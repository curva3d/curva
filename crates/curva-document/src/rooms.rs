//! The walls on a level as plan footprints, read from the wall objects: each wall's path segment
//! with the thickness its layers give. Finding the rooms they make is in `room_finding`.

use crate::Document;
use crate::Shape;
use crate::opo::{OpoObject, PATH};
use crate::wall_faces::{front_offset, total_thickness_mm};
use curva_kernel::{Curve, Point};
use std::hash::{Hash, Hasher};

/// The thickness a wall is taken to have when its object keeps no layers, in millimetres.
const DEFAULT_THICKNESS_MM: f64 = 200.0;

/// A wall's footprint in plan: the path's segment, with the wall reaching `left` to its left and
/// `right` to its right, in the model's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallLine {
    /// The segment's start.
    pub start: Point,
    /// The segment's end.
    pub end: Point,
    /// How far the wall reaches to the left of the segment.
    pub left: f64,
    /// How far the wall reaches to the right of the segment.
    pub right: f64,
}

/// The walls on a level, as footprints: each segment of each wall's path, with the thickness its
/// layers give and the side of the path the wall lies on, from its location line. `None` is the
/// level of walls that are on no level.
#[must_use]
pub fn level_walls(doc: &Document, level: Option<u64>) -> Vec<WallLine> {
    let per_unit = doc.state().unit.millimetres();
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(x) if x.level.as_ref().map(|l| l.id) == level => Some(x),
            _ => None,
        })
        .flat_map(|x| wall_lines(x, per_unit))
        .collect()
}

/// The footprints of one wall object: none unless it has a path.
pub(crate) fn wall_lines(object: &OpoObject, per_unit: f64) -> Vec<WallLine> {
    let Some(path) = object.inputs.get(PATH) else {
        return Vec::new();
    };
    // The faces are the ones the IFC export gives the same wall (`wall_faces`). The path is OPO's
    // path as built, so a flipped wall's is already reversed. A line with no place for its face
    // is taken as the wall's centre.
    let total = total_thickness_mm(&object.values)
        .filter(|t| *t > 0.0)
        .unwrap_or(DEFAULT_THICKNESS_MM);
    let front = front_offset(&object.values, total).unwrap_or(total / 2.0);
    let (left, right) = (front / per_unit, (total - front) / per_unit);
    path.windows(2)
        .map(|pair| WallLine {
            start: pair[0],
            end: pair[1],
            left,
            right,
        })
        .collect()
}

/// A number that changes when any wall on the level changes, so that a room is found again only
/// then.
#[must_use]
pub fn level_signature(walls: &[WallLine]) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for wall in walls {
        for p in [wall.start, wall.end] {
            for c in p {
                c.to_bits().hash(&mut hash);
            }
        }
        wall.left.to_bits().hash(&mut hash);
        wall.right.to_bits().hash(&mut hash);
    }
    hash.finish()
}


/// The user text that makes an object close off rooms, as `SpatialElementSet` sets it.
pub const SPATIAL_KEY: &str = ".curva.va.spatial";

/// The curves set to close off rooms on `level` (`SpatialElementSet`). A curve is on the level
/// whose height its first point is at or above, and below the next level's. None without a level.
#[must_use]
pub fn spatial_curves(doc: &Document, level: Option<u64>) -> Vec<Curve> {
    let state = doc.state();
    let Some(floor) = level.and_then(|id| state.levels.get(id)) else {
        return Vec::new();
    };
    let ceiling = state.levels.above(floor.id).map(|above| above.elevation);
    state
        .objects
        .iter()
        .filter(|o| o.user_text.contains_key(SPATIAL_KEY))
        .filter_map(|o| o.curve())
        .filter(|curve| {
            let height = curve
                .sample()
                .ok()
                .and_then(|points| points.first().map(|p| p[2]));
            height.is_some_and(|z| z >= floor.elevation && ceiling.is_none_or(|c| z < c))
        })
        .cloned()
        .collect()
}
