//! Styles and the objects that use them: the styles a copied object brings, the style a pasted object
//! takes, the members of a style refreshed when it changes, and a style renamed for its members.

use curva_document::opo::StyleRef;
use curva_document::{Document, ObjectStyle, Shape};
use serde_json::{Value, json};

/// How a kind of style changes the members that take it: a column or beam takes a named size, and a
/// wall or slab takes the style's layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    Size,
    Layers,
    /// A named size of an opening, door or window: the values it sets, in order width, height.
    Opening(&'static [&'static str]),
}

/// Every kind of member that follows its style, by OPO type: the kind's name and what it takes.
/// A new kind is one line here, and its refresh follows from [`refresh_of`].
pub const KINDS: &[(&str, &str, Takes)] = &[
    (crate::members::COLUMN_TYPE, "column", Takes::Size),
    (crate::members::BEAM_TYPE, "beam", Takes::Size),
    (crate::walls::WALL_TYPE, "wall", Takes::Layers),
    (crate::slabs::SLAB_TYPE, "slab", Takes::Layers),
    (crate::doors::DOOR_TYPE, "door", Takes::Opening(&crate::doors::NOMINAL)),
    (crate::windows::WINDOW_TYPE, "window", Takes::Opening(&["width", "height"])),
];

/// The kind of style an object takes from its OPO type; `None` for any other object.
fn style_kind(opo_type: &str) -> Option<&'static str> {
    KINDS
        .iter()
        .find(|(t, _, _)| *t == opo_type)
        .map(|(_, kind, _)| *kind)
}

/// What the kind `kind` takes from its style.
fn takes(kind: &str) -> Option<Takes> {
    KINDS
        .iter()
        .find(|(_, k, _)| *k == kind)
        .map(|(_, _, takes)| *takes)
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
        from_style: Vec::new(),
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
    from_style: Vec<String>,
}

impl Refresh {
    fn is_empty(&self) -> bool {
        self.values.is_empty() && self.style.is_none()
    }
}

/// The values `record` gives an object of its kind when it takes the style: for a size kind, the
/// named size's width and depth and the values taken from the style; for a wall or slab, its
/// layers; for an opening, its values. `object` is read only for a slab's own layers.
fn given_by_style(
    record: &ObjectStyle,
    size: Option<&str>,
    object: &curva_document::opo::OpoObject,
) -> Vec<(String, Value)> {
    match takes(&record.kind) {
        Some(Takes::Size) => {
            match size.and_then(|name| record.sizes.iter().find(|z| z.name == name)) {
                Some(size) => {
                    let mut given = vec![
                        ("width".to_owned(), json!(size.width / crate::convert::MM)),
                        ("depth".to_owned(), json!(size.height / crate::convert::MM)),
                    ];
                    given.extend(crate::members::taken_from_style(record, Some(size)));
                    given
                }
                None => Vec::new(),
            }
        }
        Some(Takes::Layers) => {
            let own = if record.kind == "slab" {
                crate::slabs::read_style(&object.values).own
            } else {
                Default::default()
            };
            vec![("layers".to_owned(), crate::slabs::layers_of(record, &own))]
        }
        Some(Takes::Opening(_)) => record
            .values
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
        None => Vec::new(),
    }
}

/// Whether the person typed `key` on `object`: the object has a value of its own for it, which
/// its style does not give. A typed value stays when the style changes.
fn is_typed(
    member: &StyleRef,
    object: &curva_document::opo::OpoObject,
    key: &str,
) -> bool {
    object.values.contains_key(key) && !member.from_style.iter().any(|k| k == key)
}

