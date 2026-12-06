//! The builder Curva's documents use for OPO objects (spec `docs/specs/opo-walls-and-doors.md`
//! §2, #988): what each wall and the doors in it look like, made with OPO and handed back as built
//! copies. The app sets it at start with `curva_document::opo::set_builder(builder::rebuild)`.
//!
//! A wall is built where it stands. A door is built in its own frame, the one
//! `curva_document::opo::host_frame` places it in: origin on the wall's path at the door's middle,
//! x along the wall, y to the path's left, mirrored there for hinge and swing. Doors alike share
//! one copy, kept under a key of what they are built from.
//!
//! So far the builder knows the built-in wall and door types; other types are left as they are.

use crate::doors::{DOOR_TYPE, DoorPlacement, PlacedDoor};
use crate::walls::{Detail, WALL_TYPE, WallError, WallSettings, build};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{Host, PATH, Rebuilt, host_frame};
use curva_document::{Document, Shape};
use curva_kernel::Point;
use std::collections::{BTreeSet, HashSet};

/// What the objects out of date, and the walls and doors they change, now look like. A wall that
/// cannot be built, or one of a type the builder does not know, keeps its copy.
#[must_use]
pub fn rebuild(doc: &Document, stale: &[u64]) -> Vec<Rebuilt> {
    let mut walls = BTreeSet::new();
    for &id in stale {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        match object.host {
            // A door changes its wall's opening, and the wall its door's lining.
            Some(host) => {
                walls.insert(host.wall);
            }
            None if object.opo_type == WALL_TYPE => {
                walls.insert(id);
            }
            None => {}
        }
    }
    let unit = doc.state().unit.millimetres();
    let mut out: Vec<Rebuilt> = walls
        .into_iter()
        .filter_map(|wall| rebuild_wall(doc, wall, unit, None).ok())
        .flatten()
        .collect();
    // A door's copy is made once: later doors of the same key, and doors whose copy the
    // document already keeps, take that one.
    let mut given = HashSet::new();
    for made in &mut out {
        if made.placement.is_none()
            && (!given.insert(made.key.clone()) || doc.built_copy(&made.key).is_some())
        {
            made.shapes = None;
        }
    }
    out
}

/// A wall near a point, for placing a door in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallPick {
    /// The wall, by id.
    pub wall: u64,
    /// How far along its path, from the first point, the point of the path nearest is.
    pub distance: f64,
    /// Whether the point is to the left of the path, looking along it.
    pub left: bool,
}

/// The wall whose path passes nearest `p` in plan, within `reach` (both in the model's unit).
#[must_use]
pub fn wall_near(doc: &Document, p: Point, reach: f64) -> Option<WallPick> {
    let mut best: Option<(f64, WallPick)> = None;
    for object in &doc.state().objects {
        let Ok(path) = wall_path(doc, object.id) else {
            continue;
        };
        let mut walked = 0.0;
        for pair in path.windows(2) {
            let d = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
            let length = d[0].hypot(d[1]);
            if length <= f64::EPSILON {
                continue;
            }
            let to = [p[0] - pair[0][0], p[1] - pair[0][1]];
            let t = ((to[0] * d[0] + to[1] * d[1]) / (length * length)).clamp(0.0, 1.0);
            let gap = (to[0] - d[0] * t).hypot(to[1] - d[1] * t);
            if gap <= reach && best.is_none_or(|(g, _)| gap < g) {
                let pick = WallPick {
                    wall: object.id,
                    distance: walked + t * length,
                    left: d[0] * to[1] - d[1] * to[0] > 0.0,
                };
                best = Some((gap, pick));
            }
            walked += length;
        }
    }
    best.map(|(_, pick)| pick)
}

/// What placing a door in a wall would look like, for a command's preview: the wall with the
/// door's opening cut, and the door, in the model's unit, where they stand.
///
/// # Errors
///
/// When the wall cannot be built or the door has no place on it.
pub fn door_preview(doc: &Document, wall: u64, door: Host) -> Result<Vec<Shape>, WallError> {
    let unit = doc.state().unit.millimetres();
    let path = wall_path(doc, wall)?;
    let frame =
        host_frame(&path, &door).ok_or_else(|| WallError(format!("no place on wall {wall}")))?;
    let mut shapes = Vec::new();
    for made in rebuild_wall(doc, wall, unit, Some(door))? {
        let placed = made.object == NEW_DOOR;
        for shape in made.shapes.into_iter().flatten() {
            shapes.push(match shape {
                Shape::Body(b) if placed => Shape::Body(b.transformed(frame).map_err(fail)?),
                Shape::Curve(c) if placed => Shape::Curve(c.mapped_affine(frame).map_err(fail)?),
                shape if made.object == wall => shape,
                _ => continue,
            });
        }
    }
    Ok(shapes)
}

/// The object id a door being placed, not yet in the document, goes by.
const NEW_DOOR: u64 = u64::MAX;

