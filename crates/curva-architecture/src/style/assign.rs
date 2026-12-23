//! Giving objects their styles: a wall, slab, door or window takes a style of its own kind, or none.
//! A new style can be made from one object's own numbers (a door or window) or layers (a wall or
//! slab), and the object takes it.

use super::propagate::{
    governed_keys, layers_json, refresh_object, refresh_of, size_keys, style_kind,
};
use crate::convert::MM;
use curva_document::opo::{OpoObject, StyleRef};
use curva_document::{Document, ObjectLayer, ObjectSize, ObjectStyle};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The names of the styles of `kind` the document holds, in the order they were made.
#[must_use]
pub fn style_names(doc: &Document, kind: &str) -> Vec<String> {
    doc.object_styles()
        .iter()
        .filter(|s| s.kind == kind)
        .map(|s| s.name.clone())
        .collect()
}

/// The style kind every object in `ids` takes, when they all take the same kind; `None` otherwise.
#[must_use]
pub fn shared_kind(doc: &Document, ids: &[u64]) -> Option<&'static str> {
    let mut kinds = ids
        .iter()
        .filter_map(|&id| doc.opo_object(id))
        .map(|object| style_kind(&object.opo_type));
    let first = kinds.next()??;
    kinds.all(|kind| kind == Some(first)).then_some(first)
}

/// Gives each object in `ids` the style `name` of its own kind, or none when `name` is `None`. An
/// object takes the style's first named size with its numbers, or the style's layers. Objects that
/// take no style of that kind, or where there is no such style, are left as they are. Returns how
/// many changed. The caller records the change, so one undo takes them all back.
pub fn give_style(doc: &mut Document, ids: &[u64], name: Option<&str>) -> usize {
    let mut changed = 0;
    for &id in ids {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        let Some(kind) = style_kind(&object.opo_type) else {
            continue;
        };
        let Some(name) = name else {
            if object.style.is_some() {
                doc.edit_opo(id, |object| object.style = None);
                changed += 1;
            }
            continue;
        };
        let Some(record) = doc
            .object_styles()
            .iter()
            .find(|s| s.kind == kind && s.name == name)
            .cloned()
        else {
            continue;
        };
        let member = StyleRef {
            name: name.to_owned(),
            size: record.sizes.first().map(|s| s.name.clone()),
        };
        let mut probe = object.clone();
        probe.style = Some(member.clone());
        probe.own_values = Some(Vec::new());
        let refresh = refresh_of(&record, &probe);
        doc.edit_opo(id, |object| {
            object.style = Some(member);
            for (key, value) in refresh.values {
                object.values.insert(key, value);
            }
            for key in governed_keys(kind) {
                object.unmark_own(key);
            }
        });
        changed += 1;
    }
    changed
}

/// Makes a style of `name` from object `id`: a door or window's size becomes one named size, and a
/// wall or slab's layers become the style's layers. Then the object takes that style. Returns
/// false, and changes nothing, when the object takes no style, the name is taken, or the object has
/// no numbers or layers to make one from.
pub fn new_style_from_object(doc: &mut Document, id: u64, name: &str) -> bool {
    let Some(object) = doc.opo_object(id) else {
        return false;
    };
    let Some(kind) = style_kind(&object.opo_type) else {
        return false;
    };
    let Some(style) = style_from(kind, name, object) else {
        return false;
    };
    if !doc.add_object_style(style) {
        return false;
    }
    give_style(doc, &[id], Some(name)) == 1
}

