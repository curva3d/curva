//! Spaces that find their walls. A space made at a point in a room keeps the point and its level,
//! and its outline is found again from the walls on that level when they change. While the walls
//! do not close the room, the space keeps its last outline and is marked open.

use crate::Document;
use crate::Shape;
use crate::rooms::{Room, level_signature, level_walls, room_at};
use crate::spaces::OUTLINE_KEY;
use curva_kernel::{Curve, Point};
use std::sync::Arc;

/// The point a room space was made at, as `x y z` in the model's units.
pub const ROOM_KEY: &str = ".curva.va.space.room";

/// The level the room is on, by id; empty for walls on no level.
pub const ROOM_LEVEL_KEY: &str = ".curva.va.space.room.level";

/// Present while the walls do not close the room.
pub const ROOM_OPEN_KEY: &str = ".curva.va.space.room.open";

/// A room space, as the document keeps it.
struct RoomSpace {
    label: u64,
    outline: u64,
    point: Point,
    level: Option<u64>,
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
                let level = level_of(o.user_text.get(ROOM_LEVEL_KEY)?)?;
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
            let walls = level_walls(self, space.level);
            let signature = level_signature(&walls);
            if self.room_signatures.get(&space.label) == Some(&signature) {
                continue;
            }
            self.room_signatures.insert(space.label, signature);
            match room_at(&walls, &[], space.point) {
                Some(Room::Closed { outline, .. }) => {
                    if let Ok(curve) = Curve::polyline(outline, true) {
                        self.set_shape_of(space.outline, Shape::Curve(curve));
                    }
                    self.mark_open(space.label, false);
                }
                Some(Room::Open { .. }) | None => self.mark_open(space.label, true),
            }
        }
    }

    /// Scales the points of the room spaces with the model, when its unit changes with scaling.
    pub(crate) fn scale_rooms(&mut self, factor: f64) {
        for index in 0..self.state.objects.len() {
            let Some(point) = self.state.objects[index]
                .user_text
                .get(ROOM_KEY)
                .and_then(|text| point_of(text))
            else {
                continue;
            };
            let object = Arc::make_mut(&mut self.state.objects[index]);
            object
                .user_text
                .insert(ROOM_KEY.to_owned(), point_text(point.map(|c| c * factor)));
        }
    }

    /// Replaces the shape of the object `id`, if there is one.
    fn set_shape_of(&mut self, id: u64, shape: Shape) {
        if let Some(index) = self.state.objects.iter().position(|o| o.id == id) {
            Arc::make_mut(&mut self.state.objects[index]).shape = shape;
        }
    }

    /// Marks a room space open, or closed again, writing only a change.
    fn mark_open(&mut self, label: u64, open: bool) {
        let Some(index) = self.state.objects.iter().position(|o| o.id == label) else {
            return;
        };
        if self.state.objects[index]
            .user_text
            .contains_key(ROOM_OPEN_KEY)
            == open
        {
            return;
        }
        let object = Arc::make_mut(&mut self.state.objects[index]);
        if open {
            object
                .user_text
                .insert(ROOM_OPEN_KEY.to_owned(), "1".to_owned());
        } else {
            object.user_text.remove(ROOM_OPEN_KEY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{level_of, level_text, point_of, point_text};

    #[test]
    fn a_point_and_a_level_are_kept_as_text_and_read_back() {
        let p = [1234.5, -6.25, 0.0];
        assert_eq!(point_of(&point_text(p)), Some(p));
        assert_eq!(level_of(&level_text(Some(7))), Some(Some(7)));
        assert_eq!(level_of(&level_text(None)), Some(None));
    }

    #[test]
    fn text_that_is_no_point_is_no_point() {
        assert_eq!(point_of("1 2"), None);
        assert_eq!(point_of("a b c"), None);
    }
}
