//! A ramp's copy: its flights and landings and its plan, made from its path and its settings the way
//! a slab's copy is made.

use crate::ramp_object::{RAMP_TYPE, Ramp};
use crate::ramp_plan;
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, PATH, Rebuilt};
use curva_document::{Document, Shape};

/// Rebuilds each ramp among `ids`: its copy goes to `out`, and a ramp that cannot be built goes to
/// `failed` with its reason.
pub(crate) fn rebuild_each(
    doc: &Document,
    ids: &[u64],
    unit: f64,
    out: &mut Vec<Rebuilt>,
    failed: &mut Vec<(Vec<u64>, String)>,
) {
    let style = doc.annotation_style(doc.current_annotation_style());
    for &id in ids {
        let Some(object) = doc.opo_object(id).filter(|o| o.opo_type == RAMP_TYPE) else {
            continue;
        };
        match rebuild(id, object, unit, style.text_height) {
            Ok(made) => out.push(made),
            Err(reason) => failed.push((vec![id], reason)),
        }
    }
}

/// A ramp object's copy, as the document keeps it.
fn rebuild(id: u64, object: &OpoObject, unit: f64, text_height: f64) -> Result<Rebuilt, String> {
    let path = object
        .inputs
        .get(PATH)
        .ok_or_else(|| format!("ramp {id} has no path"))?;
    let ramp = Ramp::of(&object.values, unit);
    let bodies = ramp.bodies(path).map_err(|error| error.to_string())?;
    if bodies.is_empty() {
        return Err(format!("ramp {id} has no run"));
    }
    Ok(Rebuilt {
        object: id,
        key: format!("ramp {id}"),
        shapes: Some(bodies.into_iter().map(Shape::Body).collect()),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: Some(ramp_plan::plan_of(&ramp, path, text_height)),
    })
}
