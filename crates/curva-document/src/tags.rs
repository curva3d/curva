//! Tags: a text beside an object whose words are a field of that object, and which follows the
//! object when it moves or changes (spec `visualarq-documentation.md` §1, §2: `Tag`). A tag keeps
//! its reference to its object as user text on the text's own object, so it is saved, undone and
//! redone with the document, and nothing new is stored in the file.

use crate::annotation::{Annotation, Text, TextAlign};
use crate::{Document, Shape};
use curva_kernel::Point;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The user text key a tag keeps the id of the object it tags under.
pub const SOURCE_KEY: &str = ".curva.va.tag.source";
/// The user text key a tag keeps the field it shows under: `type` or `parameter`.
pub const FIELD_KEY: &str = ".curva.va.tag.field";
/// The user text key a tag keeps the name of the object value it shows under, when it shows one.
pub const PARAMETER_KEY: &str = ".curva.va.tag.parameter";

/// The user text key a tag keeps its line under: 0 for the first tag of its object, counted down.
pub const LINE_KEY: &str = ".curva.va.tag.line";
/// The keys a room carries, as the Space command writes them.
const ROOM_KEY: &str = ".curva.va.space.room";
const ROOM_NAME_KEY: &str = ".curva.va.space.name";
const ROOM_OUTLINE_KEY: &str = ".curva.va.space.outline";
const ROOM_HEIGHT_KEY: &str = ".curva.va.space.height";
/// The user text key an object's number is kept under: the same key the tables and rooms read.
pub use crate::schedule::NUMBER_KEY;
const ROOM_NUMBER_KEY: &str = NUMBER_KEY;
/// How far apart a tag's lines are, as a multiple of the text height.
const LINE_GAP: f64 = 1.3;

/// The words a tag shows when its object is gone.
pub const NO_OBJECT: &str = "No object";

/// What a tag shows of its object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagField {
    /// The object's kind: its OPO type, or `Curve` for a curve.
    Type,
    /// One of its OPO values, by name; nothing when it has no such value.
    Parameter(String),
    /// Its number, the one the tables read too; nothing when it has none yet.
    Number,
}

impl TagField {
    /// The user text a tag of this field of `source` is kept with.
    #[must_use]
    pub fn user_text(&self, source: u64) -> Vec<(String, String)> {
        let (field, parameter) = match self {
            TagField::Type => ("type", String::new()),
            TagField::Parameter(name) => ("parameter", name.clone()),
            TagField::Number => ("number", String::new()),
        };
        vec![
            (SOURCE_KEY.to_owned(), source.to_string()),
            (FIELD_KEY.to_owned(), field.to_owned()),
            (PARAMETER_KEY.to_owned(), parameter),
        ]
    }

    /// The object and field a tag's user text names, if it is a tag.
    fn read(user_text: &BTreeMap<String, String>) -> Option<(u64, TagField)> {
        let source = user_text.get(SOURCE_KEY)?.parse().ok()?;
        let field = match user_text.get(FIELD_KEY).map(String::as_str) {
            Some("parameter") => {
                TagField::Parameter(user_text.get(PARAMETER_KEY).cloned().unwrap_or_default())
            }
            Some("number") => TagField::Number,
            _ => TagField::Type,
        };
        Some((source, field))
    }
}

/// The box round a set of boxes, as one.
fn union(boxes: impl Iterator<Item = (Point, Point)>) -> Option<(Point, Point)> {
    boxes.reduce(|(lo, hi), (a, b)| {
        (
            std::array::from_fn(|k| lo[k].min(a[k])),
            std::array::from_fn(|k| hi[k].max(b[k])),
        )
    })
}

