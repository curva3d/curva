//! Styles and the objects that use them: the styles a copied object brings, the style a pasted object
//! takes, the members of a style refreshed when it changes, and a style renamed for its members.

use curva_document::opo::StyleRef;
use curva_document::{Document, ObjectStyle, Shape};
use serde_json::{Value, json};

/// The kind of style an object takes from its OPO type; `None` for any other object. A column or
/// beam takes a named size. Walls, roofs and slabs are not refreshed yet: their arms come with
/// their own changes, each with its test.
fn style_kind(opo_type: &str) -> Option<&'static str> {
    match opo_type {
        crate::members::COLUMN_TYPE => Some("column"),
        crate::members::BEAM_TYPE => Some("beam"),
        crate::walls::WALL_TYPE => Some("wall"),
        crate::slabs::SLAB_TYPE => Some("slab"),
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
    previous: Option<&ObjectStyle>,
    object: &curva_document::opo::OpoObject,
) -> Refresh {
    // A member's sizes, profile, material and thicknesses are not written onto it: they come from its
    // style (see `effective_values`), so a value the object holds is one the user typed, and stays.
    let mut refresh = Refresh::default();
    if kind != "column" && kind != "beam" {
        return refresh;
    }
    let Some(member) = object.style.as_ref() else {
        return refresh;
    };
    let Some(size_name) = member.size.as_deref() else {
        return refresh;
    };
    if record.sizes.iter().any(|z| z.name == size_name) {
        return refresh;
    }
    // The named size is gone: the member turns to `Other` with the numbers it had from the earlier
    // style, which become its own. Anything it already holds stays.
    if let Some(prev) = previous {
        let prev_size = prev.sizes.iter().find(|z| z.name == size_name);
        if let Some(size) = prev_size {
            let mut kept = crate::members::taken_from_style(prev, Some(size));
            kept.insert("width".to_owned(), json!(size.width / crate::convert::MM));
            kept.insert("depth".to_owned(), json!(size.height / crate::convert::MM));
            for (key, value) in kept {
                if object.values.get(&key).is_none() {
                    refresh.values.push((key, value));
                }
            }
        }
    }
    refresh.style = Some(StyleRef {
        name: record.name.clone(),
        size: None,
    });
    refresh
}

/// The values a column or beam has now: its style's size and taken values, under the values it holds
/// itself, which are the ones the user typed. Other objects have only their own values.
#[must_use]
pub fn effective_values(
    doc: &Document,
    object: &curva_document::opo::OpoObject,
) -> serde_json::Map<String, Value> {
    effective_values_in(doc.object_styles(), object)
}

/// As [`effective_values`], with the styles given (so a change can be compared with the styles before it).
#[must_use]
pub(crate) fn effective_values_in(
    styles: &[ObjectStyle],
    object: &curva_document::opo::OpoObject,
) -> serde_json::Map<String, Value> {
    let mut values = serde_json::Map::new();
    if let (Some(member), Some(kind)) = (object.style.as_ref(), style_kind(&object.opo_type))
        && let Some(record) = styles
            .iter()
            .find(|s| s.kind == kind && s.name == member.name)
    {
        let size = member
            .size
            .as_deref()
            .and_then(|name| record.sizes.iter().find(|z| z.name == name));
        if let Some(size) = size {
            values.insert("width".to_owned(), json!(size.width / crate::convert::MM));
            values.insert("depth".to_owned(), json!(size.height / crate::convert::MM));
        }
        values.extend(crate::members::taken_from_style(record, size));
        layered_values(record, object, &mut values);
    }
    values.extend(object.values.iter().map(|(k, v)| (k.clone(), v.clone())));
    values
}

/// The layers and location line a layered style gives its members (a wall or a slab): the layers in
/// OPO's form, from the inside out, and the line the build-up is drawn on. A member that holds its
/// own are not given them, since those are the ones the person typed.
fn layered_values(
    record: &ObjectStyle,
    object: &curva_document::opo::OpoObject,
    values: &mut serde_json::Map<String, Value>,
) {
    if !record.layers.is_empty() && !object.values.contains_key("layers") {
        let layers: Vec<Value> = record
            .layers
            .iter()
            .map(|l| {
                json!({"thickness": l.thickness, "function": l.function, "core": l.core, "material": l.material})
            })
            .collect();
        values.insert("layers".to_owned(), Value::Array(layers));
    }
    if let Some(line) = record.values.get("location_line")
        && !object.values.contains_key("location_line")
    {
        values.insert("location_line".to_owned(), line.clone());
    }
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
    refresh_from(doc, style, None)
}

/// Changes the style of `kind` named `name` with `change`, and every member of it follows at once.
/// A member's width and depth follow only where they still hold what the style gave them before
/// `change`, so a typed one stays. Returns false when there is no such style, and changes nothing.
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
    refresh_from(doc, name, Some(&previous));
    true
}

/// Refreshes every member of `style` from the style as it is now, and from `previous` when given.
fn refresh_from(doc: &mut Document, style: &str, previous: Option<&ObjectStyle>) -> usize {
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
        let refresh = refresh_of(kind, record, previous, object);
        // The member changed when its effective values did: the style's, under what it holds itself.
        let moved = match previous {
            Some(prev) => {
                let before: Vec<ObjectStyle> = styles
                    .iter()
                    .map(|s| {
                        if s.kind == kind && s.name == style {
                            prev.clone()
                        } else {
                            s.clone()
                        }
                    })
                    .collect();
                effective_values_in(&before, object) != effective_values_in(styles, object)
            }
            None => object
                .style
                .as_ref()
                .and_then(|m| m.size.as_deref())
                .is_some_and(|name| record.sizes.iter().any(|z| z.name == name)),
        };
        if refresh.is_empty() && !moved {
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

/// Renames style `from` of `kind` to `to`, and the name on every object of that kind that uses it.
/// Returns how many objects were renamed, or `None` when there is no style `from`, or `to` is the
/// name of another style of the kind. The caller records the change once, so one undo takes the
/// rename and every object's name back.
pub fn rename_style(doc: &mut Document, kind: &str, from: &str, to: &str) -> Option<usize> {
    let to = to.trim();
    // A style needs a name: a blank one is refused, and nothing changes.
    if to.is_empty() {
        return None;
    }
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
        doc.edit_opo(id, |object| {
            if let Some(member) = object.style.as_mut() {
                to.clone_into(&mut member.name);
            }
        });
        renamed += 1;
    }
    Some(renamed)
}
