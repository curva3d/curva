//! The style actions the Styles panel takes, each one undo step: a new style from an object, a
//! duplicate, a rename, a changed size, layer edits, the assignment of objects to a style, going back
//! to the style's values, and a delete that is refused while objects use the style (or moves them to
//! another style first). Every member of a style follows its style's change, except a value the
//! person typed on it, which stays.
//!
//! The kinds: columns and beams take a named size; walls and slabs take the style's layers (their
//! build-up, from the inside out) and the line they are drawn on. A member's own `layers` (or own
//! width and depth) are the values the person typed; a member that holds none takes the style's.

use super::members::{change_style, refresh_members, rename_style};
use crate::convert::MM;
use curva_document::opo::StyleRef;
use curva_document::{Document, ObjectLayer, ObjectSize, ObjectStyle, Shape};
use serde_json::Value;
use std::collections::BTreeMap;

/// The name of the one size a style made from a column or beam gets.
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
    /// The style has no layer with that id.
    NoSuchLayer(u32),
    /// No object of that id, or one that takes no style.
    NotStyled(u64),
    /// The style is used by this many objects, and no replacement was given.
    InUse { name: String, users: usize },
}

/// The style kind a member of OPO type takes its values from; `None` for other objects.
#[must_use]
pub fn member_kind(opo_type: &str) -> Option<&'static str> {
    match opo_type {
        crate::members::COLUMN_TYPE => Some("column"),
        crate::members::BEAM_TYPE => Some("beam"),
        crate::walls::WALL_TYPE => Some("wall"),
        crate::slabs::SLAB_TYPE => Some("slab"),
        _ => None,
    }
}

/// Whether a kind takes layers (walls and slabs) rather than named sizes.
#[must_use]
pub fn is_layered(kind: &str) -> bool {
    kind == "wall" || kind == "slab"
}

/// The values a member holds itself when the person typed them: a member with one of these keeps
/// it when its style changes, and a member taking its style by hand drops them.
fn typed_keys(kind: &str) -> &'static [&'static str] {
    if is_layered(kind) {
        &["layers", "location_line"]
    } else {
        &["width", "depth"]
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
                member_kind(&x.opo_type) == Some(kind)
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

/// The layers an object holds in OPO's form (from the inside out), as a style's layers.
fn layers_of_values(values: &serde_json::Map<String, Value>) -> Vec<ObjectLayer> {
    let Some(list) = values.get("layers").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .enumerate()
        .map(|(i, layer)| ObjectLayer {
            id: u32::try_from(i + 1).unwrap_or(u32::MAX),
            thickness: layer["thickness"].as_f64().unwrap_or(0.0),
            function: layer["function"].as_str().unwrap_or("").to_owned(),
            core: layer["core"].as_bool().unwrap_or(false),
            material: layer["material"].as_str().map(str::to_owned),
        })
        .collect()
}

/// A new style of the kind of object `id`, made from the object's own values: a column's or beam's
/// width and depth as its one size, a wall's or slab's layers and location line. The object takes
/// it.
///
/// # Errors
///
/// When the name is blank or taken, or the object takes no style.
pub fn new_from_object(doc: &mut Document, id: u64, name: &str) -> Result<(), ActionError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ActionError::Blank);
    }
    let Some(object) = doc.opo_object(id).cloned() else {
        return Err(ActionError::NotStyled(id));
    };
    let Some(kind) = member_kind(&object.opo_type) else {
        return Err(ActionError::NotStyled(id));
    };
    if exists(doc, kind, name) {
        return Err(ActionError::NameTaken(name.to_owned()));
    }
    let (sizes, layers, values, size_name) = if is_layered(kind) {
        let layers = layers_of_values(&object.values);
        let mut values = BTreeMap::new();
        if let Some(line) = object.values.get("location_line") {
            values.insert("location_line".to_owned(), line.clone());
        }
        (Vec::new(), layers, values, None)
    } else {
        let metres = |key: &str| {
            object
                .values
                .get(key)
                .and_then(Value::as_f64)
                .unwrap_or(0.3)
        };
        let size = ObjectSize {
            name: FIRST_SIZE.to_owned(),
            width: metres("width") * MM,
            height: metres("depth") * MM,
            values: BTreeMap::new(),
        };
        (
            vec![size],
            Vec::new(),
            BTreeMap::new(),
            Some(FIRST_SIZE.to_owned()),
        )
    };
    let next_layer_id = u32::try_from(layers.len() + 1).unwrap_or(u32::MAX);
    let style = ObjectStyle {
        kind: kind.to_owned(),
        name: name.to_owned(),
        sizes,
        layers,
        next_layer_id,
        values,
        extra: BTreeMap::new(),
    };
    step(doc, |doc| {
        doc.add_object_style(style);
        doc.edit_opo(id, |o| {
            o.style = Some(StyleRef {
                name: name.to_owned(),
                size: size_name.clone(),
            });
            for key in typed_keys(kind) {
                o.values.remove(*key);
            }
        });
        refresh_members(doc, name);
        doc.refresh_history();
    });
    Ok(())
}

/// A copy of style `from`, named `to`, with the same sizes and layers. Nothing is assigned to it.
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
        doc.refresh_history();
    });
    Ok(())
}

