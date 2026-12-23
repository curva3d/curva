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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ifc::export;
    use crate::roofs::ROOF_TYPE;
    use curva_document::Document;
    use serde_json::json;

    #[test]
    fn a_gable_roof_is_an_ifcroof_with_its_slope_overhang_and_quantities() {
        let mut doc = Document::default();
        let outline = vec![
            [0.0, 0.0, 3000.0],
            [6000.0, 0.0, 3000.0],
            [6000.0, 4000.0, 3000.0],
            [0.0, 4000.0, 3000.0],
        ];
        let mut roof = OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, outline);
        roof.values.insert("form".to_owned(), json!("gable"));
        roof.values.insert("slope".to_owned(), json!(30.0));
        roof.values.insert("overhang".to_owned(), json!(0.3));
        doc.add_opo(roof);
        let bytes = export(&doc, "2026-12-23T00:00:00").expect("exports").bytes;
        let text = String::from_utf8(bytes).expect("text");
        assert_eq!(text.matches("IFCROOF(").count(), 1, "one roof");
        assert!(text.contains("GABLE_ROOF"));
        assert!(text.contains("SlopeDegrees"), "the slope, in degrees");
        assert!(text.contains("IFCREAL(30."), "the slope value");
        assert!(
            !text.contains("Pset_RoofCommon"),
            "no slope in a standard set"
        );
        assert!(
            text.contains("IFCLENGTHMEASURE(300"),
            "the overhang in millimetres"
        );
        assert!(text.contains("Qto_RoofBaseQuantities"));
        assert!(text.contains("Curva_RoofCommon"));
    }
}
