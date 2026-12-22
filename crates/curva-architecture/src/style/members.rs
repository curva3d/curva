//! Styles and the objects that use them: the styles a copied object brings, the style a pasted object
//! takes, the members of a style refreshed when it changes, and a style renamed for its members.

use curva_document::opo::StyleRef;
use curva_document::{Document, ObjectStyle, Shape};
use serde_json::{Value, json};

/// The kind of style an object takes from its OPO type; `None` for any other object. A column or
/// beam takes a named size; a wall takes its style's layers. Roofs and slabs are not refreshed yet.
fn style_kind(opo_type: &str) -> Option<&'static str> {
    match opo_type {
        crate::members::COLUMN_TYPE => Some("column"),
        crate::members::BEAM_TYPE => Some("beam"),
        crate::walls::WALL_TYPE => Some("wall"),
        _ => None,
    }
}

/// The styles that the copied shapes take, so a paste into any document can bring them. Shapes that
/// take no style bring none.
#[must_use]
pub fn copied_styles(doc: &Document, shapes: &[(Shape, Option<u64>)]) -> Vec<ObjectStyle> {
    let mut styles: Vec<ObjectStyle> = Vec::new();
    for (shape, _) in shapes {
        let Shape::Opo(object) = shape else {
            continue;
        };
        let (Some(kind), Some(member)) = (style_kind(&object.opo_type), object.style.as_ref())
        else {
            continue;
        };
        let already = styles
            .iter()
            .any(|s| s.kind == kind && s.name == member.name);
        if already {
            continue;
        }
        if let Some(record) = doc
            .object_styles()
            .iter()
            .find(|s| s.kind == kind && s.name == member.name)
        {
            styles.push(record.clone());
        }
    }
    styles
}

/// The style a pasted object takes in `doc`. Its style is brought into `doc` (under a new name when
/// the name is taken by other values, see `Document::bring_object_style`), and it keeps its named
/// size. When the copied styles do not hold its style, it takes none: its own numbers stay, as an
/// object on `Other` does.
pub fn paste_style(
    doc: &mut Document,
    source: &[ObjectStyle],
    object: &curva_document::opo::OpoObject,
) -> Option<StyleRef> {
    let member = object.style.as_ref()?;
    let kind = style_kind(&object.opo_type)?;
    let record = source
        .iter()
        .find(|s| s.kind == kind && s.name == member.name)?;
    let name = doc.bring_object_style(record);
    Some(StyleRef {
        name,
        size: member.size.clone(),
    })
}

/// What a member must change to follow its style: the values to set, and its style link when it
/// turns to `Other`. Empty when nothing differs, so the object is not rebuilt.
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

/// What the member `object` must change to follow `record`, its style, for `kind`.
fn refresh_of(
    kind: &str,
    record: &ObjectStyle,
    object: &curva_document::opo::OpoObject,
) -> Refresh {
    let mut refresh = Refresh::default();
    if kind == "column" || kind == "beam" {
        let Some(member) = object.style.as_ref() else {
            return refresh;
        };
        let Some(size_name) = member.size.as_deref() else {
            return refresh;
        };
        match record.sizes.iter().find(|z| z.name == size_name) {
            Some(size) => {
                let width = json!(size.width / crate::convert::MM);
                let depth = json!(size.height / crate::convert::MM);
                if object.values.get("width") != Some(&width) {
                    refresh.values.push(("width".to_owned(), width));
                }
                if object.values.get("depth") != Some(&depth) {
                    refresh.values.push(("depth".to_owned(), depth));
                }
                for (key, value) in crate::members::taken_from_style(record, Some(size)) {
                    if object.values.get(&key) != Some(&value) {
                        refresh.values.push((key, value));
                    }
                }
            }
            None => {
                refresh.style = Some(StyleRef {
                    name: record.name.clone(),
                    size: None,
                });
            }
        }
    }
    if kind == "wall" {
        let layers = wall_layers_value(record);
        if object.values.get("layers") != Some(&layers) {
            refresh.values.push(("layers".to_owned(), layers));
        }
    }
    refresh
}