/// Edits the layers of style `name` (a wall or slab style) with `change`, which gets the layers and
/// the next id. Every member of the style rebuilds with the new build-up.
fn edit_layers<R>(
    doc: &mut Document,
    kind: &str,
    name: &str,
    change: impl FnOnce(&mut Vec<ObjectLayer>, &mut u32) -> Result<R, ActionError>,
) -> Result<R, ActionError> {
    let Some(style) = doc
        .object_styles()
        .iter()
        .find(|s| s.kind == kind && s.name == name)
        .cloned()
    else {
        return Err(ActionError::NoSuchStyle(name.to_owned()));
    };
    let mut layers = style.layers;
    let mut next = style.next_layer_id;
    let outcome = change(&mut layers, &mut next)?;
    step(doc, |doc| {
        change_style(doc, kind, name, |s| {
            s.layers = layers;
            s.next_layer_id = next;
        });
        doc.refresh_history();
    });
    Ok(outcome)
}

/// Adds a layer to the outside of a wall or slab style, and returns its id.
///
/// # Errors
///
/// When the style does not exist.
pub fn add_layer(
    doc: &mut Document,
    kind: &str,
    name: &str,
    thickness: f64,
    function: &str,
    core: bool,
    material: Option<String>,
) -> Result<u32, ActionError> {
    edit_layers(doc, kind, name, |layers, next| {
        let id = *next;
        *next += 1;
        layers.push(ObjectLayer {
            id,
            thickness,
            function: function.to_owned(),
            core,
            material,
        });
        Ok(id)
    })
}

/// Removes layer `id` from a style.
///
/// # Errors
///
/// When the style or the layer does not exist.
pub fn remove_layer(
    doc: &mut Document,
    kind: &str,
    name: &str,
    id: u32,
) -> Result<(), ActionError> {
    edit_layers(doc, kind, name, |layers, _| {
        let before = layers.len();
        layers.retain(|l| l.id != id);
        if layers.len() == before {
            return Err(ActionError::NoSuchLayer(id));
        }
        Ok(())
    })
}

/// Moves layer `id` to position `to` (from the inside out, counting from 0).
///
/// # Errors
///
/// When the style or the layer does not exist.
pub fn move_layer(
    doc: &mut Document,
    kind: &str,
    name: &str,
    id: u32,
    to: usize,
) -> Result<(), ActionError> {
    edit_layers(doc, kind, name, |layers, _| {
        let Some(at) = layers.iter().position(|l| l.id == id) else {
            return Err(ActionError::NoSuchLayer(id));
        };
        let layer = layers.remove(at);
        layers.insert(to.min(layers.len()), layer);
        Ok(())
    })
}

/// Sets the thickness (metres) and material of layer `id`. A material of `None` leaves the layer
/// without one.
///
/// # Errors
///
/// When the style or the layer does not exist.
pub fn set_layer(
    doc: &mut Document,
    kind: &str,
    name: &str,
    id: u32,
    thickness: f64,
    material: Option<String>,
) -> Result<(), ActionError> {
    edit_layers(doc, kind, name, |layers, _| {
        let Some(layer) = layers.iter_mut().find(|l| l.id == id) else {
            return Err(ActionError::NoSuchLayer(id));
        };
        layer.thickness = thickness;
        layer.material = material;
        Ok(())
    })
}

/// Makes each object in `ids` of `kind` take style `name` (and its size `size`, when given). A wall
/// or slab drops the layers and location line it held by hand, so it takes the style's build-up.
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
                .is_some_and(|o| member_kind(&o.opo_type) == Some(kind))
        })
        .collect();
    step(doc, |doc| {
        for &id in &taking {
            doc.edit_opo(id, |o| {
                o.style = Some(StyleRef {
                    name: name.to_owned(),
                    size: size.map(str::to_owned),
                });
                if is_layered(kind) {
                    for key in typed_keys(kind) {
                        o.values.remove(*key);
                    }
                }
            });
        }
        refresh_members(doc, name);
        doc.refresh_history();
    });
    Ok(taking.len())
}

/// Takes what each object in `ids` holds by hand off it, so it shows its style again: a column's or
/// beam's own width and depth, a wall's or slab's own layers and location line. Returns how many
/// objects changed.
pub fn back_to_style(doc: &mut Document, ids: &[u64]) -> usize {
    let mut changed = 0;
    let mut names: Vec<String> = Vec::new();
    step(doc, |doc| {
        for &id in ids {
            let Some(object) = doc.opo_object(id).cloned() else {
                continue;
            };
            let Some(kind) = member_kind(&object.opo_type) else {
                continue;
            };
            let Some(member) = object.style.as_ref() else {
                continue;
            };
            if !typed_keys(kind)
                .iter()
                .any(|key| object.values.contains_key(*key))
            {
                continue;
            }
            names.push(member.name.clone());
            doc.edit_opo(id, |o| {
                for key in typed_keys(kind) {
                    o.values.remove(*key);
                }
            });
            changed += 1;
        }
        names.sort();
        names.dedup();
        for name in &names {
            refresh_members(doc, name);
        }
        doc.refresh_history();
    });
    changed
}

/// Deletes style `name` of `kind`. While objects use it, the delete is refused, with how many, unless
/// `replace` names another style of the kind: then those objects take it first (its first size),
/// and the delete goes through. Returns how many objects were moved. One undo step.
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
        doc.refresh_history();
        moved
    }))
}
