//! What the pieces of an object keep when a command splits it into several.

use super::{Derived, Made};
use curva_document::{Document, Shape};
use std::collections::BTreeMap;

/// A name, an own colour and user text.
pub(super) struct Look {
    name: String,
    colour: Option<[f32; 3]>,
    user_text: BTreeMap<String, String>,
}

/// For each derived object, what it takes from its source, when it is one piece of it: the source
/// stays as another piece (it is replaced in the same run), or goes and two or more are made from
/// it. As measured in Rhino 8, the pieces of MeshSplit, SplitDisjointMesh and Explode keep the
/// name, colour and user text (curva3d/curva#1063, #869). Read before anything changes.
pub(super) fn piece_looks(doc: &Document, made: &Made) -> Vec<Option<Look>> {
    let objects = &doc.state().objects;
    let split = |from: u64| {
        made.replace.iter().any(|(id, _)| *id == from)
            || (made.remove.contains(&from)
                && (made.derived.iter().filter(|d| d.from == from).count() > 1
                    // An OPO object taken apart (Explode) keeps its look even as one solid.
                    || objects
                        .iter()
                        .any(|o| o.id == from && matches!(o.shape, Shape::Opo(_)))))
    };
    made.derived
        .iter()
        .map(|d| {
            let source = objects.iter().find(|o| o.id == d.from && split(d.from))?;
            Some(Look {
                name: source.name.clone(),
                colour: source.colour,
                user_text: source.user_text.clone(),
            })
        })
        .collect()
}

/// Adds the derived objects, each on its layer with its look and history, and returns their ids.
pub(super) fn add_derived(
    doc: &mut Document,
    derived: Vec<Derived>,
    layers: Vec<Option<u64>>,
    looks: Vec<Option<Look>>,
) -> Vec<u64> {
    let each = derived.into_iter().zip(layers).zip(looks);
    each.map(|((derived, layer), look)| {
        let id = doc.add_shape_on(derived.shape, layer);
        doc.carry_detail(derived.from, id);
        if let Some(look) = look {
            doc.rename(&[id], &look.name);
            doc.set_colour(&[id], look.colour);
            for (key, value) in &look.user_text {
                doc.set_user_text(&[id], key, value);
            }
        }
        if let Some(history) = derived.history {
            doc.record_recipe(id, history);
        }
        id
    })
    .collect()
}

/// Re-hosts each opening on the object it names, at its new distance along it.
pub(super) fn rehost(
    doc: &mut Document,
    moves: Vec<(crate::recipe::Target, u64, f64)>,
    added: &[u64],
) {
    for (target, opening, distance) in moves {
        let wall = match target {
            crate::recipe::Target::Kept(id) => id,
            crate::recipe::Target::Added(index) => match added.get(index) {
                Some(&id) => id,
                None => continue,
            },
        };
        doc.edit_opo(opening, |o| {
            if let Some(host) = o.host {
                o.host = Some(curva_document::opo::Host {
                    wall,
                    distance,
                    at: None,
                    ..host
                });
            }
        });
    }
}

/// Puts runs of `added` in new groups, these many in each.
pub(super) fn group_runs(doc: &mut Document, added: &[u64], counts: &[usize]) {
    let mut rest = added;
    for &count in counts {
        let (group, after) = rest.split_at(count.min(rest.len()));
        // Rhino leaves one object on its own out of any group.
        if group.len() > 1 {
            doc.group(group);
        }
        rest = after;
    }
}

/// Whether an object is a wall, which a step that takes curves or walls may pick.
pub(super) fn is_wall(object: &curva_document::Object) -> bool {
    matches!(&object.shape, curva_document::Shape::Opo(opo) if opo.opo_type == curva_architecture::walls::WALL_TYPE)
}

/// Whether a click at `at` is on a wall's path, within the reach a pick has.
pub(super) fn on_a_wall(doc: &curva_document::Document, at: curva_kernel::Point) -> bool {
    crate::commands::wall_point_at(doc, at, crate::commands::WALL_PICK_REACH).is_some()
}

/// What a number option's value is measured in, written after it in the prompt: a length is in
/// the model's unit, as the wall's Height is, and any other number has none.
pub(super) fn value_suffix<R: crate::recipe::Recipe>(
    doc: &curva_document::Document,
    name: &str,
) -> &'static str {
    let length = R::OPTIONS
        .iter()
        .any(|o| o.name == name && o.kind.is_length());
    if length {
        curva_document::Measure::length(doc.state().unit).suffix()
    } else {
        ""
    }
}
