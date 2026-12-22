//! A slab's layers from its style and its own thicknesses (spec `docs/specs/slab-styles.md`).
//!
//! A style holds its layers as `StyleLayer { id, layer }` (`style.rs`, PR #1400): the id is set when
//! the layer is added and never reused. A slab holds the name of its style and, for each layer it
//! changes, its own thickness keyed by that id, so inserting, reordering or removing layers in the
//! style cannot move a thickness onto another layer. An override belongs to a style and a layer id
//! together: when a slab changes style, its overrides are dropped. Thicknesses are in metres, as
//! `WallLayer` is.

use crate::style::StyleLayer;
use std::collections::BTreeMap;

/// A slab's own thicknesses, by layer id, in metres.
pub type Overrides = BTreeMap<u32, f64>;

/// The thickness of each layer of a slab, from the top: the style's, or the slab's own where it has
/// one. A layer the overrides do not name keeps the style's thickness.
#[must_use]
pub fn effective(style: &[StyleLayer], own: &Overrides) -> Vec<(u32, f64)> {
    style
        .iter()
        .map(|s| (s.id, own.get(&s.id).copied().unwrap_or(s.layer.thickness)))
        .collect()
}

/// The overrides that still apply once the style has the layers `style`: those for layers it still
/// has. An override for a layer the style no longer has is dropped.
#[must_use]
pub fn keep_for(style: &[StyleLayer], own: &Overrides) -> Overrides {
    own.iter()
        .filter(|(id, _)| style.iter().any(|s| s.id == **id))
        .map(|(id, t)| (*id, *t))
        .collect()
}

/// The overrides a slab keeps when it changes to another style: none.
#[must_use]
pub fn on_style_change() -> Overrides {
    Overrides::new()
}

/// The total thickness of the slab in metres: the sum of its layers.
#[must_use]
pub fn total(style: &[StyleLayer], own: &Overrides) -> f64 {
    effective(style, own).iter().map(|(_, t)| t).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wall_types::WallLayer;

    fn layer(id: u32, thickness: f64) -> StyleLayer {
        StyleLayer {
            id,
            layer: WallLayer {
                thickness,
                function: "structure".into(),
                core: false,
            },
            material: None,
        }
    }

    /// The IfcSlab template's layers: 60 mm screed, 30 mm insulation, 200 mm concrete, in metres.
    fn default_style() -> Vec<StyleLayer> {
        vec![layer(1, 0.060), layer(2, 0.030), layer(3, 0.200)]
    }

    fn thickness(got: &[(u32, f64)], id: u32) -> Option<f64> {
        got.iter().find(|(i, _)| *i == id).map(|(_, t)| *t)
    }

    #[test]
    fn with_no_overrides_the_style_gives_its_thicknesses() {
        let style = default_style();
        assert!((total(&style, &Overrides::new()) - 0.290).abs() < 1e-12);
        assert_eq!(
            thickness(&effective(&style, &Overrides::new()), 3),
            Some(0.200)
        );
    }

    #[test]
    fn an_own_thickness_changes_only_its_layer() {
        let style = default_style();
        let own = Overrides::from([(2, 0.050)]);
        let got = effective(&style, &own);
        assert_eq!(thickness(&got, 1), Some(0.060));
        assert_eq!(thickness(&got, 2), Some(0.050));
        assert_eq!(thickness(&got, 3), Some(0.200));
        assert!((total(&style, &own) - 0.310).abs() < 1e-12);
    }

    #[test]
    fn inserting_a_layer_in_the_style_does_not_move_an_own_thickness() {
        let mut style = default_style();
        let own = Overrides::from([(2, 0.050)]);
        style.insert(1, layer(4, 0.005));
        let got = effective(&style, &own);
        assert_eq!(thickness(&got, 2), Some(0.050));
        assert_eq!(thickness(&got, 4), Some(0.005));
        assert_eq!(thickness(&got, 3), Some(0.200));
    }

    #[test]
    fn reordering_the_style_keeps_each_own_thickness_with_its_layer() {
        let own = Overrides::from([(1, 0.080)]);
        let reversed: Vec<StyleLayer> = default_style().into_iter().rev().collect();
        let got = effective(&reversed, &own);
        assert_eq!(thickness(&got, 1), Some(0.080));
        assert_eq!(thickness(&got, 3), Some(0.200));
    }

    #[test]
    fn removing_a_layer_drops_its_own_thickness_and_keeps_the_rest() {
        let own = Overrides::from([(1, 0.080), (2, 0.050)]);
        let without_insulation: Vec<StyleLayer> =
            default_style().into_iter().filter(|s| s.id != 2).collect();
        assert_eq!(
            keep_for(&without_insulation, &own),
            Overrides::from([(1, 0.080)])
        );
    }

    #[test]
    fn a_layer_added_later_has_no_own_thickness_until_one_is_typed() {
        let mut style = default_style();
        style.push(layer(5, 0.010));
        assert!((total(&style, &Overrides::new()) - 0.300).abs() < 1e-12);
    }

    #[test]
    fn changing_style_drops_all_overrides() {
        assert!(on_style_change().is_empty());
    }
}