/// A value of an OPO object as the words a tag shows.
fn value_words(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

impl Document {
    /// The box an object is drawn in: an OPO object's built copy, else its own shape.
    pub(crate) fn tagged_bounds(&self, id: u64) -> Option<(Point, Point)> {
        tagged_bounds_in(&self.state, id)
    }

    /// The words a tag of `field` shows of object `source`: `No object` once there is none.
    #[must_use]
    pub fn tag_words(&self, source: u64, field: &TagField) -> String {
        let Some(object) = self.state.objects.iter().find(|o| o.id == source) else {
            return NO_OBJECT.to_owned();
        };
        if let (true, TagField::Parameter(name)) = (object.user_text.contains_key(ROOM_KEY), field)
        {
            return self.room_words(object, name);
        }
        match (&object.shape, field) {
            (Shape::Opo(opo), TagField::Type) => opo.opo_type.clone(),
            (Shape::Opo(opo), TagField::Parameter(name)) => {
                opo.values.get(name).map(value_words).unwrap_or_default()
            }
            (Shape::Curve(_), TagField::Type) => "Curve".to_owned(),
            (_, TagField::Number) => object.user_text.get(NUMBER_KEY).cloned().unwrap_or_default(),
            (_, TagField::Type) => "Object".to_owned(),
            _ => String::new(),
        }
    }

    /// The words of a room's tag: its name, number, height in metres, or area in square metres.
    fn room_words(&self, room: &crate::Object, name: &str) -> String {
        let metres = self.state.unit.millimetres() / 1000.0;
        match name {
            "Name" => room
                .user_text
                .get(ROOM_NAME_KEY)
                .cloned()
                .unwrap_or_default(),
            "Number" => room
                .user_text
                .get(ROOM_NUMBER_KEY)
                .cloned()
                .unwrap_or_default(),
            "Height" => room
                .user_text
                .get(ROOM_HEIGHT_KEY)
                .and_then(|units| units.parse::<f64>().ok())
                .map_or_else(String::new, |units| format!("{:.2} m", units * metres)),
            "Area" => self
                .room_area(room)
                .map_or_else(String::new, |m2| format!("{:.2} m²", m2 * metres * metres)),
            _ => String::new(),
        }
    }

    /// A room's area in the document's units squared: its outline's, sampled and summed.
    fn room_area(&self, room: &crate::Object) -> Option<f64> {
        let id: u64 = room.user_text.get(ROOM_OUTLINE_KEY)?.parse().ok()?;
        let outline = self.state.objects.iter().find(|o| o.id == id)?;
        let Shape::Curve(curve) = &outline.shape else {
            return None;
        };
        let points = curve.sample().ok()?;
        let twice: f64 = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
            .sum();
        Some(twice.abs() / 2.0)
    }

    /// Where line `line` of the tags of object `source` goes: each one lower than the last.
    #[must_use]
    pub fn line_origin(&self, source: u64, height: f64, line: usize) -> Option<Point> {
        let [x, y, z] = self.tag_origin(source, height)?;
        Some([x, y - line as f64 * height * LINE_GAP, z])
    }

    /// Where a tag of object `source` goes: beside the top corner of its box, one text height
    /// away. `None` when the object has no box.
    #[must_use]
    pub fn tag_origin(&self, source: u64, height: f64) -> Option<Point> {
        let (_, hi) = self.tagged_bounds(source)?;
        Some([hi[0] + height, hi[1], hi[2]])
    }

    /// The text of a new tag of `field` on object `source`, in the work plane, or `None` when the
    /// object has no box.
    #[must_use]
    pub fn tag_text(&self, source: u64, field: &TagField, height: f64) -> Option<Text> {
        let origin = self.tag_origin(source, height)?;
        let [x, y] = self.work_plane();
        let (x, y) = match self.view() {
            Some(view) => crate::tag_place::readable_axes(x, y, &view),
            None => (x, y),
        };
        Some(Text {
            heading_rows: 0,
            leader: None,
            total_rows: 0,
            content: self.tag_words(source, field),
            origin,
            x,
            y,
            height,
            font: None,
            align: TextAlign::Left,
            style: self.current_annotation_style(),
        })
    }

    /// Writes user text onto object `id`, keeping what it had under other keys.
    pub fn add_user_text(&mut self, id: u64, pairs: &[(String, String)]) {
        if let Some(object) = self.state.objects.iter_mut().find(|o| o.id == id) {
            let object = Arc::make_mut(object);
            for (key, value) in pairs {
                object.user_text.insert(key.clone(), value.clone());
            }
        }
    }

    /// Brings each tag's words and place up to date with its object, and writes only the tags
    /// that changed. A tag whose object is gone shows `No object` and stays where it was.
    ///
    /// This still reads every tag on each refresh. Skipping the tags whose objects did not change
    /// is open: see #912.
    pub(crate) fn refresh_tags(&mut self) {
        for index in 0..self.state.objects.len() {
            let Some((source, field)) = TagField::read(&self.state.objects[index].user_text) else {
                continue;
            };
            let Shape::Annotation(Annotation::Text(text)) = &self.state.objects[index].shape else {
                continue;
            };
            let words = self.tag_words(source, &field);
            let base = self.tag_origin(source, text.height);
            let user = &self.state.objects[index].user_text;
            let anchor = user.get(TAG_ANCHOR_KEY).and_then(|s| point_of(s));
            let offset = user.get(TAG_OFFSET_KEY).and_then(|s| point_of(s));
            let choice = user
                .get(crate::tag_place::LEADER_KEY)
                .map_or("automatic", String::as_str)
                .to_owned();
            // A tag its owner has not moved keeps its offset from its object's corner, so it follows
            // the object; one moved by hand keeps the place it was put.
            let origin = match (base, anchor, offset) {
                (Some(base), Some(anchor), Some(offset)) if near(text.origin, add(anchor, offset)) => {
                    add(base, offset)
                }
                _ => text.origin,
            };
            let record = base.map(|base| (base, sub(origin, base)));
            let mut moved = text.clone();
            moved.content = words;
            moved.origin = origin;
            moved.leader = crate::tag_place::leader_for(&self.state, source, &moved, &choice);
            let shape_changed = moved != *text;
            let record_changed = match record {
                Some((a, o)) => anchor != Some(a) || offset != Some(o),
                None => false,
            };
            if !shape_changed && !record_changed {
                continue;
            }
            let object = Arc::make_mut(&mut self.state.objects[index]);
            if let Some((a, o)) = record {
                object
                    .user_text
                    .insert(TAG_ANCHOR_KEY.to_owned(), point_string(a));
                object
                    .user_text
                    .insert(TAG_OFFSET_KEY.to_owned(), point_string(o));
            }
            if shape_changed {
                object.shape = Shape::Annotation(Annotation::Text(moved));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opo::OpoObject;
    use curva_kernel::Curve;

    fn text_of(doc: &Document, id: u64) -> Text {
        match &doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("a tag")
            .shape
        {
            Shape::Annotation(Annotation::Text(text)) => text.clone(),
            other => panic!("not a text: {other:?}"),
        }
    }

    /// A tag of `field` on `source`, made as the command makes it.
    fn tag(doc: &mut Document, source: u64, field: &TagField) -> u64 {
        let text = doc.tag_text(source, field, 100.0).expect("a box to tag");
        let id = doc.add_annotation(Annotation::Text(text));
        doc.add_user_text(id, &field.user_text(source));
        id
    }

    #[test]
    fn a_tag_follows_its_object_when_it_moves() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [6000.0, 0.0, 0.0]).unwrap());
        let id = tag(&mut doc, line, &TagField::Type);
        let before = text_of(&doc, id).origin;
        assert_eq!(text_of(&doc, id).content, "Curve");
        doc.translate(&[line], [0.0, 500.0, 0.0]);
        doc.refresh_history();
        let after = text_of(&doc, id).origin;
        assert!((after[1] - before[1] - 500.0).abs() < 1e-9);
    }

    #[test]
    fn a_tag_shows_no_object_once_its_object_is_gone() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [6000.0, 0.0, 0.0]).unwrap());
        let id = tag(&mut doc, line, &TagField::Type);
        doc.remove(&[line]);
        doc.refresh_history();
        assert_eq!(text_of(&doc, id).content, NO_OBJECT);
    }

    #[test]
    fn a_parameter_tag_shows_the_value_and_follows_a_change() {
        let mut doc = Document::default();
        let mut opo = OpoObject::new("Test").with_input("path", vec![[0.0; 3], [3000.0, 0.0, 0.0]]);
        opo.values.insert("width".into(), serde_json::json!(0.3));
        let wall = doc.add_opo(opo);
        let id = tag(&mut doc, wall, &TagField::Parameter("width".into()));
        assert_eq!(text_of(&doc, id).content, "0.3");
        doc.edit_opo(wall, |o| {
            o.values.insert("width".into(), serde_json::json!(0.4));
        });
        doc.refresh_history();
        assert_eq!(text_of(&doc, id).content, "0.4");
    }
}

