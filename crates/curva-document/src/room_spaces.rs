//! Spaces that find their walls. A space made at a point in a room keeps the point and its level,
//! and its outline is found again from the walls on that level when they change. While the walls
//! do not close the room, the space keeps its last outline and is marked open.

use crate::Document;
use crate::Shape;
use crate::annotation::Annotation;
use crate::outline_join::inside_ring;
use crate::rooms::{Room, level_signature, level_walls, room_at};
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

    /// Makes a room space that was edited by hand follow its walls again, as one undo step. False
    /// when it was not edited by hand.
    pub fn follow_room_walls(&mut self, label: u64) -> bool {
        if !self.room_is_manual(label) {
            return false;
        }
        let before = self.state.clone();
        self.set_flag(label, ROOM_MANUAL_KEY, false);
        self.set_text(label, ROOM_STAMP_KEY, String::new());
        self.room_signatures.remove(&label);
        self.refresh_history();
        self.record_change(before);
        true
    }

    /// Moves the room points picked on room labels (grip 1 of a label) through `change`. A room
    /// point moved into a closed room on its level moves the space there: its outline follows the
    /// room, and it stops being hand-made. A point in no closed room is refused quietly, and the
    /// space stays where it was. Returns how many room points moved.
    pub fn move_room_points(
        &mut self,
        grips: &[(u64, usize)],
        change: impl Fn(Point) -> Point,
    ) -> usize {
        let mut moved = 0;
        let mut placed = Vec::new();
        for &(label, index) in grips {
            if index != 1 {
                continue;
            }
            let Some(object) = self.state.objects.iter().find(|o| o.id == label) else {
                continue;
            };
            let Some(from) = room_point_of(object) else {
                continue;
            };
            let to = change(from);
            let Some(outline) = self.closed_room_outline(label, to) else {
                continue;
            };
            let index = self
                .state
                .objects
                .iter()
                .position(|o| o.id == label)
                .unwrap_or(0);
            let object = Arc::make_mut(&mut self.state.objects[index]);
            object.user_text.insert(ROOM_KEY.to_owned(), point_text(to));
            object.user_text.remove(ROOM_MANUAL_KEY);
            object.user_text.remove(ROOM_STAMP_KEY);
            self.room_signatures.remove(&label);
            moved += 1;
            placed.push((label, outline));
        }
        if moved > 0 {
            self.refresh_history();
        }
        for (label, outline) in &placed {
            self.keep_label_in_room(*label, outline);
        }
        moved
    }

    /// The outline of the closed room on the label's level that holds `at`, if there is one.
    pub fn closed_room_outline(&self, label: u64, at: Point) -> Option<Vec<Point>> {
        let object = self.state.objects.iter().find(|o| o.id == label)?;
        let level = object
            .user_text
            .get(ROOM_LEVEL_KEY)
            .and_then(|t| level_of(t))
            .flatten();
        let walls = level_walls(self, level);
        match room_at(&walls, &[], at) {
            Some(Room::Closed { outline, .. }) => Some(outline),
            _ => None,
        }
    }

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

    /// Keeps a label that a room move left outside its new room at the room's centre, so it goes
    /// with the space. A label a person placed inside the new room stays where it is.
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

    /// After copies are made: a copied space is a space of its own. Its label keeps what the
    /// original's label had, with its own copy of the outline, linked to it. A room space's point
    /// moves with the copy; if the new place is a closed room the copy follows it, and if not, its
    /// outline is kept as a hand-made one. `old` and `new` pair each original with its copy.
    pub(crate) fn remap_spaces(
        &mut self,
        old: &[u64],
        new: &[u64],
        move_shape: &dyn Fn(&Shape) -> Shape,
        move_point: &dyn Fn(Point) -> Point,
    ) {
        for (&source, &copy) in old.iter().zip(new) {
            let Some(label) = self.state.objects.iter().find(|o| o.id == source) else {
                continue;
            };
            let text = label.user_text.clone();
            // A room edited by hand stays so when copied: its copy would otherwise follow the walls at the next refresh.
            let was_manual = text.contains_key(ROOM_MANUAL_KEY);
            let Some(outline_id) = text.get(OUTLINE_KEY).and_then(|t| t.parse::<u64>().ok()) else {
                continue;
            };
            let Some((outline_shape, outline_layer)) = self
                .state
                .objects
                .iter()
                .find(|o| o.id == outline_id)
                .map(|o| (o.shape.clone(), o.layer))
            else {
                continue;
            };
            let outline_copy = match old.iter().position(|&o| o == outline_id) {
                Some(at) => new[at],
                None => self.add_shape_on(move_shape(&outline_shape), Some(outline_layer)),
            };
            // The holes go with the room: each is copied, or is the copy of its hole when that is copied too.
            let mut copied_holes = Vec::new();
            for (index, hole_id) in self.linked_holes(source) {
                let copy_of = match old.iter().position(|&o| o == hole_id) {
                    Some(at) => new[at],
                    None => {
                        let found = self
                            .state
                            .objects
                            .iter()
                            .find(|o| o.id == hole_id)
                            .map(|o| (o.shape.clone(), o.layer));
                        match found {
                            Some((shape, layer)) => {
                                self.add_shape_on(move_shape(&shape), Some(layer))
                            }
                            None => continue,
                        }
                    }
                };
                copied_holes.push((index, copy_of));
            }
            let mut copied = text;
            copied.retain(|key, _| !key.starts_with(&format!("{HOLE_KEY}.")));
            for (index, copy_of) in copied_holes {
                copied.insert(hole_key(index), copy_of.to_string());
            }
            copied.insert(OUTLINE_KEY.to_owned(), outline_copy.to_string());
            for key in [ROOM_STAMP_KEY, ROOM_MANUAL_KEY, ROOM_OPEN_KEY] {
                copied.remove(key);
            }
            if was_manual {
                copied.insert(ROOM_MANUAL_KEY.to_owned(), "1".to_owned());
            }
            let point = copied.get(ROOM_KEY).and_then(|t| point_of(t));
            if let Some(point) = point {
                let moved = move_point(point);
                copied.insert(ROOM_KEY.to_owned(), point_text(moved));
                let level = copied
                    .get(ROOM_LEVEL_KEY)
                    .and_then(|t| level_of(t))
                    .flatten();
                let walls = level_walls(self, level);
                if !matches!(room_at(&walls, &[], moved), Some(Room::Closed { .. })) {
                    copied.insert(ROOM_MANUAL_KEY.to_owned(), "1".to_owned());
                }
            }
            if let Some(object) = self.state.objects.iter_mut().find(|o| o.id == copy) {
                Arc::make_mut(object).user_text = copied;
            }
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

#[cfg(test)]
mod copy_tests {
    use super::*;
    use crate::annotation::{Text, TextAlign};
    use crate::opo::{OpoObject, PATH};

    /// One wall of a box, 200 mm thick with its finish on the right, from `from` to `to`.
    fn wall(doc: &mut Document, from: [f64; 2], to: [f64; 2]) {
        let mut object = OpoObject::new("IfcWall")
            .with_input(PATH, vec![[from[0], from[1], 0.0], [to[0], to[1], 0.0]]);
        object
            .values
            .insert("location_line".into(), serde_json::json!("finish_right"));
        object.values.insert(
            "layers".into(),
            serde_json::json!([
                {"thickness": 0.02},
                {"thickness": 0.2, "core": true},
                {"thickness": 0.03}
            ]),
        );
        doc.add_opo(object);
    }

    #[test]
    fn a_hand_edited_room_copied_keeps_its_outline_and_does_not_follow_the_walls() {
        // The walls close a 6 by 4 metre room in millimetres; the room was then cut by hand to 2 by 2 metres
        // (4 square metres), and its copy, made at a point inside the walls, must keep that shape.
        let mut doc = Document::default();
        let corners = [[0.0, 0.0], [6000.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]];
        for i in 0..4 {
            wall(&mut doc, corners[i], corners[(i + 1) % 4]);
        }
        let hand = vec![
            [1000.0, 1000.0, 0.0],
            [3000.0, 1000.0, 0.0],
            [3000.0, 3000.0, 0.0],
            [1000.0, 3000.0, 0.0],
        ];
        let outline = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(hand, true).expect("a closed rectangle"),
        ));
        let style = doc.current_annotation_style();
        let text = Shape::Annotation(Annotation::Text(Text {
            content: "Room".to_owned(),
            origin: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 0.25,
            font: None,
            align: TextAlign::Left,
            style,
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
        }));
        let label = doc.add_shape(text.clone());
        doc.set_user_text(&[label], OUTLINE_KEY, &outline.to_string());
        doc.set_user_text(&[label], ROOM_KEY, &point_text([3000.0, 2000.0, 0.0]));
        doc.set_user_text(&[label], ROOM_LEVEL_KEY, &level_text(None));
        doc.set_user_text(&[label], ROOM_MANUAL_KEY, "1");
        let copy_label = doc.add_shape(text);
        doc.remap_spaces(
            &[label],
            &[copy_label],
            &|s: &Shape| s.clone(),
            &|p: Point| p,
        );
        doc.refresh_history();
        let copy_area = doc.room_area(copy_label).expect("the copy has an outline");
        assert!((copy_area - 4e6).abs() < 1e-3, "{copy_area}");
        assert!(doc.room_is_manual(copy_label));
    }
}
