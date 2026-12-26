//! Which wall runs through a corner where two walls meet (spec `docs/specs/walls-layers-corners.md`).
//!
//! Walls of the same style meet mitred, layer to layer. Walls of different styles meet with a butt
//! joint: one wall runs through the corner, and the other stops at its face. The rule for which one
//! runs through, in order:
//! 1. The wall with a core runs through when the other wall's middle layer is a finish.
//! 2. Otherwise the thicker wall runs through.
//! 3. Otherwise the wall drawn first runs through.
//!
//! When both walls meet rule 1 (each has a core and the other's middle layer is a finish), rule 1
//! does not decide, and rule 2 applies. This module holds the rule only. OPO does not yet take a
//! join per wall end, so nothing builds from it yet (OPO request: opo-format/library#275).

/// One layer of a wall, as the corner rule needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// Thickness in millimetres.
    pub thickness: f64,
    /// True for a finish (plaster, paint, tiles), false for a structural layer.
    pub finish: bool,
    /// True for the core layer of the wall.
    pub core: bool,
}

/// A wall at a corner: its style, its layers from the inside outwards, and the order it was drawn in.
#[derive(Clone, Copy, Debug)]
pub struct Side<'a> {
    /// The name of the wall's style.
    pub style: &'a str,
    /// The layers, in order from one face to the other.
    pub layers: &'a [Layer],
    /// The order the wall was drawn in; a smaller number was drawn first.
    pub drawn: usize,
}

/// How two walls meet at a corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// Same style: each layer meets the other wall's layer along a mitre.
    Mitre,
    /// Different styles: the first wall runs through the corner, and the second stops at its face.
    FirstThrough,
    /// Different styles: the second wall runs through the corner, and the first stops at its face.
    SecondThrough,
}

impl Side<'_> {
    fn total(&self) -> f64 {
        self.layers.iter().map(|l| l.thickness).sum()
    }

    fn has_core(&self) -> bool {
        self.layers.iter().any(|l| l.core)
    }

    /// The middle layer: the one at half the count, rounded down (so the second of two layers).
    fn middle_is_finish(&self) -> bool {
        self.layers
            .get(self.layers.len() / 2)
            .is_some_and(|l| l.finish)
    }
}

/// How the walls `a` and `b` meet at their corner.
#[must_use]
pub fn corner(a: &Side, b: &Side) -> Join {
    if a.style == b.style {
        return Join::Mitre;
    }
    // Rule 1: a core runs through a finish.
    let a_by_core = a.has_core() && b.middle_is_finish();
    let b_by_core = b.has_core() && a.middle_is_finish();
    if a_by_core != b_by_core {
        return if a_by_core {
            Join::FirstThrough
        } else {
            Join::SecondThrough
        };
    }
    // Rule 2: the thicker wall runs through.
    let (ta, tb) = (a.total(), b.total());
    if ta != tb {
        return if ta > tb {
            Join::FirstThrough
        } else {
            Join::SecondThrough
        };
    }
    // Rule 3: the wall drawn first runs through.
    if a.drawn <= b.drawn {
        Join::FirstThrough
    } else {
        Join::SecondThrough
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CORE: Layer = Layer {
        thickness: 200.0,
        finish: false,
        core: true,
    };
    const PLASTER: Layer = Layer {
        thickness: 15.0,
        finish: true,
        core: false,
    };

    /// Plaster, core, plaster: 230 mm, the default build-up.
    const THREE: [Layer; 3] = [PLASTER, CORE, PLASTER];
    /// One core layer, 200 mm.
    const ONE: [Layer; 1] = [CORE];
    /// A thick wall with no finish in the middle: 300 mm of structure.
    const THICK: [Layer; 1] = [Layer {
        thickness: 300.0,
        finish: false,
        core: false,
    }];

    fn side<'a>(style: &'a str, layers: &'a [Layer], drawn: usize) -> Side<'a> {
        Side {
            style,
            layers,
            drawn,
        }
    }

    #[test]
    fn walls_of_the_same_style_are_mitred() {
        let a = side("Default", &THREE, 0);
        let b = side("Default", &ONE, 1);
        assert_eq!(corner(&a, &b), Join::Mitre);
        assert_eq!(corner(&b, &a), Join::Mitre);
    }

    #[test]
    fn a_core_runs_through_when_the_other_middle_layer_is_a_finish() {
        // A has a core; B's middle layer (index 1 of its three layers) is a finish.
        let finish_middle = [CORE, PLASTER, CORE];
        let a = side("Concrete", &ONE, 0);
        let b = side("Plaster", &finish_middle, 1);
        assert_eq!(corner(&a, &b), Join::FirstThrough);
        assert_eq!(corner(&b, &a), Join::SecondThrough);
    }

    #[test]
    fn the_thicker_wall_runs_through_when_no_core_rule_applies() {
        // Neither wall has a core whose partner's middle is a finish: the 300 mm wall is thicker.
        let a = side("Brick", &ONE, 0);
        let b = side("Stone", &THICK, 1);
        assert_eq!(corner(&a, &b), Join::SecondThrough);
        assert_eq!(corner(&b, &a), Join::FirstThrough);
    }

    #[test]
    fn the_wall_drawn_first_runs_through_when_thickness_is_equal() {
        let a = side("Brick", &ONE, 3);
        let b = side("Stone", &ONE, 2);
        assert_eq!(corner(&a, &b), Join::SecondThrough);
        assert_eq!(corner(&b, &a), Join::FirstThrough);
    }

    #[test]
    fn when_both_walls_meet_rule_one_the_thicker_wall_decides() {
        // Each has a core and the other's middle layer is a finish: rule 1 does not decide.
        let thick = [CORE, PLASTER, CORE];
        let thin = [CORE, PLASTER];
        let a = side("A", &thick, 0);
        let b = side("B", &thin, 1);
        // The first has 430 mm of layers, the second 215 mm: the first is thicker.
        assert_eq!(corner(&a, &b), Join::FirstThrough);
        assert_eq!(corner(&b, &a), Join::SecondThrough);
    }

    #[test]
    fn the_rule_is_the_same_whichever_wall_is_passed_first() {
        let a = side("Brick", &THREE, 0);
        let b = side("Stone", &THICK, 1);
        assert_eq!(corner(&a, &b), Join::SecondThrough);
        assert_eq!(corner(&b, &a), Join::FirstThrough);
    }
}
