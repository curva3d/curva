//! A slab's own thicknesses for its layers (spec `docs/specs/slabs.md`).
//!
//! A slab is built from its style's layers. A layer has an id, which is set when the layer is made
//! and never reused. A slab that changes the thickness of one layer keeps that thickness in its
//! values, keyed by the id, so inserting, reordering or removing layers in the style cannot move a
//! thickness onto another layer. Changing the style drops the slab's overrides. Thicknesses are in
//! metres, as OPO's layers are.
//!
//! Not yet true on this branch. The ids are the built-in layers' positions (`id_at`), so they follow
//! position, not the layer, and a reordered template moves a thickness. Nothing calls `on_style_change`,
//! because this branch has no style store and no style-change event. The reorder test uses explicit ids
//! and does not cover the built path. Both wait for a style store that gives each layer a stable id.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The key of a slab's own thicknesses in its values.
pub const OVERRIDES_KEY: &str = "layer_thickness";

/// A slab's own thicknesses, by layer id, in metres.
pub type Overrides = BTreeMap<u32, f64>;

/// The id of the layer at `index` (from the top) of the built-in layers, which have no ids of
/// their own: the first is 1.
#[must_use]
pub fn id_at(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

/// The own thicknesses a slab's values hold. Entries that are not a layer id with a positive,
/// finite thickness are left out.
#[must_use]
pub fn overrides(values: &Map<String, Value>) -> Overrides {
    let Some(map) = values.get(OVERRIDES_KEY).and_then(Value::as_object) else {
        return Overrides::new();
    };
    map.iter()
        .filter_map(|(id, thickness)| {
            let id = id.parse::<u32>().ok()?;
            let thickness = thickness.as_f64().filter(|t| t.is_finite() && *t > 0.0)?;
            Some((id, thickness))
        })
        .collect()
}

/// Sets the slab's own thickness for the layer `id`, in metres. A thickness that is not positive
/// and finite is ignored.
pub fn set_thickness(values: &mut Map<String, Value>, id: u32, thickness: f64) {
    if !(thickness.is_finite() && thickness > 0.0) {
        return;
    }
    let mut own = overrides(values);
    own.insert(id, thickness);
    let stored: Map<String, Value> = own
        .iter()
        .map(|(id, thickness)| (id.to_string(), json!(thickness)))
        .collect();
    values.insert(OVERRIDES_KEY.to_owned(), Value::Object(stored));
}

/// Drops the slab's own thicknesses, as a change of style does.
pub fn on_style_change(values: &mut Map<String, Value>) {
    values.remove(OVERRIDES_KEY);
}

/// The layers a slab is built from: each layer of the style, given as `(id, layer)` from the top,
/// with the slab's own thickness where `own` names its id. A layer `own` does not name keeps the
/// style's thickness, and an id `own` names but the style lacks changes nothing.
#[must_use]
pub fn built_layers(style: &[(u32, Value)], own: &Overrides) -> Vec<Value> {
    style
        .iter()
        .map(|(id, layer)| {
            let mut layer = layer.clone();
            if let (Some(thickness), Some(object)) = (own.get(id), layer.as_object_mut()) {
                object.insert("thickness".to_owned(), json!(thickness));
            }
            layer
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(material: &str, thickness: f64) -> Value {
        json!({ "material": material, "thickness": thickness, "function": "structure" })
    }

    /// The template's layers, from the top, with their ids.
    fn template() -> Vec<(u32, Value)> {
        vec![
            (1, layer("cement_screed", 0.060)),
            (2, layer("rigid_insulation", 0.030)),
            (3, layer("reinforced_concrete", 0.200)),
        ]
    }

    fn thickness_of(layers: &[Value], material: &str) -> f64 {
        layers
            .iter()
            .find(|l| l["material"] == material)
            .and_then(|l| l["thickness"].as_f64())
            .expect("the layer is there")
    }

    #[test]
    fn an_own_thickness_is_read_back_from_the_values() {
        let mut values = Map::new();
        set_thickness(&mut values, 2, 0.050);
        assert_eq!(overrides(&values), Overrides::from([(2, 0.050)]));
    }

    #[test]
    fn entries_that_are_not_a_layer_id_with_a_thickness_are_left_out() {
        let mut values = Map::new();
        values.insert(
            OVERRIDES_KEY.to_owned(),
            json!({ "2": 0.05, "x": 0.1, "3": -1.0, "4": "thick" }),
        );
        assert_eq!(overrides(&values), Overrides::from([(2, 0.05)]));
    }

    #[test]
    fn a_thickness_that_is_not_positive_is_not_set() {
        let mut values = Map::new();
        set_thickness(&mut values, 2, 0.0);
        set_thickness(&mut values, 2, f64::NAN);
        assert!(values.is_empty());
    }

    #[test]
    fn an_own_thickness_changes_only_its_layer() {
        let own = Overrides::from([(2, 0.050)]);
        let layers = built_layers(&template(), &own);
        assert_eq!(thickness_of(&layers, "cement_screed"), 0.060);
        assert_eq!(thickness_of(&layers, "rigid_insulation"), 0.050);
        assert_eq!(thickness_of(&layers, "reinforced_concrete"), 0.200);
    }

    #[test]
    fn inserting_a_layer_in_the_style_does_not_move_an_own_thickness() {
        let own = Overrides::from([(2, 0.050)]);
        let mut style = template();
        style.insert(1, (4, layer("gypsum_board", 0.005)));
        let layers = built_layers(&style, &own);
        assert_eq!(thickness_of(&layers, "rigid_insulation"), 0.050);
        assert_eq!(thickness_of(&layers, "gypsum_board"), 0.005);
        assert_eq!(thickness_of(&layers, "reinforced_concrete"), 0.200);
    }

    #[test]
    fn reordering_the_style_keeps_each_own_thickness_with_its_layer() {
        let own = Overrides::from([(1, 0.080)]);
        let mut style = template();
        style.reverse();
        let layers = built_layers(&style, &own);
        assert_eq!(thickness_of(&layers, "cement_screed"), 0.080);
        assert_eq!(thickness_of(&layers, "reinforced_concrete"), 0.200);
    }

    #[test]
    fn removing_a_layer_leaves_the_others_their_own_thickness() {
        let own = Overrides::from([(1, 0.080), (2, 0.050)]);
        let style: Vec<(u32, Value)> = template().into_iter().filter(|(id, _)| *id != 2).collect();
        let layers = built_layers(&style, &own);
        assert_eq!(layers.len(), 2);
        assert_eq!(thickness_of(&layers, "cement_screed"), 0.080);
        assert_eq!(thickness_of(&layers, "reinforced_concrete"), 0.200);
    }

    #[test]
    fn a_style_change_drops_all_overrides() {
        let mut values = Map::new();
        set_thickness(&mut values, 1, 0.080);
        set_thickness(&mut values, 2, 0.050);
        on_style_change(&mut values);
        assert!(overrides(&values).is_empty());
        assert!(!values.contains_key(OVERRIDES_KEY));
    }

    #[test]
    fn the_built_in_layers_take_their_place_as_ids() {
        assert_eq!(id_at(0), 1);
        assert_eq!(id_at(2), 3);
    }
}
