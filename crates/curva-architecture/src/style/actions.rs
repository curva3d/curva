//! The style actions the Styles panel takes, each one undo step: a new style from an object, a
//! duplicate, a rename, a changed size, the assignment of objects to a style, going back to the
//! style's values, and a delete that is refused while objects use the style (or moves them to
//! another style first). Every member of a style follows its style's change, except a value the
//! person typed on it, which stays (see `members::change_style`).
//!
//! Only the size kinds (columns and beams) are handled here; the layered kinds come with their own
//! actions. The commands that call these are the Styles commands.

use super::members::{change_style, refresh_members, rename_style};
use crate::convert::MM;
use curva_document::opo::StyleRef;
use curva_document::{Document, ObjectSize, ObjectStyle, Shape};
use std::collections::BTreeMap;

/// The name of the one size a style made from an object gets.
pub const FIRST_SIZE: &str = "Size 1";

/// Why an action was refused. A refused action changes nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum ActionError {
    /// The name is blank.
    Blank,
    /// A style of that kind already has the name.
    NameTaken(String),
    /// No style of that kind has the name, or the replacement is missing.
    NoSuchStyle(String),
    /// The style has no size of that name.
    NoSuchSize(String),
    /// No object of that id, or one that takes no style.
    NotSizeObject(u64),
    /// The style is used by this many objects, and no replacement was given.
    InUse { name: String, users: usize },
}

/// The style kind a member of OPO type takes its named size from; `None` for other objects.
#[must_use]
pub fn size_kind(opo_type: &str) -> Option<&'static str> {
    match opo_type {
        crate::members::COLUMN_TYPE => Some("column"),
        crate::members::BEAM_TYPE => Some("beam"),
        _ => None,
    }
}

/// The ids of the objects of `kind` that use style `name`.
#[must_use]
pub fn users_of(doc: &Document, kind: &str, name: &str) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .filter(|o| match &o.shape {
            Shape::Opo(x) => {
                size_kind(&x.opo_type) == Some(kind)
                    && x.style.as_ref().is_some_and(|s| s.name == name)
            }
            _ => false,
        })
        .map(|o| o.id)
        .collect()
}

fn exists(doc: &Document, kind: &str, name: &str) -> bool {
    doc.object_styles()
        .iter()
        .any(|s| s.kind == kind && s.name == name)
}

/// Runs `action` as one undo step, and returns what it did.
fn step<R>(doc: &mut Document, action: impl FnOnce(&mut Document) -> R) -> R {
    doc.one_undo_step(action)
}

/// A new style of the kind of object `id`, made from its own width and depth, and the object takes
/// it. The style's one size is `FIRST_SIZE`.
///
/// # Errors
///
/// When the name is blank or taken, or the object takes no size.
pub fn new_from_object(doc: &mut Document, id: u64, name: &str) -> Result<(), ActionError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ActionError::Blank);
    }
    let Some(object) = doc.opo_object(id).cloned() else {
        return Err(ActionError::NotSizeObject(id));
    };
    let Some(kind) = size_kind(&object.opo_type) else {
        return Err(ActionError::NotSizeObject(id));
    };
    if exists(doc, kind, name) {
        return Err(ActionError::NameTaken(name.to_owned()));
    }
    let metres = |key: &str| {
        object
            .values
            .get(key)
            .and_then(|v| v.as_f64())
            .unwrap_or(0.3)
    };
    let style = ObjectStyle {
        kind: kind.to_owned(),
        name: name.to_owned(),
        sizes: vec![ObjectSize {
            name: FIRST_SIZE.to_owned(),
            width: metres("width") * MM,
            height: metres("depth") * MM,
            values: BTreeMap::new(),
        }],
        layers: Vec::new(),
        next_layer_id: 0,
        values: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    step(doc, |doc| {
        doc.add_object_style(style);
        doc.edit_opo(id, |o| {
            o.style = Some(StyleRef {
                name: name.to_owned(),
                size: Some(FIRST_SIZE.to_owned()),
            });
        });
        refresh_members(doc, name);
    });
    Ok(())
}

/// A copy of style `from`, named `to`, with the same sizes. Nothing is assigned to it.
///
/// # Errors
///
/// When `to` is blank or taken, or `from` does not exist.
pub fn duplicate(doc: &mut Document, kind: &str, from: &str, to: &str) -> Result<(), ActionError> {
    let to = to.trim();
    if to.is_empty() {
        return Err(ActionError::Blank);
    }
    let Some(source) = doc
        .object_styles()
        .iter()
        .find(|s| s.kind == kind && s.name == from)
        .cloned()
    else {
        return Err(ActionError::NoSuchStyle(from.to_owned()));
    };
    if exists(doc, kind, to) {
        return Err(ActionError::NameTaken(to.to_owned()));
    }
    let copy = ObjectStyle {
        name: to.to_owned(),
        ..source
    };
    step(doc, |doc| {
        doc.add_object_style(copy);
    });
    Ok(())
}

