//! Room spaces: a space made in a room the walls close keeps the point it was made at and the level
//! it is on, as text on its label, so that it finds its room again when the walls change (spec
//! `visualarq-documentation.md` §2). A room space follows its walls until it is edited by hand.

use crate::Document;
use crate::Shape;
use crate::annotation::Annotation;
use crate::outline_join::inside_ring;
use crate::room_finding::{Room, room_at};
use crate::rooms::{level_signature, level_walls};
use crate::spaces::{HOLE_KEY, LABEL_OFFSET_KEY, OUTLINE_KEY, hole_key};
use curva_kernel::{Curve, Point};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// The point a room space was made at, as `x y z` in the model's units.
pub const ROOM_KEY: &str = ".curva.va.space.room";

/// The level the room is on, by id; empty for walls on no level.
pub const ROOM_LEVEL_KEY: &str = ".curva.va.space.room.level";

/// Present while the walls do not close the room.
pub const ROOM_OPEN_KEY: &str = ".curva.va.space.room.open";

/// Present once its outline was edited by hand: it then stops following the walls until it is
/// told to follow them again.
pub const ROOM_MANUAL_KEY: &str = ".curva.va.space.room.manual";

/// The stamp of the outline as the room last wrote it. An outline whose stamp is not this was
/// edited by hand.
pub const ROOM_STAMP_KEY: &str = ".curva.va.space.room.stamp";

/// A stamp of an outline's points, which changes when any point does.
#[must_use]
pub fn outline_stamp(points: &[Point]) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for p in points {
        for c in p {
            c.to_bits().hash(&mut hash);
        }
    }
    hash.finish()
}

/// A room space, as the document keeps it.
struct RoomSpace {
    label: u64,
    outline: u64,
    point: Point,
    level: Option<u64>,
}

/// The room point a room label keeps, as grip 1 of the label; none for other objects.
#[must_use]
pub fn room_point_of(object: &crate::Object) -> Option<Point> {
    object.user_text.get(ROOM_KEY).and_then(|t| point_of(t))
}

/// The stored text of a point.
#[must_use]
pub fn point_text(p: Point) -> String {
    format!("{} {} {}", p[0], p[1], p[2])
}

/// The point a stored text names, if it names one.
#[must_use]
pub fn point_of(text: &str) -> Option<Point> {
    let numbers = text
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<Vec<f64>, _>>()
        .ok()?;
    match numbers.as_slice() {
        [x, y, z] => Some([*x, *y, *z]),
        _ => None,
    }
}

/// The stored text of a level: its id, or nothing for no level.
#[must_use]
pub fn level_text(level: Option<u64>) -> String {
    level.map_or_else(String::new, |id| id.to_string())
}

/// The level a stored text names: `Some(None)` for no level, `None` when it names none.
fn level_of(text: &str) -> Option<Option<u64>> {
    if text.is_empty() {
        return Some(None);
    }
    text.parse().ok().map(Some)
}

impl Document {
    /// The room spaces: those with a point, a level and an outline.
    fn room_spaces(&self) -> Vec<RoomSpace> {
        self.state
            .objects
            .iter()
            .filter_map(|o| {
                let point = point_of(o.user_text.get(ROOM_KEY)?)?;
                let outline = o.user_text.get(OUTLINE_KEY)?.parse().ok()?;
                // An empty level is not stored, so a room made where there are no levels has none.
                let level = level_of(o.user_text.get(ROOM_LEVEL_KEY).map_or("", String::as_str))?;
                Some(RoomSpace {
                    label: o.id,
                    outline,
                    point,
                    level,
                })
            })
            .collect()
    }

    /// Finds the outline of each room space again, but only when the walls on its level changed
    /// since it was last found. A room the walls no longer close keeps its last outline and is
    /// marked open. The labels follow in the refresh of spaces.
    pub(crate) fn refresh_rooms(&mut self) {
        for space in self.room_spaces() {
            if self.room_is_manual(space.label) {
                continue;
            }
            if self.outline_was_edited(&space) {
                self.set_flag(space.label, ROOM_MANUAL_KEY, true);
                continue;
            }
            let walls = level_walls(self, space.level);
            let signature = level_signature(&walls);
            if self.room_signatures.get(&space.label) == Some(&signature) {
                continue;
            }
            self.room_signatures.insert(space.label, signature);
            match room_at(&walls, &[], space.point) {
                Some(Room::Closed { outline, holes }) => {
                    if let Ok(curve) = Curve::polyline(outline, true) {
                        self.set_shape_of(space.outline, Shape::Curve(curve));
                    }
                    self.set_holes(space.label, space.outline, &holes);
                    if let Some(stamp) = self.curve_stamp(space.outline) {
                        self.set_text(space.label, ROOM_STAMP_KEY, stamp.to_string());
                    }
                    self.set_flag(space.label, ROOM_OPEN_KEY, false);
                }
                Some(Room::Open { .. }) | None => self.set_flag(space.label, ROOM_OPEN_KEY, true),
            }
        }
    }

    /// The holes a room space keeps, as (number, curve id), in number order.
    fn linked_holes(&self, label: u64) -> Vec<(usize, u64)> {
        let prefix = format!("{HOLE_KEY}.");
        let Some(object) = self.state.objects.iter().find(|o| o.id == label) else {
            return Vec::new();
        };
        let mut linked: Vec<(usize, u64)> = object
            .user_text
            .iter()
            .filter_map(|(key, value)| {
                let index = key.strip_prefix(prefix.as_str())?.parse::<usize>().ok()?;
                Some((index, value.parse::<u64>().ok()?))
            })
            .collect();
        linked.sort_unstable();
        linked
    }