/// What the member `object` must change to follow `record`, its style, for `kind`.
fn refresh_of(
    kind: &str,
    record: &ObjectStyle,
    object: &curva_document::opo::OpoObject,
) -> Refresh {
    let mut refresh = Refresh::default();
    if takes(kind) == Some(Takes::Size) {
        let Some(member) = object.style.as_ref() else {
            return refresh;
        };
        let Some(size_name) = member.size.as_deref() else {
            return refresh;
        };
        if !record.sizes.iter().any(|z| z.name == size_name) {
            refresh.style = Some(StyleRef {
                from_style: Vec::new(),
                name: record.name.clone(),
                size: None,
            });
            return refresh;
        }
        for (key, value) in given_by_style(record, Some(size_name), object) {
            if is_typed(member, object, &key) {
                continue;
            }
            if object.values.get(&key) != Some(&value) {
                refresh.values.push((key.clone(), value));
            }
            refresh.from_style.push(key);
        }
    }
    if let Some(Takes::Opening(names)) = takes(kind) {
        let Some(member) = object.style.as_ref() else {
            return refresh;
        };
        for (key, value) in &record.values {
            let typed = object.values.contains_key(key) && !member.from_style.contains(key);
            if !typed && object.values.get(key) != Some(value) {
                refresh.values.push((key.clone(), value.clone()));
            }
        }
        refresh.from_style = record.values.keys().cloned().collect();
        let Some(size_name) = member.size.as_deref() else {
            return refresh;
        };
        match record.sizes.iter().find(|z| z.name == size_name) {
            Some(size) => {
                for (name, mm) in names.iter().zip([size.width, size.height]) {
                    let value = json!(mm / crate::convert::MM);
                    if object.values.get(*name) != Some(&value) {
                        refresh.values.push(((*name).to_owned(), value));
                    }
                }
            }
            None => {
                refresh.style = Some(StyleRef {
                    from_style: Vec::new(),
                    name: record.name.clone(),
                    size: None,
                });
            }
        }
    }
    if takes(kind) == Some(Takes::Layers) {
        let typed = object.values.contains_key("layers")
            && !object
                .style
                .as_ref()
                .is_some_and(|m| m.from_style.iter().any(|k| k == "layers"));
        if !typed {
            let own = if kind == "slab" {
                crate::slabs::read_style(&object.values).own
            } else {
                Default::default()
            };
            let layers = crate::slabs::layers_of(record, &own);
            if object.values.get("layers") != Some(&layers) {
                refresh.values.push(("layers".to_owned(), layers));
            }
            refresh.from_style = vec!["layers".to_owned()];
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
        let from_style = refresh.from_style;
        doc.edit_opo_by_style_unrecorded(id, |object| {
            for (key, value) in refresh.values {
                object.values.insert(key, value);
            }
            if let Some(style) = refresh.style {
                object.style = Some(style);
            }
            if let Some(member) = object.style.as_mut() {
                member.from_style = from_style;
            }
        });
        changed += 1;
    }
    changed
}

/// Marks the values a member took from its style before the style kept a record of them. A member
/// with no record gets, as its style's, each value equal to what its style gives now; any other
/// value stays the person's. It runs before the style changes, so the values still match the style.
/// The caller records the change.
fn adopt_untracked(doc: &mut Document, style: &str) {
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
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
        if member.name != style || !member.from_style.is_empty() {
            continue;
        }
        let Some(record) = doc
            .object_styles()
            .iter()
            .find(|s| s.kind == kind && s.name == style)
            .cloned()
        else {
            continue;
        };
        let keys: Vec<String> = given_by_style(&record, member.size.as_deref(), object)
            .into_iter()
            .filter(|(key, value)| object.values.get(key) == Some(value))
            .map(|(key, _)| key)
            .collect();
        if keys.is_empty() {
            continue;
        }
        doc.edit_opo_by_style_unrecorded(id, |object| {
            if let Some(member) = object.style.as_mut() {
                member.from_style = keys;
            }
        });
    }
}

/// Changes a style with `edit`, and brings every member that uses it up to the style, as one undo
/// step: one undo takes the edit and every member's change back. Returns how many members changed.
pub fn change_style(doc: &mut Document, name: &str, edit: impl FnOnce(&mut Document)) -> usize {
    let before = doc.state().clone();
    adopt_untracked(doc, name);
    edit(doc);
    let changed = refresh_members(doc, name);
    doc.record_change(before);
    changed
}

