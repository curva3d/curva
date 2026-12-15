//! What the further pieces of an object keep when a command splits it into several.

use super::{Derived, Made};
use curva_document::Document;

/// A name and an own colour.
type Look = (String, Option<[f32; 3]>);

/// For each derived object, the name and colour it takes: its source's, when the source stays as
/// one of the pieces (it is replaced in the same run), as Rhino 8 gives every piece of a split
/// mesh them (curva3d/curva#1063). Read before anything changes.
pub(super) fn piece_looks(doc: &Document, made: &Made) -> Vec<Option<Look>> {
    let objects = &doc.state().objects;
    made.derived
        .iter()
        .map(|d| {
            made.replace
                .iter()
                .any(|(id, _)| *id == d.from)
                .then_some(d.from)
        })
        .map(|from| {
            let source = objects.iter().find(|o| Some(o.id) == from)?;
            Some((source.name.clone(), source.colour))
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
        if let Some((name, colour)) = look {
            doc.rename(&[id], &name);
            doc.set_colour(&[id], colour);
        }
        if let Some(history) = derived.history {
            doc.record_recipe(id, history);
        }
        id
    })
    .collect()
}