#[cfg(test)]
mod room_tag_tests {
    use super::*;
    use curva_kernel::Curve;

    #[test]
    fn a_room_tag_reads_its_name_and_area_on_its_own_lines() {
        let mut doc = Document::default();
        doc.set_unit(crate::state::Unit::Millimetres, false);
        let outline = Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [4000.0, 0.0, 0.0],
                [4000.0, 3000.0, 0.0],
                [0.0, 3000.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let room = doc.add_shape(Shape::Curve(outline));
        doc.add_user_text(
            room,
            &[
                (ROOM_KEY.to_owned(), "1".to_owned()),
                (ROOM_NAME_KEY.to_owned(), "Office".to_owned()),
                (ROOM_OUTLINE_KEY.to_owned(), room.to_string()),
            ],
        );
        let name = TagField::Parameter("Name".to_owned());
        let area = TagField::Parameter("Area".to_owned());
        assert_eq!(doc.tag_words(room, &name), "Office");
        assert_eq!(doc.tag_words(room, &area), "12.00 m²");
        let first = doc.line_origin(room, 100.0, 0).unwrap();
        let second = doc.line_origin(room, 100.0, 1).unwrap();
        assert!(second[1] < first[1]);
    }

    #[test]
    fn a_room_tag_in_a_metre_model_reads_the_same_area() {
        let mut doc = Document::default();
        doc.set_unit(crate::state::Unit::Metres, false);
        let outline = Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 3.0, 0.0],
                [0.0, 3.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let room = doc.add_shape(Shape::Curve(outline));
        doc.add_user_text(
            room,
            &[
                (ROOM_KEY.to_owned(), "1".to_owned()),
                (ROOM_OUTLINE_KEY.to_owned(), room.to_string()),
            ],
        );
        let area = TagField::Parameter("Area".to_owned());
        assert_eq!(doc.tag_words(room, &area), "12.00 m²");
    }
}

#[cfg(test)]
mod number_tests {
    use super::{NUMBER_KEY, TagField};
    use crate::Document;
    use crate::opo::OpoObject;