    /// Writes a room space's holes: each one's curve is kept in step with the room, a new hole gets
    /// a curve of its own on the outline's layer, and a hole the room no longer has loses its curve
    /// and its link.
    fn set_holes(&mut self, label: u64, outline: u64, holes: &[Vec<Point>]) {
        let Some(layer) = self
            .state
            .objects
            .iter()
            .find(|o| o.id == outline)
            .map(|o| o.layer)
        else {
            return;
        };
        let linked = self.linked_holes(label);
        for (index, hole) in holes.iter().enumerate() {
            let Ok(curve) = Curve::polyline(hole.clone(), true) else {
                continue;
            };
            match linked.iter().find(|(number, _)| *number == index) {
                Some(&(_, id)) => self.set_shape_of(id, Shape::Curve(curve)),
                None => {
                    let id = self.add_shape_on(Shape::Curve(curve), Some(layer));
                    self.set_text(label, &hole_key(index), id.to_string());
                }
            }
        }
        for (index, id) in linked
            .into_iter()
            .filter(|(index, _)| *index >= holes.len())
        {
            self.remove(&[id]);
            self.remove_text(label, &hole_key(index));
        }
    }

    /// Takes one key out of an object's text, if it has it.
    fn remove_text(&mut self, id: u64, key: &str) {
        if let Some(index) = self.state.objects.iter().position(|o| o.id == id) {
            Arc::make_mut(&mut self.state.objects[index])
                .user_text
                .remove(key);
        }
    }

    /// Whether a room space's outline is no longer the one the room wrote.
    fn outline_was_edited(&self, space: &RoomSpace) -> bool {
        let stamp = self
            .state
            .objects
            .iter()
            .find(|o| o.id == space.label)
            .and_then(|o| o.user_text.get(ROOM_STAMP_KEY))
            .and_then(|text| text.parse::<u64>().ok());
        match (stamp, self.curve_stamp(space.outline)) {
            (Some(written), Some(now)) => written != now,
            _ => false,
        }
    }

    /// The stamp of an outline curve's points, if it is a curve.
    fn curve_stamp(&self, id: u64) -> Option<u64> {
        let points = self
            .state
            .objects
            .iter()
            .find(|o| o.id == id)?
            .shape
            .curve()?
            .sample()
            .ok()?;
        Some(outline_stamp(&points))
    }

    /// Whether a room space was edited by hand, so that it does not follow its walls.
    #[must_use]
    pub fn room_is_manual(&self, label: u64) -> bool {
        self.state
            .objects
            .iter()
            .any(|o| o.id == label && o.user_text.contains_key(ROOM_MANUAL_KEY))
    }

    /// Replaces the shape of the object `id`, if there is one.
    fn set_shape_of(&mut self, id: u64, shape: Shape) {
        if let Some(index) = self.state.objects.iter().position(|o| o.id == id) {
            Arc::make_mut(&mut self.state.objects[index]).shape = shape;
        }
    }

    /// Sets or clears a flag of a room space's label, writing only a change.
    pub(crate) fn set_flag(&mut self, label: u64, key: &str, on: bool) {
        let Some(index) = self.state.objects.iter().position(|o| o.id == label) else {
            return;
        };
        if self.state.objects[index].user_text.contains_key(key) == on {
            return;
        }
        let object = Arc::make_mut(&mut self.state.objects[index]);
        if on {
            object.user_text.insert(key.to_owned(), "1".to_owned());
        } else {
            object.user_text.remove(key);
        }
    }

    /// Sets a text of a room space's label, or clears it when the text is empty.
    fn set_text(&mut self, label: u64, key: &str, text: String) {
        let Some(index) = self.state.objects.iter().position(|o| o.id == label) else {
            return;
        };
        let object = Arc::make_mut(&mut self.state.objects[index]);
        if text.is_empty() {
            object.user_text.remove(key);
        } else {
            object.user_text.insert(key.to_owned(), text);
        }
    }
}

impl Document {
    /// Keeps a room's label at the room's centre when an edit took the room from round it: a label that was
    /// outside the room before, on purpose, stays where it is.
    pub(crate) fn keep_label_after_edit(&mut self, label: u64, old: &[Point], new: &[Point]) {
        let Some(object) = self.state.objects.iter().find(|o| o.id == label) else {
            return;
        };
        let Some(origin) = label_origin(object) else {
            return;
        };
        if plan_inside(old, origin) {
            self.keep_label_in_room(label, new);
        }
    }

    /// Keeps a label that a room edit left outside its new room at the room's centre, so it goes with the space.
    /// A label a person placed inside the new room stays where it is.
    fn keep_label_in_room(&mut self, label: u64, outline: &[Point]) {
        let Some(index) = self.state.objects.iter().position(|o| o.id == label) else {
            return;
        };
        let Some(origin) = label_origin(&self.state.objects[index]) else {
            return;
        };
        if plan_inside(outline, origin) {
            return;
        }
        let object = Arc::make_mut(&mut self.state.objects[index]);
        object
            .user_text
            .insert(LABEL_OFFSET_KEY.to_owned(), point_text([0.0, 0.0, 0.0]));
        self.refresh_history();
    }
}

/// Where a space's label is written, if it is a text.
fn label_origin(object: &crate::Object) -> Option<Point> {
    match &object.shape {
        Shape::Annotation(Annotation::Text(text)) => Some(text.origin),
        _ => None,
    }
}

/// Whether a point lies inside a closed outline, in plan.
fn plan_inside(outline: &[Point], at: Point) -> bool {
    let ring: Vec<[f64; 2]> = outline.iter().map(|p| [p[0], p[1]]).collect();
    inside_ring([at[0], at[1]], &ring)
}
