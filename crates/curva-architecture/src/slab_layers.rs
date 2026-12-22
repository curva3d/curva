//! A slab's layers from its style and its own thicknesses (spec `docs/specs/slab-styles.md`).
//!
//! A slab holds the name of its style and, for each layer it changes, its own thickness keyed by
//! the layer's stable id, so inserting or reordering layers in the style cannot move a thickness
//! onto another layer. Storage of the styles comes with the shared styles (PR #1392); this module
//! holds the rules that turn a style and a slab's overrides into the layers the slab is built from.

use std::collections::BTreeMap;

/// One layer of a style, with its stable id.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleLayer {
    /// The layer's id within its style. Never reused once given.
    pub id: String,
    /// Thickness in millimetres.
    pub thickness: f64,
}

/// A slab's own thicknesses, by layer id, in millimetres.
pub type Overrides = BTreeMap<String, f64>;

/// The thickness of each layer of a slab, from the top: the style's, or the slab's own where it
/// has one. Layers the style has but the overrides do not name keep the style's thickness.
#[must_use]
pub fn effective(style: &[StyleLayer], own: &Overrides) -> Vec<(String, f64)> {
    style
        .iter()
        .map(|layer| {
            let thickness = own.get(&layer.id).copied().unwrap_or(layer.thickness);
            (layer.id.clone(), thickness)
        })
        .collect()
}

/// The overrides that still apply once the style has the layers `style`: those for layers it
/// still has. An override for a layer the style no longer has is dropped.
#[must_use]
pub fn keep_for(style: &[StyleLayer], own: &Overrides) -> Overrides {
    own.iter()
        .filter(|(id, _)| style.iter().any(|layer| &layer.id == *id))
        .map(|(id, t)| (id.clone(), *t))
        .collect()
}

/// The total thickness of the slab: the sum of its layers, in millimetres.
#[must_use]
pub fn total(style: &[StyleLayer], own: &Overrides) -> f64 {
    effective(style, own).iter().map(|(_, t)| t).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(id: &str, thickness: f64) -> StyleLayer {
        StyleLayer {
            id: id.into(),
            thickness,
        }
    }

    fn default_style() -> Vec<StyleLayer> {
        // The IfcSlab template's layers: 60 mm screed, 30 mm insulation, 200 mm concrete.
        vec![
            layer("screed", 60.0),
            layer("insulation", 30.0),
            layer("concrete", 200.0),
        ]
    }

    #[test]
    fn with_no_overrides_the_style_gives_its_thicknesses() {
        let style = default_style();
        assert_eq!(total(&style, &Overrides::new()), 290.0);
        assert_eq!(
            effective(&style, &Overrides::new())[2],
            ("concrete".into(), 200.0)
        );
    }

    #[test]
    fn an_own_thickness_changes_only_its_layer() {
        let style = default_style();
        let own = Overrides::from([("insulation".to_string(), 50.0)]);
        let got = effective(&style, &own);
        assert_eq!(got[0].1, 60.0);
        assert_eq!(got[1].1, 50.0);
        assert_eq!(got[2].1, 200.0);
        assert_eq!(total(&style, &own), 310.0);
    }

    #[test]
    fn inserting_a_layer_in_the_style_does_not_move_an_own_thickness() {
        let before = default_style();
        let own = Overrides::from([("insulation".to_string(), 50.0)]);
        let mut after = before.clone();
        after.insert(1, layer("membrane", 5.0));
        let got = effective(&after, &own);
        let thickness = |id: &str| got.iter().find(|(i, _)| i == id).map(|(_, t)| *t);
        assert_eq!(thickness("insulation"), Some(50.0));
        assert_eq!(thickness("membrane"), Some(5.0));
        assert_eq!(thickness("concrete"), Some(200.0));
    }

    #[test]
    fn reordering_the_style_keeps_each_own_thickness_with_its_layer() {
        let own = Overrides::from([("screed".to_string(), 80.0)]);
        let reversed: Vec<StyleLayer> = default_style().into_iter().rev().collect();
        let got = effective(&reversed, &own);
        let thickness = |id: &str| got.iter().find(|(i, _)| i == id).map(|(_, t)| *t);
        assert_eq!(thickness("screed"), Some(80.0));
        assert_eq!(thickness("concrete"), Some(200.0));
    }

    #[test]
    fn removing_a_layer_drops_its_own_thickness_and_keeps_the_rest() {
        let own = Overrides::from([
            ("screed".to_string(), 80.0),
            ("insulation".to_string(), 50.0),
        ]);
        let without_insulation: Vec<StyleLayer> = default_style()
            .into_iter()
            .filter(|l| l.id != "insulation")
            .collect();
        let kept = keep_for(&without_insulation, &own);
        assert_eq!(kept, Overrides::from([("screed".to_string(), 80.0)]));
    }

    #[test]
    fn a_layer_the_style_gets_later_has_no_own_thickness_until_one_is_typed() {
        let own = Overrides::new();
        let mut style = default_style();
        style.push(layer("finish", 10.0));
        assert_eq!(total(&style, &own), 300.0);
    }

    #[test]
    fn a_slab_with_no_style_and_no_overrides_has_its_saved_layers_unchanged() {
        // An old slab keeps the layers it was saved with: the same thicknesses as its own list.
        let saved = [
            layer("screed", 60.0),
            layer("insulation", 30.0),
            layer("concrete", 200.0),
        ];
        assert_eq!(
            effective(&saved, &Overrides::new()),
            effective(&default_style(), &Overrides::new())
        );
    }
}
