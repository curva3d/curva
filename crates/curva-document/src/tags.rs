//! Tags: a text beside an object whose words are a field of that object, and which follows the
//! object when it moves or changes (spec `visualarq-documentation.md` §1, §2: `Tag`). A tag keeps
//! its reference to its object as user text on the text's own object, so it is saved, undone and
//! redone with the document, and nothing new is stored in the file.

use crate::annotation::{Annotation, Text, TextAlign};
use crate::measures;
use crate::{Document, Shape};
use curva_kernel::Point;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The user text key a tag keeps the id of the object it tags under.
pub const SOURCE_KEY: &str = ".curva.va.tag.source";
/// The user text key a tag keeps the field it shows under: `type`, `style` or `parameter`.
pub const FIELD_KEY: &str = ".curva.va.tag.field";
/// The user text key a tag keeps the name of the object value it shows under, when it shows one.
pub const PARAMETER_KEY: &str = ".curva.va.tag.parameter";

/// The words a tag shows when its object is gone.
pub const NO_OBJECT: &str = "No object";

/// What a tag shows of its object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagField {
    /// The object's kind: its OPO type, or `Curve` for a curve.
    Type,
    /// The name of its style; nothing when it has none.
    Style,
    /// One of its OPO values, by name; nothing when it has no such value.
    Parameter(String),
}

impl TagField {
    /// The user text a tag of this field of `source` is kept with.
    #[must_use]
    pub fn user_text(&self, source: u64) -> Vec<(String, String)> {
        let (field, parameter) = match self {
            TagField::Type => ("type", String::new()),
            TagField::Style => ("style", String::new()),
            TagField::Parameter(name) => ("parameter", name.clone()),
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
            Some("style") => TagField::Style,
            Some("parameter") => {
                TagField::Parameter(user_text.get(PARAMETER_KEY).cloned().unwrap_or_default())
            }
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

/// A value of an OPO object that is not a number, as the words a tag shows.
fn value_words(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

impl Document {
    /// The box an object is drawn in: an OPO object's built copy, else its own shape.
    fn tagged_bounds(&self, id: u64) -> Option<(Point, Point)> {
        let object = self.state.objects.iter().find(|o| o.id == id)?;
        match &object.shape {
            Shape::Opo(opo) => match self.state.blocks.iter().find(|d| Some(d.id) == opo.built) {
                Some(copy) => union(copy.objects.iter().filter_map(|o| o.shape.bounds())),
                // Not built yet: the box of the points the object is given by.
                None => union(opo.inputs.values().flatten().map(|p| (*p, *p))),
            },
            shape => shape.bounds(),
        }
    }

    /// The words a tag of `field` shows of object `source`, a measure with its unit after it:
    /// `No object` once there is none.
    #[must_use]
    pub fn tag_words(&self, source: u64, field: &TagField) -> String {
        self.field_words(source, field, true)
    }

    /// The words of `field` of object `source`; with `with_unit`, a measure carries its unit. A
    /// schedule's cells leave the unit out, since its heading carries it.
    #[must_use]
    pub(crate) fn field_words(&self, source: u64, field: &TagField, with_unit: bool) -> String {
        let Some(object) = self.state.objects.iter().find(|o| o.id == source) else {
            return NO_OBJECT.to_owned();
        };
        match (&object.shape, field) {
            (Shape::Opo(opo), TagField::Type) => opo.opo_type.clone(),
            (Shape::Opo(opo), TagField::Style) => opo
                .style
                .as_ref()
                .map(|style| style.name.clone())
                .unwrap_or_default(),
            (Shape::Opo(opo), TagField::Parameter(name)) => match opo.values.get(name) {
                Some(value) => match value.as_f64() {
                    Some(x) => {
                        let words = measures::number_words(
                            x,
                            name,
                            self.state.unit,
                            self.state.length_display,
                        );
                        let unit = if with_unit {
                            measures::suffix(name, self.state.unit)
                        } else {
                            String::new()
                        };
                        if unit.is_empty() {
                            words
                        } else {
                            format!("{words} {unit}")
                        }
                    }
                    None => value_words(value),
                },
                None => String::new(),
            },
            (Shape::Curve(_), TagField::Type) => "Curve".to_owned(),
            (_, TagField::Type) => "Object".to_owned(),
            _ => String::new(),
        }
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
        Some(Text {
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
            let origin = self.tag_origin(source, text.height).unwrap_or(text.origin);
            if words == text.content && origin == text.origin {
                continue;
            }
            let mut moved = text.clone();
            moved.content = words;
            moved.origin = origin;
            Arc::make_mut(&mut self.state.objects[index]).shape =
                Shape::Annotation(Annotation::Text(moved));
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
        assert_eq!(text_of(&doc, id).content, "300 mm");
        doc.edit_opo(wall, |o| {
            o.values.insert("width".into(), serde_json::json!(0.4));
        });
        doc.refresh_history();
        assert_eq!(text_of(&doc, id).content, "400 mm");
    }
}