    #[test]
    fn a_number_tag_shows_the_number_the_tables_read_and_follows_a_change_to_it() {
        let mut doc = Document::default();
        let door = doc.add_opo(OpoObject::new("door-single-swing"));
        assert_eq!(doc.tag_words(door, &TagField::Number), "", "no number until one is given");
        doc.set_user_text(&[door], NUMBER_KEY, "D01");
        assert_eq!(doc.tag_words(door, &TagField::Number), "D01");
        doc.set_user_text(&[door], NUMBER_KEY, "D07");
        assert_eq!(doc.tag_words(door, &TagField::Number), "D07", "a change to the number shows");
    }

    #[test]
    fn a_type_tag_follows_a_change_of_the_object_type() {
        let mut doc = Document::default();
        let door = doc.add_opo(OpoObject::new("door-single-swing"));
        assert_eq!(doc.tag_words(door, &TagField::Type), "door-single-swing");
        doc.edit_opo(door, |object| object.opo_type = "door-double-swing".to_owned());
        assert_eq!(doc.tag_words(door, &TagField::Type), "door-double-swing");
    }
}

#[cfg(test)]
mod round_trip_tests {
    use super::{NUMBER_KEY, TagField};
    use crate::Document;
    use crate::opo::OpoObject;

    #[test]
    fn a_number_tag_and_its_number_survive_saving_and_reopening() {
        let mut doc = Document::default();
        let door = doc.add_opo(OpoObject::new("door-single-swing"));
        doc.set_user_text(&[door], NUMBER_KEY, "D07");
        let path = std::env::temp_dir().join(format!("curva-tag-round-{}.curva", std::process::id()));
        doc.save(&path).expect("the document saves");
        let reopened = Document::open(&path).expect("the document opens");
        let _ = std::fs::remove_file(&path);
        assert_eq!(reopened.tag_words(door, &TagField::Number), "D07");
        assert_eq!(reopened.tag_words(door, &TagField::Type), "door-single-swing");
    }
}

/// The box an object is drawn in, read from the state: an OPO object's built copy, else its own
/// shape. Used by tags, and by the drawing of a tag's leader.
#[must_use]
pub fn tagged_bounds_in(state: &crate::State, id: u64) -> Option<(Point, Point)> {
    let object = state.objects.iter().find(|o| o.id == id)?;
    match &object.shape {
        Shape::Opo(opo) => match state.blocks.iter().find(|d| Some(d.id) == opo.built) {
            Some(copy) => union(copy.objects.iter().filter_map(|o| o.shape.bounds())),
            // Not built yet: the box of the points the object is given by.
            None => union(opo.inputs.values().flatten().map(|p| (*p, *p))),
        },
        shape => shape.bounds(),
    }
}

/// Where a tag's anchor and offset are kept: the box corner it was last measured from, and its
/// offset from that corner.
pub const TAG_ANCHOR_KEY: &str = ".curva.va.tag.anchor";
pub const TAG_OFFSET_KEY: &str = ".curva.va.tag.offset";

fn point_of(s: &str) -> Option<Point> {
    let parts: Vec<f64> = s.split(',').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    <[f64; 3]>::try_from(parts).ok()
}

fn point_string(p: Point) -> String {
    format!("{},{},{}", p[0], p[1], p[2])
}

fn near(a: Point, b: Point) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-6)
}

fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}

fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
