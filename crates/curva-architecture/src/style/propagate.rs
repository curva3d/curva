//! A style change reaching the objects that use it. A door or window takes its style's named size;
//! a wall or slab takes its style's layers. A value an object has set itself stays as it is.

use crate::convert::MM;
use crate::doors::DOOR_TYPE;
use crate::slabs::SLAB_TYPE;
use crate::walls::WALL_TYPE;
use crate::windows::WINDOW_TYPE;
use curva_document::opo::{OpoObject, StyleRef};
use curva_document::{Document, ObjectLayer, ObjectSize, ObjectStyle};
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
struct Refresh {
    values: Vec<(String, Value)>,
    style: Option<StyleRef>,
}

impl Refresh {
    fn is_empty(&self) -> bool {
        self.values.is_empty() && self.style.is_none()
    }
}

/// Sets `key` to `now` when the member still holds what the earlier style gave it (`earlier`), or
/// when there was no earlier style, so a typed value stays. Only a real change is queued.
fn push_if_follows(
    refresh: &mut Refresh,
    object: &OpoObject,
    key: &str,
    now: Value,
    earlier: Option<Value>,
) {
    let stored = object.values.get(key);
    let follows = earlier.as_ref().is_none_or(|was| stored == Some(was));
    if follows && stored != Some(&now) {
        refresh.values.push((key.to_owned(), now));
    }
}

/// What the member `object` must change to follow `record`, its style, with `previous` the style
/// as it was before the change, when there was one.
pub(super) fn refresh_of(
    record: &ObjectStyle,
    previous: Option<&ObjectStyle>,
    object: &OpoObject,
) -> Refresh {
    let mut refresh = Refresh::default();
    let Some(member) = object.style.as_ref() else {
        return refresh;
    };
    if !record.layers.is_empty() {
        let earlier = previous.map(|prev| layers_json(&prev.layers));
        push_if_follows(
            &mut refresh,
            object,
            "layers",
            layers_json(&record.layers),
            earlier,
        );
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
    let earlier = |pick: fn(&ObjectSize) -> f64| {
        previous.map(|prev| {
            prev.sizes
                .iter()
                .find(|s| s.name == size_name)
                .map_or(Value::Null, |s| json!(pick(s) / MM))
        })
    };
    push_if_follows(
        &mut refresh,
        object,
        "nominal_width",
        json!(size.width / MM),
        earlier(|s| s.width),
    );
    push_if_follows(
        &mut refresh,
        object,
        "nominal_height",
        json!(size.height / MM),
        earlier(|s| s.height),
    );
    refresh
}

/// Refreshes every member of the style `kind` `style` from the style as it is now, and from
/// `previous` when given. Returns how many members changed.
fn refresh_from(
    doc: &mut Document,
    kind: &str,
    style: &str,
    previous: Option<&ObjectStyle>,
) -> usize {
    let Some(record) = doc
        .object_styles()
        .iter()
        .find(|s| s.kind == kind && s.name == style)
        .cloned()
    else {
        return 0;
    };
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut changed = 0;
    for id in ids {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        if style_kind(&object.opo_type) != Some(kind) {
            continue;
        }
        if object.style.as_ref().map(|m| m.name.as_str()) != Some(style) {
            continue;
        }
        let refresh = refresh_of(&record, previous, object);
        if refresh.is_empty() {
            continue;
        }
        doc.edit_opo(id, |object| {
            for (key, value) in refresh.values {
                object.values.insert(key, value);
            }
            if let Some(style) = refresh.style {
                object.style = Some(style);
            }
        });
        changed += 1;
    }
    changed
}

/// Brings every member of style `kind` `style` up to the style as it is now. The caller records
/// the change, so one undo takes the members back. Returns how many members changed.
pub fn refresh_members(doc: &mut Document, kind: &str, style: &str) -> usize {
    refresh_from(doc, kind, style, None)
}

/// Changes the style of `kind` named `name` with `change`, and every member of it follows at once.
/// A member's value follows only where it still holds what the style gave before `change`. The
/// caller records the change, so one undo takes the style and its members back. Returns false, and
/// changes nothing, when there is no such style.
pub fn change_style(
    doc: &mut Document,
    kind: &str,
    name: &str,
    change: impl FnOnce(&mut ObjectStyle),
) -> bool {
    let Some(previous) = doc
        .object_styles()
        .iter()
        .find(|s| s.kind == kind && s.name == name)
        .cloned()
    else {
        return false;
    };
    if !doc.edit_object_style(kind, name, change) {
        return false;
    }
    refresh_from(doc, kind, name, Some(&previous));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn entrance() -> ObjectStyle {
        ObjectStyle {
            kind: "door".into(),
            name: "Entrance".into(),
            sizes: vec![
                ObjectSize {
                    name: "Single".into(),
                    width: 1000.0,
                    height: 2200.0,
                    values: BTreeMap::new(),
                },
                ObjectSize {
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

    /// A door using `size` of the style, with the numbers the style gives it.
    fn door(doc: &mut Document, size: &str, width: f64, height: f64) -> u64 {
        let mut object = OpoObject::new(DOOR_TYPE);
        object.style = Some(StyleRef {
            name: "Entrance".into(),
            size: Some(size.into()),
        });
        object.values.insert("nominal_width".into(), json!(width));
        object.values.insert("nominal_height".into(), json!(height));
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
    fn a_door_with_its_own_width_keeps_it_and_its_height_follows() {
        let mut doc = Document::default();
        assert!(doc.add_object_style(entrance()));
        // The width was typed by hand: it is not what the style gave, so it stays.
        let id = door(&mut doc, "Single", 1.5, 2.2);
        assert!(change_style(&mut doc, "door", "Entrance", |s| {
            s.sizes[0].width = 900.0;
            s.sizes[0].height = 2100.0;
        }));
        assert_eq!(value(&doc, id, "nominal_width"), Some(json!(1.5)));
        assert_eq!(value(&doc, id, "nominal_height"), Some(json!(2.1)));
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
