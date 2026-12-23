//! A style change reaching the objects that use it. A door or window takes its style's named size;
//! a wall or slab takes its style's layers. A value someone typed (the object's own) stays as it is.

use crate::convert::MM;
use crate::doors::DOOR_TYPE;
use crate::slabs::SLAB_TYPE;
use crate::walls::WALL_TYPE;
use crate::windows::WINDOW_TYPE;
use curva_document::opo::{OpoObject, StyleRef};
use curva_document::{Document, ObjectLayer, ObjectStyle};
use serde_json::{Value, json};

/// The style kind an object of this OPO type takes, or `None` for an object that takes none.
pub(super) fn style_kind(opo_type: &str) -> Option<&'static str> {
    match opo_type {
        DOOR_TYPE => Some("door"),
        WINDOW_TYPE => Some("window"),
        WALL_TYPE => Some("wall"),
        SLAB_TYPE => Some("slab"),
        _ => None,
    }
}

/// The values a style of `kind` gives its objects: a wall's or slab's layers, a door's or
/// window's nominal width and height.
pub(super) fn governed_keys(kind: &str) -> Vec<&'static str> {
    match kind {
        "wall" | "slab" => vec!["layers"],
        _ => {
            let (width, height) = size_keys(kind);
            vec![width, height]
        }
    }
}

/// The keys a door or window keeps its width and height under: a door's nominal numbers, a
/// window's own.
pub(super) fn size_keys(kind: &str) -> (&'static str, &'static str) {
    if kind == "window" {
        ("width", "height")
    } else {
        ("nominal_width", "nominal_height")
    }
}

/// The layers as the wall and slab values hold them: thickness in metres, OPO's function, the core
/// flag, and the material when there is one.
pub(super) fn layers_json(layers: &[ObjectLayer]) -> Value {
    Value::Array(
        layers
            .iter()
            .map(|layer| {
                let mut value = json!({
                    "thickness": layer.thickness,
                    "function": layer.function,
                    "core": layer.core,
                });
                if let Some(material) = &layer.material {
                    value["material"] = json!(material);
                }
                value
            })
            .collect(),
    )
}

/// What one member must change to follow its style.
#[derive(Default)]
pub(super) struct Refresh {
    pub(super) values: Vec<(String, Value)>,
    pub(super) style: Option<StyleRef>,
}

impl Refresh {
    fn is_empty(&self) -> bool {
        self.values.is_empty() && self.style.is_none()
    }
}

/// Queues `key` to take `now`, unless it is the object's own or already holds `now`.
fn push_unless_own(refresh: &mut Refresh, object: &OpoObject, key: &str, now: Value) {
    if object.is_own(key) || object.values.get(key) == Some(&now) {
        return;
    }
    refresh.values.push((key.to_owned(), now));
}

/// What the member `object` must change to follow `record`, its style.
pub(super) fn refresh_of(record: &ObjectStyle, object: &OpoObject) -> Refresh {
    let mut refresh = Refresh::default();
    let Some(member) = object.style.as_ref() else {
        return refresh;
    };
    if !record.layers.is_empty() {
        push_unless_own(&mut refresh, object, "layers", layers_json(&record.layers));
        return refresh;
    }
    let Some(size_name) = member.size.as_deref() else {
        return refresh;
    };
    let Some(size) = record.sizes.iter().find(|s| s.name == size_name) else {
        // The style no longer has the size: the member keeps its numbers and takes no size.
        refresh.style = Some(StyleRef {
            name: record.name.clone(),
            size: None,
        });
        return refresh;
    };
    let (width_key, height_key) = size_keys(&record.kind);
    push_unless_own(&mut refresh, object, width_key, json!(size.width / MM));
    push_unless_own(&mut refresh, object, height_key, json!(size.height / MM));
    refresh
}

/// Brings the object `id` up to its style, when it takes the style `record`. Returns whether it
/// changed.
fn refresh_one(doc: &mut Document, id: u64, kind: &str, record: &ObjectStyle) -> bool {
    let Some(object) = doc.opo_object(id) else {
        return false;
    };
    if style_kind(&object.opo_type) != Some(kind) {
        return false;
    }
    if object.style.as_ref().map(|m| m.name.as_str()) != Some(record.name.as_str()) {
        return false;
    }
    let refresh = refresh_of(record, object);
    if refresh.is_empty() {
        return false;
    }
    doc.edit_opo(id, move |object| {
        for (key, value) in refresh.values {
            object.values.insert(key, value);
        }
        if let Some(style) = refresh.style {
            object.style = Some(style);
        }
    });
    true
}