/// Links a new object to `record`, a style of its kind: each value the style holds is the object's
/// unless the person typed that key, and the keys the style supplies are marked as the style's, so
/// they follow it later. `size` is the named size the object takes, if any. Used by every command
/// that takes a style when it draws an object.
pub fn take_style(
    object: &mut curva_document::opo::OpoObject,
    record: &ObjectStyle,
    size: Option<&str>,
    typed: &[&str],
) {
    // What the style can give, that the person did not type, is replaced by the style's: the
    // command's own defaults for those keys go first.
    let mut gives: Vec<String> = record.values.keys().cloned().collect();
    gives.extend(given_by_style(record, size, object).into_iter().map(|(key, _)| key));
    if !record.layers.is_empty() {
        gives.push("layers".to_owned());
    }
    for key in gives.iter().filter(|key| !typed.contains(&key.as_str())) {
        object.values.remove(key);
    }
    object.style = Some(StyleRef {
        name: record.name.clone(),
        size: size.map(str::to_owned),
        from_style: Vec::new(),
    });
    let refresh = refresh_of(&record.kind, record, object);
    let mut supplied = Vec::new();
    for (key, value) in refresh.values {
        if typed.contains(&key.as_str()) {
            continue;
        }
        object.values.insert(key.clone(), value);
        supplied.push(key);
    }
    match refresh.style {
        Some(style) => object.style = Some(style),
        None => {
            if let Some(member) = object.style.as_mut() {
                member.from_style = supplied;
            }
        }
    }
}

/// Renames style `from` of `kind` to `to`, and the name on every object of that kind that uses it.
/// Returns how many objects were renamed, or `None` when there is no style `from`, or `to` is the
/// name of another style of the kind. The caller records the change once, so one undo takes the
/// rename and every object's name back.
pub fn rename_style(doc: &mut Document, kind: &str, from: &str, to: &str) -> Option<usize> {
    let to = to.trim();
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

/// Why a style could not be deleted.
#[derive(Debug, PartialEq, Eq)]
pub enum DeleteError {
    /// Members use the style and no other style was picked to take them: how many use it.
    InUse(usize),
    /// The style picked to take the members is not another style of the kind, or does not exist.
    NoReplacement(String),
    /// There is no style of that kind and name.
    NoSuchStyle,
}

/// Deletes the style `name` of `kind`. A style no member uses just goes. A style members use goes
/// only when `replace` names another style of the kind: its members move to that style, the values
/// the deleted style gave them go, and the other style gives its own. One undo takes the whole
/// change back. Returns how many members moved.
pub fn delete_style(
    doc: &mut Document,
    kind: &str,
    name: &str,
    replace: Option<&str>,
) -> Result<usize, DeleteError> {
    let exists = |doc: &Document, style: &str| {
        doc.object_styles()
            .iter()
            .any(|s| s.kind == kind && s.name == style)
    };
    if !exists(doc, name) {
        return Err(DeleteError::NoSuchStyle);
    }
    let users: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .map(|o| o.id)
        .filter(|&id| {
            doc.opo_object(id).is_some_and(|o| {
                style_kind(&o.opo_type) == Some(kind)
                    && o.style.as_ref().is_some_and(|m| m.name == name)
            })
        })
        .collect();
    if !users.is_empty() {
        match replace {
            None => return Err(DeleteError::InUse(users.len())),
            Some(other) if other == name || !exists(doc, other) => {
                return Err(DeleteError::NoReplacement(other.to_owned()));
            }
            Some(_) => {}
        }
    }
    let before = doc.state().clone();
    if let Some(other) = replace.filter(|_| !users.is_empty()) {
        for &id in &users {
            doc.edit_opo_unrecorded(id, |object| {
                let size = object.style.as_ref().and_then(|m| m.size.clone());
                object.style = Some(StyleRef {
                    name: other.to_owned(),
                    size,
                    from_style: Vec::new(),
                });
            });
        }
        refresh_members(doc, other);
    }
    doc.remove_object_style(kind, name);
    doc.record_change(before);
    Ok(users.len())
}