/// The `layers` value a wall keeps for a wall style: each layer's thickness, function and core
/// flag, with its material when it has one, from the inside outwards, as the built-in wall types
/// keep them.
#[must_use]
pub fn wall_layers_value(record: &ObjectStyle) -> Value {
    Value::Array(
        record
            .layers
            .iter()
            .map(|layer| {
                let mut map = serde_json::Map::new();
                if let Some(material) = &layer.material {
                    map.insert("material".into(), json!(material));
                }
                map.insert("thickness".into(), json!(layer.thickness));
                map.insert("function".into(), json!(layer.function));
                map.insert("core".into(), json!(layer.core));
                Value::Object(map)
            })
            .collect(),
    )
}

/// Brings every member of style `style` up to the style's numbers or layers: columns and beams
/// that take a named size, and walls and slabs that take the style's layers (an object with no size
/// is refreshed too, when its style is layered). Only the members whose values really change are
/// edited, and so rebuilt.
///
/// The caller records the change once, so one undo takes them all back. A member whose named size
/// the style no longer has turns to `Other`, with the numbers it had. A member on `Other` from the
/// start keeps its own numbers. Returns how many members were changed.
pub fn refresh_members(doc: &mut Document, style: &str) -> usize {
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut changed = 0;
    for id in ids {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        let Some(kind) = style_kind(&object.opo_type) else {
            continue;
        };
        let Some(member) = object.style.as_ref() else {
            continue;
        };
        if member.name != style {
            continue;
        }
        let styles = doc.object_styles();
        let Some(record) = styles.iter().find(|s| s.kind == kind && s.name == style) else {
            continue;
        };
        let refresh = refresh_of(kind, record, object);
        if refresh.is_empty() {
            continue;
        }
        edit_member(doc, id, |object| {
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

/// Renames style `from` of `kind` to `to`, and the name on every object of that kind that uses it.
/// Returns how many objects were renamed, or `None` when there is no style `from`, or `to` is the
/// name of another style of the kind. The caller records the change once, so one undo takes the
/// rename and every object's name back.
pub fn rename_style(doc: &mut Document, kind: &str, from: &str, to: &str) -> Option<usize> {
    let to = to.trim();
    let exists = |name: &str| {
        doc.object_styles()
            .iter()
            .any(|s| s.kind == kind && s.name == name)
    };
    if !exists(from) || (from != to && exists(to)) {
        return None;
    }
    doc.edit_object_style(kind, from, |s| to.clone_into(&mut s.name));
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut renamed = 0;
    for id in ids {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        if style_kind(&object.opo_type) != Some(kind) {
            continue;
        }
        if !object.style.as_ref().is_some_and(|m| m.name == from) {
            continue;
        }
        edit_member(doc, id, |object| {
            if let Some(member) = object.style.as_mut() {
                to.clone_into(&mut member.name);
            }
        });
        renamed += 1;
    }
    Some(renamed)
}

/// Changes one object without recording an undo step: the caller records the whole change once,
/// so one undo takes every member back.
fn edit_member(
    doc: &mut Document,
    id: u64,
    edit: impl FnOnce(&mut curva_document::opo::OpoObject),
) {
    let Some(mut object) = doc.opo_object(id).cloned() else {
        return;
    };
    edit(&mut object);
    doc.replace_shape(id, Shape::Opo(object));
    doc.refresh_history();
}

/// Links an object to a style, or to none, and brings it up to that style's numbers or layers. The
/// caller records the change once, so one undo takes the link and the values back.
pub fn link_member(doc: &mut Document, id: u64, style: Option<StyleRef>) {
    let name = style.as_ref().map(|s| s.name.clone());
    edit_member(doc, id, |object| object.style = style);
    if let Some(name) = name {
        refresh_members(doc, &name);
    }
}