/// Refreshes every member of the style `kind` `style`. Returns how many members changed.
fn refresh_from(doc: &mut Document, kind: &str, style: &str) -> usize {
    let Some(record) = doc
        .object_styles()
        .iter()
        .find(|s| s.kind == kind && s.name == style)
        .cloned()
    else {
        return 0;
    };
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    ids.into_iter()
        .filter(|&id| refresh_one(doc, id, kind, &record))
        .count()
}

/// Brings every member of style `kind` `style` up to the style as it is now. The caller records
/// the change, so one undo takes the members back. Returns how many members changed.
pub fn refresh_members(doc: &mut Document, kind: &str, style: &str) -> usize {
    refresh_from(doc, kind, style)
}

/// Brings the object `id` up to the style it takes, after one of its values was given back to the
/// style. Returns whether it changed. The caller records the change.
pub fn refresh_object(doc: &mut Document, id: u64) -> bool {
    let Some(object) = doc.opo_object(id) else {
        return false;
    };
    let Some(kind) = style_kind(&object.opo_type) else {
        return false;
    };
    let Some(name) = object.style.as_ref().map(|s| s.name.clone()) else {
        return false;
    };
    let Some(record) = doc
        .object_styles()
        .iter()
        .find(|s| s.kind == kind && s.name == name)
        .cloned()
    else {
        return false;
    };
    refresh_one(doc, id, kind, &record)
}

