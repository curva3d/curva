//! The options of an extrusion, kept in a record (`history.rs`), and the surface or solid they
//! make from curves.

use curva_kernel::{Body, Curve, Point};
use serde::{Deserialize, Serialize};

/// The options of an extrusion: whether closed curves become solids (`solid`), whether it goes
/// both ways from the curves (`both_sides`), the `distance` and the `direction` it goes in. The
/// curves themselves are the record's inputs; `delete_input` only says whether they were taken
/// away, so it does not change the shape.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExtrudeOptions {
    /// Closed curves become solids, with the curves inside them as holes.
    #[serde(default)]
    pub solid: bool,
    /// Go as far each way from the curves.
    #[serde(default)]
    pub both_sides: bool,
    /// The curves were taken away when it was made.
    #[serde(default)]
    pub delete_input: bool,
    /// How far, in the model's units (the document's unit, which may be metres or millimetres).
    pub distance: f64,
    /// The direction it goes in.
    pub direction: Point,
}

impl ExtrudeOptions {
    /// The surface or solid these options make from `curves`, which all go the same way.
    ///
    /// # Errors
    /// Returns the kernel's error when the curves cannot be extruded.
    pub fn body(&self, curves: &[Curve]) -> Result<Body, curva_kernel::KernelError> {
        // Both sides: start as far below as the extrusion goes above.
        let (lift, length) = if self.both_sides {
            (-self.distance, 2.0 * self.distance)
        } else {
            (0.0, self.distance)
        };
        let moved: Vec<Curve> = curves
            .iter()
            .map(|curve| curve.translated(self.direction.map(|v| v * lift)))
            .collect();
        let cap = self.solid && curves.iter().all(|c| c.is_closed().unwrap_or(false));
        Body::extruded(&moved, self.direction, length, cap)
    }
}
