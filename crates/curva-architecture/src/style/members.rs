//! Styles and the objects that use them: the styles a copied object brings, the style a pasted object
//! takes, the members of a style refreshed when it changes, and a style renamed for its members.

use curva_document::opo::StyleRef;
use curva_document::{Document, ObjectStyle, Shape};
use serde_json::{Value, json};

/// The kind of style an object takes from its OPO type; `None` for any other object. A column or
/// beam takes a named size; a curtain wall takes its style's values. Walls, roofs and slabs are not
/// refreshed yet: their arms come with their own changes, each with its test.
fn style_kind(opo_type: &str) -> Option<&'static str> {
    match opo_type {
        crate::members::COLUMN_TYPE => Some("column"),
        crate::members::BEAM_TYPE => Some("beam"),
        crate::curtain_walls::CURTAIN_TYPE => Some("curtain_wall"),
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
    let mut refresh = Refresh::default();
    if kind == "curtain_wall" {
        // A curtain wall that takes the style keeps its values: each one that differs is refreshed.
        if object.style.is_some() {
            for (key, value) in &record.values {
                if object.values.get(key) != Some(value) {
                    refresh.values.push((key.clone(), value.clone()));
                }
            }
        }
        return refresh;
    }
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
                // Typed, then style, then default: a width or depth follows the style only where
                // the member still holds what the earlier style gave it, so a typed one stays.
                // None: no earlier style, so all follow. Some(None): the earlier style had no such
                // size, so the member's numbers are its own.
                let earlier = previous.map(|prev| {
                    prev.sizes
                        .iter()
                        .find(|z| z.name == size_name)
                        .map(|z| (z.width, z.height))
                });
                let follows = |key: &str| match earlier {
                    None => true,
                    Some(None) => false,
                    Some(Some((was_width, was_height))) => {
                        let was = if key == "width" {
                            was_width
                        } else {
                            was_height
                        };
                        object.values.get(key) == Some(&json!(was / crate::convert::MM))
                    }
                };
                if follows("width") && object.values.get("width") != Some(&width) {
                    refresh.values.push(("width".to_owned(), width));
                }
                if follows("depth") && object.values.get("depth") != Some(&depth) {
                    refresh.values.push(("depth".to_owned(), depth));
                }
                // The profile, material and thicknesses follow the same rule as width and depth: a
                // value the member holds from the earlier style follows, and one the user typed stays.
                let earlier_taken = previous.map(|prev| {
                    let prev_size = prev.sizes.iter().find(|z| z.name == size_name);
                    crate::members::taken_from_style(prev, prev_size)
                });
                for (key, value) in crate::members::taken_from_style(record, Some(size)) {
                    let follows = match &earlier_taken {
                        None => true,
                        Some(was) => match was.get(&key) {
                            Some(was) => object.values.get(&key) == Some(was),
                            None => object.values.get(&key).is_none(),
                        },
                    };
                    if follows && object.values.get(&key) != Some(&value) {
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
    refresh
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
        doc.edit_opo(id, |object| {
            if let Some(member) = object.style.as_mut() {
                to.clone_into(&mut member.name);
            }
        });
        renamed += 1;
    }
    Some(renamed)
}