/// Changes the style of `kind` named `name` with `change`, and every member of it follows at once.
/// A member's typed value stays. The caller records the change, so one undo takes the style and
/// its members back. Returns false, and changes nothing, when there is no such style.
pub fn change_style(
    doc: &mut Document,
    kind: &str,
    name: &str,
    change: impl FnOnce(&mut ObjectStyle),
) -> bool {
    if !doc.edit_object_style(kind, name, change) {
        return false;
    }
    refresh_from(doc, kind, name);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::assign::type_value;
    use std::collections::BTreeMap;

    fn entrance() -> ObjectStyle {
        ObjectStyle {
            kind: "door".into(),
            name: "Entrance".into(),
            sizes: vec![
                curva_document::ObjectSize {
                    name: "Single".into(),
                    width: 1000.0,
                    height: 2200.0,
                    values: BTreeMap::new(),
                },
                curva_document::ObjectSize {
                    name: "Wide".into(),
                    width: 1500.0,
                    height: 2200.0,
                    values: BTreeMap::new(),
                },
            ],
            layers: Vec::new(),
            next_layer_id: 0,
            values: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }

    /// A door using `size` of the style, with the numbers the style gives it. Its numbers were
    /// given by the style, so none of them is the object's own.
    fn door(doc: &mut Document, size: &str, width: f64, height: f64) -> u64 {
        let mut object = OpoObject::new(DOOR_TYPE);
        object.style = Some(StyleRef {
            name: "Entrance".into(),
            size: Some(size.into()),
        });
        object.values.insert("nominal_width".into(), json!(width));
        object.values.insert("nominal_height".into(), json!(height));
        object.own_values = Some(Vec::new());
        doc.add_opo(object)
    }

    fn value(doc: &Document, id: u64, key: &str) -> Option<Value> {
        doc.opo_object(id).and_then(|o| o.values.get(key).cloned())
    }

    #[test]
    fn a_style_change_updates_its_doors_in_one_undo_step_and_undo_restores_them() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        let id = door(&mut doc, "Single", 1.0, 2.2);
        let before = doc.state().clone();
        assert!(change_style(&mut doc, "door", "Entrance", |s| {
            s.sizes[0].width = 900.0;
        }));
        doc.record_change(before);
        assert_eq!(value(&doc, id, "nominal_width"), Some(json!(0.9)));
        assert!(doc.undo(), "one step takes the change back");
        assert_eq!(value(&doc, id, "nominal_width"), Some(json!(1.0)));
    }

    #[test]
    fn a_typed_width_equal_to_the_styles_stays_and_the_height_follows() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        let id = door(&mut doc, "Single", 1.0, 2.2);
        // Someone typed 1.0, which is the style's width now. It is the object's own, so it stays.
        type_value(&mut doc, id, "nominal_width", json!(1.0));
        assert!(change_style(&mut doc, "door", "Entrance", |s| {
            s.sizes[0].width = 900.0;
            s.sizes[0].height = 2100.0;
        }));
        assert_eq!(value(&doc, id, "nominal_width"), Some(json!(1.0)));
        assert_eq!(value(&doc, id, "nominal_height"), Some(json!(2.1)));
    }

    #[test]
    fn giving_a_typed_value_back_lets_it_follow_the_style_again() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        let id = door(&mut doc, "Single", 1.0, 2.2);
        type_value(&mut doc, id, "nominal_width", json!(1.0));
        assert!(change_style(&mut doc, "door", "Entrance", |s| {
            s.sizes[0].width = 900.0;
        }));
        assert_eq!(value(&doc, id, "nominal_width"), Some(json!(1.0)));
        doc.edit_opo(id, |o| o.unmark_own("nominal_width"));
        assert!(refresh_object(&mut doc, id));
        assert_eq!(value(&doc, id, "nominal_width"), Some(json!(0.9)));
    }

    #[test]
    fn an_object_from_an_older_file_keeps_its_values_when_the_style_changes() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        let mut object = OpoObject::new(DOOR_TYPE);
        object.style = Some(StyleRef {
            name: "Entrance".into(),
            size: Some("Single".into()),
        });
        object.values.insert("nominal_width".into(), json!(1.0));
        let id = doc.add_opo(object);
        assert!(change_style(&mut doc, "door", "Entrance", |s| {
            s.sizes[0].width = 900.0;
        }));
        assert_eq!(value(&doc, id, "nominal_width"), Some(json!(1.0)));
    }

    #[test]
    fn a_door_whose_size_the_style_loses_keeps_its_numbers_and_takes_no_size() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        let id = door(&mut doc, "Wide", 1.5, 2.2);
        assert!(change_style(&mut doc, "door", "Entrance", |s| {
            s.sizes.retain(|z| z.name != "Wide");
        }));
        assert_eq!(value(&doc, id, "nominal_width"), Some(json!(1.5)));
        let style = doc.opo_object(id).and_then(|o| o.style.clone());
        assert_eq!(style.map(|s| s.size), Some(None));
    }

    #[test]
    fn a_wall_follows_its_style_layers_and_a_wall_with_its_own_layers_keeps_them() {
        let mut doc = Document::default();
        let layer = |id, thickness: f64| ObjectLayer {
            id,
            thickness,
            function: "structure".into(),
            core: true,
            material: None,
        };
        let mut cavity = entrance();
        cavity.name = "Cavity".into();
        cavity.kind = "wall".into();
        cavity.sizes.clear();
        cavity.layers = vec![layer(1, 0.1)];
        assert!(doc.add_object_style(cavity));

        let follows = {
            let mut object = OpoObject::new(WALL_TYPE);
            object.style = Some(StyleRef {
                name: "Cavity".into(),
                size: None,
            });
            object
                .values
                .insert("layers".into(), layers_json(&[layer(1, 0.1)]));
            object.own_values = Some(Vec::new());
            doc.add_opo(object)
        };
        let own = {
            let mut object = OpoObject::new(WALL_TYPE);
            object.style = Some(StyleRef {
                name: "Cavity".into(),
                size: None,
            });
            object
                .values
                .insert("layers".into(), layers_json(&[layer(1, 0.25)]));
            doc.add_opo(object)
        };
        type_value(&mut doc, own, "layers", layers_json(&[layer(1, 0.25)]));

        assert!(change_style(&mut doc, "wall", "Cavity", |s| {
            s.layers = vec![layer(1, 0.2)];
        }));
        assert_eq!(
            value(&doc, follows, "layers"),
            Some(layers_json(&[layer(1, 0.2)]))
        );
        assert_eq!(
            value(&doc, own, "layers"),
            Some(layers_json(&[layer(1, 0.25)])),
            "a wall with its own layers keeps them"
        );
    }

    #[test]
    fn a_kind_that_takes_no_style_is_not_touched() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        let mut object = OpoObject::new("IfcColumn");
        object.style = Some(StyleRef {
            name: "Entrance".into(),
            size: Some("Single".into()),
        });
        object.values.insert("nominal_width".into(), json!(0.3));
        let id = doc.add_opo(object);
        assert!(change_style(&mut doc, "door", "Entrance", |s| {
            s.sizes[0].width = 900.0;
        }));
        assert_eq!(value(&doc, id, "nominal_width"), Some(json!(0.3)));
    }
}
