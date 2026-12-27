//! A ramp's copy: its flights and landings, made from its path and its settings the way a slab's
//! copy is made. The path is in model units; the settings are in millimetres, so they are scaled to
//! the model before the bodies are made.

use crate::ramp_object::{self, Values};
use crate::ramp_plan;
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, PATH, Rebuilt};
use curva_document::{Document, Shape};
use curva_kernel::Point;

/// Rebuilds each ramp in `ids`: its copy goes to `out`, and a ramp that cannot be built goes to
/// `failed` with its reason.
pub(crate) fn rebuild_each(
    doc: &Document,
    ids: &[u64],
    unit: f64,
    out: &mut Vec<Rebuilt>,
    failed: &mut Vec<(Vec<u64>, String)>,
) {
    for &id in ids {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        let text_height = doc
            .annotation_style(doc.current_annotation_style())
            .text_height;
        match rebuild(id, object, unit, text_height) {
            Ok(made) => out.push(made),
            Err(reason) => failed.push((vec![id], reason)),
        }
    }
}

/// A ramp object's copy, as the document keeps it.
fn rebuild(id: u64, object: &OpoObject, unit: f64, text_height: f64) -> Result<Rebuilt, String> {
    let path: Vec<Point> = object
        .inputs
        .get(PATH)
        .cloned()
        .ok_or_else(|| format!("ramp {id} has no path"))?;
    let values = scaled(&object.values, unit);
    let bodies = match ramp_object::bodies_of(&values, &path) {
        Some(Ok(bodies)) => bodies,
        Some(Err(error)) => return Err(error.to_string()),
        None => return Err(format!("ramp {id} has no run, or a setting is missing")),
    };
    Ok(Rebuilt {
        object: id,
        key: format!("ramp {id}"),
        shapes: Some(bodies.into_iter().map(Shape::Body).collect()),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: Some(ramp_plan::plan_of(&values, &path, text_height)),
    })
}

/// The settings in model units: each length, given in millimetres, divided by the model's
/// millimetres per unit.
fn scaled(values: &Values, unit: f64) -> Values {
    let mut out = values.clone();
    for key in [
        "width",
        "thickness",
        "rise",
        "landing_every",
        "landing_length",
    ] {
        if let Some(mm) = ramp_object::number(values, key) {
            out.insert(key.to_owned(), serde_json::json!(mm / unit));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_are_scaled_to_the_model_unit() {
        let values = ramp_object::new_values(1200.0, 150.0, 3000.0);
        let metres = scaled(&values, 1000.0);
        assert!((ramp_object::number(&metres, "width").unwrap() - 1.2).abs() < 1e-12);
        assert!((ramp_object::number(&metres, "rise").unwrap() - 3.0).abs() < 1e-12);
    }
}
