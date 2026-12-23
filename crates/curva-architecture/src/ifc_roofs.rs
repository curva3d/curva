//! A roof as the IFC export writes it: its solids in the model's unit, with its form, slope and
//! overhang read from its settings.

use curva_document::opo::{BOUNDARY, OpoObject};
use curva_ifc::Roof;
use curva_kernel::Point;
use serde_json::Value;

use crate::roof_overhang::OVERHANG_KEY;
use crate::roofs::{self, DEFAULT_SLOPE};
use crate::slabs;

/// The IFC predefined type of a roof of this form.
fn predefined(form: &str) -> &'static str {
    match form {
        "gable" => "GABLE_ROOF",
        "hip" => "HIP_ROOF",
        "shed" => "SHED_ROOF",
        "flat" => "FLAT_ROOF",
        _ => "NOTDEFINED",
    }
}

/// The roof `o` with its solids and settings, in `unit_mm` millimetres per model unit.
pub(crate) fn roof_of(o: &OpoObject, id: u64, unit_mm: f64) -> Result<Roof, String> {
    let corners = o
        .inputs
        .get(BOUNDARY)
        .ok_or_else(|| format!("roof {id} has no outline"))?;
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| o.inputs.get(&slabs::hole(n)).cloned())
        .collect();
    let bodies = roofs::solids(corners, &holes, &o.values, unit_mm).map_err(|e| e.to_string())?;
    let form = o
        .values
        .get("form")
        .and_then(Value::as_str)
        .unwrap_or("gable");
    let slope = o
        .values
        .get("slope")
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_SLOPE);
    let overhang = o
        .values
        .get(OVERHANG_KEY)
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    Ok(Roof {
        name: format!("Roof {id}"),
        predefined: predefined(form),
        slope_deg: slope,
        overhang_m: overhang,
        bodies,
        to_mm: unit_mm,
        elevation_mm: 0.0,
    })
}
