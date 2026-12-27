//! One wall's own layers: the `layers` value of the wall object, a list in the order OPO reads it
//! (the first layer is on the wall's right, seen from its start). Each function returns the new
//! list, and leaves the list it was given alone; the wall's type is never changed by them.

use serde_json::{Value, json};
use std::ops::RangeInclusive;

/// The thickness limits of a layer, in metres (OPO's wall type gives the same).
pub const THICKNESS_METRES: RangeInclusive<f64> = 0.001..=2.0;

/// The thickness of a layer made by [`added`], in metres.
pub const NEW_THICKNESS_METRES: f64 = 0.1;

/// The layer list a wall's values hold, or an empty one when they hold none.
#[must_use]
pub fn of_values(values: &serde_json::Map<String, Value>) -> Vec<Value> {
    values
        .get("layers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The layers with the one at `index` at `metres` thick; `None` when there is no such layer or
/// the thickness is outside [`THICKNESS_METRES`].
#[must_use]
pub fn with_thickness(layers: &[Value], index: usize, metres: f64) -> Option<Vec<Value>> {
    if !THICKNESS_METRES.contains(&metres) {
        return None;
    }
    let mut out = layers.to_vec();
    let layer = out.get_mut(index)?.as_object_mut()?;
    layer.insert("thickness".to_owned(), json!(metres));
    Some(out)
}

/// The layers with the one at `index` made of `material`; an empty name takes the material away.
/// `None` when there is no such layer.
#[must_use]
pub fn with_material(layers: &[Value], index: usize, material: &str) -> Option<Vec<Value>> {
    let mut out = layers.to_vec();
    let layer = out.get_mut(index)?.as_object_mut()?;
    let material = material.trim();
    if material.is_empty() {
        layer.remove("material");
    } else {
        layer.insert("material".to_owned(), json!(material));
    }
    Some(out)
}

/// The layers with the one at `index` swapped with its neighbour above (`up`) or below it. `None`
/// when there is no neighbour that way.
#[must_use]
pub fn moved(layers: &[Value], index: usize, up: bool) -> Option<Vec<Value>> {
    let other = if up {
        index.checked_sub(1)?
    } else {
        index.checked_add(1)?
    };
    if index >= layers.len() || other >= layers.len() {
        return None;
    }
    let mut out = layers.to_vec();
    out.swap(index, other);
    Some(out)
}

/// The layers without the one at `index`. A wall keeps at least one layer, so `None` when that is
/// the last one, or there is no such layer.
#[must_use]
pub fn without(layers: &[Value], index: usize) -> Option<Vec<Value>> {
    if layers.len() < 2 || index >= layers.len() {
        return None;
    }
    let mut out = layers.to_vec();
    out.remove(index);
    Some(out)
}

/// The layers with a new finish layer of [`NEW_THICKNESS_METRES`] added at the end.
#[must_use]
pub fn added(layers: &[Value]) -> Vec<Value> {
    let mut out = layers.to_vec();
    out.push(json!({
        "thickness": NEW_THICKNESS_METRES,
        "function": "finish",
        "core": false,
    }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Vec<Value> {
        vec![
            json!({"material": "brick", "thickness": 0.1, "function": "structure", "core": true}),
            json!({"material": "plaster", "thickness": 0.02, "function": "finish", "core": false}),
        ]
    }

    #[test]
    fn a_layer_changes_thickness_and_material_alone() {
        let layers = two();
        let thick = with_thickness(&layers, 1, 0.03).expect("a layer");
        assert_eq!(thick[1]["thickness"], 0.03);
        assert_eq!(thick[0], layers[0]);
        assert!(with_thickness(&layers, 1, 0.0).is_none(), "no zero layer");
        let named = with_material(&layers, 0, " concrete ").expect("a layer");
        assert_eq!(named[0]["material"], "concrete");
        let bare = with_material(&layers, 0, "").expect("a layer");
        assert!(bare[0].get("material").is_none());
    }

    #[test]
    fn order_adding_and_removing_keep_the_others() {
        let layers = two();
        let swapped = moved(&layers, 0, false).expect("a neighbour");
        assert_eq!(swapped[0], layers[1]);
        assert!(
            moved(&layers, 0, true).is_none(),
            "no layer above the first"
        );
        let longer = added(&layers);
        assert_eq!(longer.len(), 3);
        assert_eq!(longer[2]["function"], "finish");
        let shorter = without(&layers, 0).expect("two layers");
        assert_eq!(shorter, vec![layers[1].clone()]);
        assert!(without(&shorter, 0).is_none(), "a wall keeps one layer");
    }
}