/// Renames style `from` to `to`, and every member that uses it. Returns how many members changed.
///
/// # Errors
///
/// When `to` is blank or taken, or `from` does not exist.
pub fn rename(doc: &mut Document, kind: &str, from: &str, to: &str) -> Result<usize, ActionError> {
    let to = to.trim();
    if to.is_empty() {
        return Err(ActionError::Blank);
    }
    if !exists(doc, kind, from) {
        return Err(ActionError::NoSuchStyle(from.to_owned()));
    }
    if from != to && exists(doc, kind, to) {
        return Err(ActionError::NameTaken(to.to_owned()));
    }
    Ok(step(doc, |doc| {
        rename_style(doc, kind, from, to).unwrap_or(0)
    }))
}

/// Changes size `size` of style `name` to `width` by `height` (millimetres). Every member of the
/// style follows, except a value it was given by hand.
///
/// # Errors
///
/// When the style or the size does not exist.
pub fn change_size(
    doc: &mut Document,
    kind: &str,
    name: &str,
    size: &str,
    width: f64,
    height: f64,
) -> Result<(), ActionError> {
    let Some(style) = doc
        .object_styles()
        .iter()
        .find(|s| s.kind == kind && s.name == name)
    else {
        return Err(ActionError::NoSuchStyle(name.to_owned()));
    };
    if !style.sizes.iter().any(|z| z.name == size) {
        return Err(ActionError::NoSuchSize(size.to_owned()));
    }
    step(doc, |doc| {
        change_style(doc, kind, name, |s| {
            if let Some(z) = s.sizes.iter_mut().find(|z| z.name == size) {
                z.width = width;
                z.height = height;
            }
        });
    });
    Ok(())
}

/// Makes each object in `ids` of `kind` take style `name` (and its size `size`, when given).
/// Returns how many objects took it.
///
/// # Errors
///
/// When the style does not exist.
pub fn assign(
    doc: &mut Document,
    ids: &[u64],
    kind: &str,
    name: &str,
    size: Option<&str>,
) -> Result<usize, ActionError> {
    if !exists(doc, kind, name) {
        return Err(ActionError::NoSuchStyle(name.to_owned()));
    }
    let taking: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|id| {
            doc.opo_object(*id)
                .is_some_and(|o| size_kind(&o.opo_type) == Some(kind))
        })
        .collect();
    step(doc, |doc| {
        for &id in &taking {
            doc.edit_opo(id, |o| {
                o.style = Some(StyleRef {
                    name: name.to_owned(),
                    size: size.map(str::to_owned),
                });
            });
        }
        refresh_members(doc, name);
    });
    Ok(taking.len())
}

/// Takes the typed width and depth off each object in `ids`, so it shows its style's values again.
/// Returns how many objects changed.
pub fn back_to_style(doc: &mut Document, ids: &[u64]) -> usize {
    let mut names: Vec<(String, String)> = Vec::new();
    let mut changed = 0;
    step(doc, |doc| {
        for &id in ids {
            let Some(object) = doc.opo_object(id).cloned() else {
                continue;
            };
            let Some(kind) = size_kind(&object.opo_type) else {
                continue;
            };
            let Some(member) = object.style.as_ref() else {
                continue;
            };
            if !object.values.contains_key("width") && !object.values.contains_key("depth") {
                continue;
            }
            names.push((kind.to_owned(), member.name.clone()));
            doc.edit_opo(id, |o| {
                o.values.remove("width");
                o.values.remove("depth");
            });
            changed += 1;
        }
        names.sort();
        names.dedup();
        for (_, name) in &names {
            refresh_members(doc, name);
        }
    });
    changed
}

/// Deletes style `name` of `kind`. While objects use it, the delete is refused, with how many, unless
/// `replace` names another style of the kind: then those objects take it first (its first size),
/// and the delete goes through. Returns how many objects were moved.
///
/// # Errors
///
/// When the style does not exist, the replacement does not, or objects use the style and no
/// replacement is given.
pub fn delete(
    doc: &mut Document,
    kind: &str,
    name: &str,
    replace: Option<&str>,
) -> Result<usize, ActionError> {
    if !exists(doc, kind, name) {
        return Err(ActionError::NoSuchStyle(name.to_owned()));
    }
    let users = users_of(doc, kind, name);
    let replacement = if users.is_empty() {
        None
    } else {
        let Some(to) = replace else {
            return Err(ActionError::InUse {
                name: name.to_owned(),
                users: users.len(),
            });
        };
        if to == name || !exists(doc, kind, to) {
            return Err(ActionError::NoSuchStyle(to.to_owned()));
        }
        let first_size = doc
            .object_styles()
            .iter()
            .find(|s| s.kind == kind && s.name == to)
            .and_then(|s| s.sizes.first().map(|z| z.name.clone()));
        Some((to, first_size))
    };
    Ok(step(doc, |doc| {
        let moved = match &replacement {
            Some((to, size)) => assign(doc, &users, kind, to, size.as_deref()).unwrap_or(0),
            None => 0,
        };
        doc.remove_object_style(kind, name);
        moved
    }))
}