/// A new style of `kind` named `name`, from the numbers or layers `object` holds.
fn style_from(kind: &str, name: &str, object: &OpoObject) -> Option<ObjectStyle> {
    let mut style = ObjectStyle {
        kind: kind.to_owned(),
        name: name.to_owned(),
        sizes: Vec::new(),
        layers: Vec::new(),
        next_layer_id: 0,
        values: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    if kind == "wall" || kind == "slab" {
        let layers = object.values.get("layers")?.as_array()?;
        for (index, layer) in layers.iter().enumerate() {
            style.layers.push(ObjectLayer {
                id: u32::try_from(index + 1).ok()?,
                thickness: layer.get("thickness")?.as_f64()?,
                function: layer.get("function")?.as_str()?.to_owned(),
                core: layer.get("core").and_then(Value::as_bool).unwrap_or(false),
                material: layer
                    .get("material")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            });
        }
        style.next_layer_id = u32::try_from(layers.len() + 1).ok()?;
        return (!style.layers.is_empty()).then_some(style);
    }
    let (width_key, height_key) = size_keys(kind);
    let width = (object.values.get(width_key)?.as_f64()? * MM).round();
    let height = (object.values.get(height_key)?.as_f64()? * MM).round();
    style.sizes.push(ObjectSize {
        name: format!("{width:.0} x {height:.0}"),
        width,
        height,
        values: BTreeMap::new(),
    });
    Some(style)
}

/// The layers value a wall or slab takes from its style `name` of `kind`. `None` when there is no
/// such style, or it holds no layers.
#[must_use]
pub fn layers_of_style(doc: &Document, kind: &str, name: &str) -> Option<serde_json::Value> {
    let record = doc
        .object_styles()
        .iter()
        .find(|s| s.kind == kind && s.name == name)?;
    (!record.layers.is_empty()).then(|| layers_json(&record.layers))
}

/// Sets a value someone typed on object `id`. It is the object's own from now on, so a style
/// change leaves it alone.
pub fn type_value(doc: &mut Document, id: u64, key: &str, value: Value) {
    doc.edit_opo(id, |object| {
        object.values.insert(key.to_owned(), value);
        object.mark_own(key);
    });
}

/// Gives the value `key` of object `id` back to its style, so it follows the style again. Returns
/// whether the object changed. The caller records the change.
pub fn give_back(doc: &mut Document, id: u64, key: &str) -> bool {
    doc.edit_opo(id, |object| object.unmark_own(key));
    refresh_object(doc, id)
}

/// The style reference and the values a new object of `kind` takes from the style `name`: a wall's
/// or slab's layers, or a door's or window's first named size. `None` when the model has no such
/// style, or it gives no values.
#[must_use]
pub fn taken_from_style(
    doc: &Document,
    kind: &str,
    name: &str,
) -> Option<(StyleRef, BTreeMap<String, Value>)> {
    let record = doc
        .object_styles()
        .iter()
        .find(|s| s.kind == kind && s.name == name)?;
    let mut values = BTreeMap::new();
    if !record.layers.is_empty() {
        values.insert("layers".to_owned(), layers_json(&record.layers));
        let style = StyleRef {
            name: name.to_owned(),
            size: None,
        };
        return Some((style, values));
    }
    let size = record.sizes.first()?;
    let (width_key, height_key) = size_keys(kind);
    values.insert(width_key.to_owned(), json!(size.width / MM));
    values.insert(height_key.to_owned(), json!(size.height / MM));
    let style = StyleRef {
        name: name.to_owned(),
        size: Some(size.name.clone()),
    };
    Some((style, values))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doors::DOOR_TYPE;
    use crate::walls::WALL_TYPE;
    use serde_json::json;

    fn entrance() -> ObjectStyle {
        ObjectStyle {
            kind: "door".into(),
            name: "Entrance".into(),
            sizes: vec![ObjectSize {
                name: "Single".into(),
                width: 900.0,
                height: 2100.0,
                values: BTreeMap::new(),
            }],
            layers: Vec::new(),
            next_layer_id: 0,
            values: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }

    fn door(doc: &mut Document, width: f64, height: f64) -> u64 {
        let mut object = OpoObject::new(DOOR_TYPE);
        object.values.insert("nominal_width".into(), json!(width));
        object.values.insert("nominal_height".into(), json!(height));
        doc.add_opo(object)
    }

    fn wall_with_layers(doc: &mut Document) -> u64 {
        let mut object = OpoObject::new(WALL_TYPE);
        object.values.insert(
            "layers".into(),
            json!([
                {"thickness": 0.013, "function": "finish", "core": false},
                {"thickness": 0.1, "function": "structure", "core": true, "material": "concrete"}
            ]),
        );
        doc.add_opo(object)
    }

    fn style_of(doc: &Document, id: u64) -> Option<StyleRef> {
        doc.opo_object(id).and_then(|o| o.style.clone())
    }

    #[test]
    fn two_doors_take_a_style_in_one_undo_step_and_undo_takes_both_back() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        let a = door(&mut doc, 1.0, 2.2);
        let b = door(&mut doc, 1.2, 2.2);
        let before = doc.state().clone();
        assert_eq!(give_style(&mut doc, &[a, b], Some("Entrance")), 2);
        doc.record_change(before);
        for id in [a, b] {
            assert_eq!(
                style_of(&doc, id).and_then(|s| s.size),
                Some("Single".into())
            );
        }
        assert_eq!(
            doc.opo_object(a)
                .and_then(|o| o.values.get("nominal_width").cloned()),
            Some(json!(0.9))
        );
        assert!(doc.undo());
        assert_eq!(style_of(&doc, a), None);
        assert_eq!(style_of(&doc, b), None);
        assert_eq!(
            doc.opo_object(b)
                .and_then(|o| o.values.get("nominal_width").cloned()),
            Some(json!(1.2))
        );
    }

    #[test]
    fn giving_no_style_clears_it_and_keeps_the_numbers() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        let id = door(&mut doc, 0.9, 2.1);
        assert_eq!(give_style(&mut doc, &[id], Some("Entrance")), 1);
        assert_eq!(give_style(&mut doc, &[id], None), 1);
        assert_eq!(style_of(&doc, id), None);
        assert_eq!(
            doc.opo_object(id)
                .and_then(|o| o.values.get("nominal_width").cloned()),
            Some(json!(0.9))
        );
    }

    #[test]
    fn a_style_of_another_kind_is_not_given() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        let id = door(&mut doc, 0.9, 2.1);
        assert_eq!(give_style(&mut doc, &[id], Some("Missing")), 0);
        assert_eq!(style_of(&doc, id), None);
        assert_eq!(shared_kind(&doc, &[id]), Some("door"));
    }

    #[test]
    fn a_style_made_from_a_door_is_named_by_its_size_and_the_door_takes_it() {
        let mut doc = Document::default();
        let id = door(&mut doc, 0.9, 2.1);
        assert!(new_style_from_object(&mut doc, id, "900 x 2100"));
        let style = doc.object_styles().first().expect("the new style");
        assert_eq!(style.sizes[0].width, 900.0);
        assert_eq!(style.sizes[0].height, 2100.0);
        assert_eq!(
            style_of(&doc, id).map(|s| s.name),
            Some("900 x 2100".into())
        );
        assert!(!new_style_from_object(&mut doc, id, "900 x 2100"), "taken");
    }

    #[test]
    fn a_style_made_from_a_wall_takes_its_layers_and_the_wall_keeps_them() {
        let mut doc = Document::default();
        let id = wall_with_layers(&mut doc);
        assert!(new_style_from_object(&mut doc, id, "Cavity"));
        let style = doc.object_styles().first().expect("the new style");
        assert_eq!(style.layers.len(), 2);
        assert_eq!(style.layers[1].material.as_deref(), Some("concrete"));
        assert!(style.layers[1].core);
        assert_eq!(style_of(&doc, id).map(|s| s.name), Some("Cavity".into()));
        assert_eq!(
            doc.opo_object(id)
                .and_then(|o| o.values.get("layers").cloned()),
            Some(json!([
                {"thickness": 0.013, "function": "finish", "core": false},
                {"thickness": 0.1, "function": "structure", "core": true, "material": "concrete"}
            ]))
        );
    }
}
