//! A slab's thickness, dragged up from its first corner on the shared module. The thickness is the
//! sum of its layers, shown in millimetres; a typed value changes the structural layer (the one
//! marked core) by the difference, so the finishes keep their thickness.

use crate::object_handles::{Anchor, ValueHandle};
use crate::wall_dimensions::thickness_mm;
use curva_document::opo::OpoObject;
use serde_json::{Value, json};

/// The slab's layers, if it keeps any.
fn layers(o: &OpoObject) -> Vec<Value> {
    o.values
        .get("layers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Reads the total thickness of a slab in millimetres.
fn read_thickness_mm(o: &OpoObject) -> f64 {
    thickness_mm(&layers(o))
}

/// Writes a slab's total thickness: the core layer takes the difference, so a finish keeps its own
/// thickness. A value that would leave the core under 10 mm is refused: the layers stay as they were.
fn write_thickness_mm(o: &mut OpoObject, mm: f64) {
    let mut layers = layers(o);
    let total = thickness_mm(&layers);
    let Some(core) = layers
        .iter_mut()
        .find(|l| l.get("core").and_then(Value::as_bool) == Some(true))
    else {
        return;
    };
    let current = core.get("thickness").and_then(Value::as_f64).unwrap_or(0.0);
    let next = current + (mm - total) / 1000.0;
    if next < 0.01 {
        return;
    }
    core["thickness"] = json!(next);
    o.values.insert("layers".to_owned(), Value::Array(layers));
}

/// Why a slab thickness would be refused: a core that would be under 10 mm.
fn refuse_thickness(o: &OpoObject, mm: f64) -> Option<&'static str> {
    let layers = layers(o);
    let total = thickness_mm(&layers);
    let core = layers
        .iter()
        .find(|l| l.get("core").and_then(Value::as_bool) == Some(true))?
        .get("thickness")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    (core + (mm - total) / 1000.0 < 0.01)
        .then_some("The core layer must stay at least 10 mm thick.")
}

/// The slab's thickness, up from its first corner, in millimetres.
pub(crate) const SLAB_THICKNESS: ValueHandle = ValueHandle {
    name: "slab thickness grip",
    label: "Thickness",
    unit: " mm",
    decimals: 0,
    anchor: Anchor::First,
    up: true,
    tracks: true,
    centred: false,
    angle: false,
    plan_angle: None,
    offset_mm: 0.0,
    px_per_1000: None,
    read: read_thickness_mm,
    write: write_thickness_mm,
    step: 10.0,
    min: 10.0,
    max: 2000.0,
    refuse: Some(refuse_thickness),
};

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::slabs::bare_concrete;

    fn slab(thickness_m: f64) -> OpoObject {
        let mut o = OpoObject::new("IfcSlab");
        o.values = bare_concrete("top", 0.0, thickness_m);
        o
    }

    /// A slab 200 mm thick reads 200 and a typed 300 is stored as 0.3 m in its core layer.
    #[test]
    fn a_typed_slab_thickness_is_the_core_layer_in_metres() {
        let mut s = slab(0.2);
        assert!((read_thickness_mm(&s) - 200.0).abs() < 1e-6);
        write_thickness_mm(&mut s, 300.0);
        let core = layers(&s)[0]["thickness"].as_f64().unwrap_or(0.0);
        assert!((core - 0.3).abs() < 1e-9);
        assert!((read_thickness_mm(&s) - 300.0).abs() < 1e-6);
    }

    /// A typed slab thickness that would leave no core is refused, and the layers are kept.
    #[test]
    fn a_thickness_that_would_leave_no_core_is_refused() {
        let mut s = slab(0.2);
        write_thickness_mm(&mut s, 5.0);
        assert!((layers(&s)[0]["thickness"].as_f64().unwrap_or(0.0) - 0.2).abs() < 1e-9);
    }

    /// A finish keeps its own thickness: with 30 mm of finish on the core, the core takes the
    /// difference, so a 250 mm slab makes its core 220 mm.
    #[test]
    fn the_finish_keeps_its_thickness_when_the_slab_is_typed() {
        let mut s = slab(0.2);
        let mut layers = layers(&s);
        layers.push(json!({"material": "finish", "thickness": 0.03, "function": "finish"}));
        s.values.insert("layers".to_owned(), Value::Array(layers));
        write_thickness_mm(&mut s, 250.0);
        let all = layers(&s);
        assert!((all[0]["thickness"].as_f64().unwrap_or(0.0) - 0.22).abs() < 1e-9);
        assert!((all[1]["thickness"].as_f64().unwrap_or(0.0) - 0.03).abs() < 1e-9);
    }
}
