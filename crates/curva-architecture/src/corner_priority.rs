//! Corner precedence where walls of different styles meet: which layer of one wall runs through a
//! corner and which is cut back to it. Layers join by priority: the structural layer first, then
//! the other layers, and finishes last; where two layers have equal priority they miter. This is
//! the part Curva decides itself. How a joint is drawn per end, and the wrapping of each layer,
//! wait for opo-format/library#275; until then the builder mitres walls as it does now.

use crate::wall_types::WallLayer;

/// The priority of a layer: 0 is the structural layer, which runs through every corner first.
#[must_use]
pub fn priority(layer: &WallLayer) -> u8 {
    match layer.function.as_str() {
        "structure" => 0,
        "finish" => 3,
        "insulation" | "cladding" => 2,
        _ if layer.core => 1,
        _ => 2,
    }
}

/// How two layers meeting at a corner join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    /// The first layer runs through the corner; the second is cut back to it.
    FirstThrough,
    /// The second layer runs through the corner; the first is cut back to it.
    SecondThrough,
    /// Equal priority: the two layers miter.
    Miter,
}

/// The joint of two layers, from their priorities: the lower number runs through.
#[must_use]
pub fn joint(first: &WallLayer, second: &WallLayer) -> Joint {
    let (a, b) = (priority(first), priority(second));
    match a.cmp(&b) {
        std::cmp::Ordering::Less => Joint::FirstThrough,
        std::cmp::Ordering::Greater => Joint::SecondThrough,
        std::cmp::Ordering::Equal => Joint::Miter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(function: &str, core: bool) -> WallLayer {
        WallLayer {
            thickness: 0.1,
            function: function.to_owned(),
            core,
        }
    }

    #[test]
    fn the_structural_layer_runs_through_before_a_finish() {
        let structure = layer("structure", true);
        let finish = layer("finish", false);
        assert_eq!(joint(&structure, &finish), Joint::FirstThrough);
        assert_eq!(joint(&finish, &structure), Joint::SecondThrough);
    }

    #[test]
    fn equal_layers_miter() {
        let a = layer("insulation", false);
        let b = layer("insulation", false);
        assert_eq!(joint(&a, &b), Joint::Miter);
    }

    #[test]
    fn a_core_that_is_not_structure_comes_after_structure_and_before_finish() {
        assert!(priority(&layer("insulation", true)) > priority(&layer("structure", true)));
        assert!(priority(&layer("finish", false)) > priority(&layer("insulation", true)));
    }
}
