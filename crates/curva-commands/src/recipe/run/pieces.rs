//! What the pieces of an object keep when a command splits it into several.

use super::{Derived, Made};
use curva_document::Document;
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
                && made.derived.iter().filter(|d| d.from == from).count() > 1)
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
    // (the object each copy was made from, the copy), for the copies that follow their wall.
    let mut made: Vec<(u64, u64)> = Vec::new();
    let ids: Vec<u64> = each
        .map(|((derived, layer), look)| {
            let id = doc.add_shape_on(derived.shape, layer);
            made.push((derived.from, id));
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
        .collect();
    follow_copied_walls(doc, &made);
    ids
}

/// A copied opening whose wall was copied in the same change goes into that copy, at the same
/// distance along it: the copies are moved or copied as a whole, so the wall's path is the same.
fn follow_copied_walls(doc: &mut Document, made: &[(u64, u64)]) {
    for &(_, id) in made {
        let Some(host) = doc.opo_object(id).and_then(|opo| opo.host) else {
            continue;
        };
        let Some(&(_, wall)) = made.iter().find(|(from, _)| *from == host.wall) else {
            continue;
        };
        doc.edit_opo(id, |opo| {
            opo.host = Some(curva_document::opo::Host { wall, ..host })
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

/// Sets whether a wall reaches the level above, on its level.
pub(super) fn set_reach(doc: &mut Document, wall: u64, reaches: bool) {
    doc.edit_opo(wall, |o| {
        if let Some(level) = o.level.as_mut() {
            level.reaches_above = reaches;
        }
    });
}