/// A wall object's path, in the model's unit.
fn wall_path(doc: &Document, id: u64) -> Result<Vec<Point>, WallError> {
    doc.opo_object(id)
        .filter(|o| o.opo_type == WALL_TYPE)
        .and_then(|o| o.inputs.get(PATH))
        .filter(|path| path.len() >= 2)
        .cloned()
        .ok_or_else(|| WallError(format!("{id} is no wall with a path")))
}

/// One wall and the doors in it, built; with `new_door` too, as [`NEW_DOOR`], when one is being
/// placed.
fn rebuild_wall(
    doc: &Document,
    id: u64,
    unit: f64,
    new_door: Option<Host>,
) -> Result<Vec<Rebuilt>, WallError> {
    let wall = doc
        .opo_object(id)
        .ok_or_else(|| WallError(format!("{id} is no wall")))?;
    let path: Vec<Point> = wall_path(doc, id)?
        .iter()
        .map(|p| p.map(|c| c * unit))
        .collect();
    let mut doors = Vec::new();
    let mut hosted = Vec::new();
    let in_wall = doc.hosted_by(id).into_iter().filter_map(|door| {
        let object = doc.opo_object(door).filter(|o| o.opo_type == DOOR_TYPE)?;
        Some((door, object.host?))
    });
    for (door, host) in in_wall.chain(new_door.map(|h| (NEW_DOOR, h))) {
        let Some((piece, at)) = piece_at(&path, host.distance * unit) else {
            continue;
        };
        doors.push(DoorPlacement {
            wall: piece,
            at,
            hinge_flipped: host.hinge_flipped,
            swing_flipped: host.swing_flipped,
        });
        hosted.push(door);
    }
    let settings = WallSettings::from_values(&wall.values);
    let built = build(&[path], &doors, &settings, Detail::Medium)?;
    let to_model = scaled(1.0 / unit, 0.0);
    let mut shapes = Vec::new();
    for body in built.solids {
        shapes.push(Shape::Body(body.transformed(to_model).map_err(fail)?));
    }
    let mut out = vec![Rebuilt {
        object: id,
        key: format!("wall {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
    }];
    for ((door, placement), placed) in hosted.into_iter().zip(&doors).zip(&built.placed) {
        out.push(door_copy(door, placement.swing_flipped, placed, unit)?);
    }
    Ok(out)
}

/// A door's copy in the frame the document places it in. That frame mirrors a door opening the
/// other way about the wall's path, but a door turns about the middle of its own depth, which
/// lies `depth` off the path when the wall is not drawn on its centre line: so the copy is moved
/// across by `depth`, the other way for a door opening the other way, and the two land the same.
fn door_copy(
    door: u64,
    swing_flipped: bool,
    placed: &PlacedDoor,
    unit: f64,
) -> Result<Rebuilt, WallError> {
    let across = if swing_flipped {
        -placed.depth
    } else {
        placed.depth
    };
    // Micrometres are as fine as door copies are told apart (doors::door_copy).
    let across_um = (across * 1000.0).round() + 0.0;
    let key = format!("door {:016x} {across_um} {unit}", placed.copy.key);
    let m = scaled(1.0 / unit, across);
    let mut shapes = Vec::new();
    for body in &placed.copy.solids {
        shapes.push(Shape::Body(body.transformed(m).map_err(fail)?));
    }
    for curve in &placed.copy.symbols {
        shapes.push(Shape::Curve(curve.mapped_affine(m).map_err(fail)?));
    }
    Ok(Rebuilt {
        object: door,
        key,
        shapes: Some(shapes),
        placement: None,
    })
}

/// Millimetres to the model's unit by `k`, after moving `across` millimetres along y.
fn scaled(k: f64, across: f64) -> [[f64; 4]; 4] {
    [
        [k, 0.0, 0.0, 0.0],
        [0.0, k, 0.0, 0.0],
        [0.0, 0.0, k, 0.0],
        [0.0, across * k, 0.0, 1.0],
    ]
}

fn fail(e: impl std::fmt::Display) -> WallError {
    WallError(e.to_string())
}

/// Which straight piece of a path a distance along it falls on, counted as `walls::build` counts
/// them, and how far along that piece, in millimetres. Kept within the path, as the document
/// keeps a door within its wall.
fn piece_at(path: &[Point], distance: f64) -> Option<(usize, f64)> {
    let lengths: Vec<f64> = path
        .windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .collect();
    // Pieces under a millimetre are no walls (walls::pieces).
    let last = lengths.iter().rposition(|l| *l >= 1.0)?;
    let mut left = distance.max(0.0);
    for (i, length) in lengths.iter().enumerate() {
        if *length < 1.0 {
            continue;
        }
        if left <= *length || i == last {
            return Some((i, left.min(*length)));
        }
        left -= length;
    }
    None
}

#[cfg(test)]
#[path = "builder_tests.rs"]
mod tests;
