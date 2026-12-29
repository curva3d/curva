//! A hatch made from curves follows them (#913): its recipe keeps the boundary curves as linked
//! inputs and its pattern, scale and plane as options. A hatch whose curve is gone keeps its last
//! shape and says so, as a loft does.

use super::{Recipe, linked};
use crate::Shape;
use crate::annotation::{Annotation, Hatch as HatchAnnotation};
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// The maker of a hatch: its closed curves are its boundary, filled with a pattern.
pub const HATCH: &str = "hatch";

/// The options a hatch was made with, besides its boundary curves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HatchOptions {
    /// The pattern's name.
    pub pattern: String,
    /// What the pattern's sizes are multiplied by.
    pub scale: f64,
    /// How far the pattern is turned from the plane's X, in radians.
    pub rotation: f64,
    /// Where the pattern starts.
    pub base: Point,
    /// The plane's X direction.
    pub x: Point,
    /// The plane's Y direction.
    pub y: Point,
}

impl Recipe {
    /// A hatch whose boundary is the curves `inputs`, filled as `options` say.
    #[must_use]
    pub fn hatch(inputs: &[u64], options: &HatchOptions) -> Self {
        Self::new(HATCH, options, linked(inputs))
    }
}

/// The hatch made from the boundary curves `loops`, with `options`.
pub(super) fn made(loops: Vec<Curve>, options: &HatchOptions) -> Shape {
    Shape::Annotation(Annotation::Hatch(HatchAnnotation {
        loops,
        pattern: options.pattern.clone(),
        scale: options.scale,
        rotation: options.rotation,
        base: options.base,
        x: options.x,
        y: options.y,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hatch_record_reads_back_with_its_options() {
        let options = HatchOptions {
            pattern: "ANSI31".to_owned(),
            scale: 2.0,
            rotation: 0.5,
            base: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        };
        let recipe = Recipe::hatch(&[4, 5], &options);
        let json = serde_json::to_value(&recipe).unwrap();
        let back: Recipe = serde_json::from_value(json).unwrap();
        assert_eq!(back, recipe);
        assert_eq!(back.maker(), HATCH);
        assert!(back.is_known());
        assert!(!back.is_loft());
    }
}
