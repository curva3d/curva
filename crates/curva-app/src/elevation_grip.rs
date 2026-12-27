//! A grip that sets a height of an object, for any object with a height to set. It is drawn at a
//! place of the object, lifted to the height it holds, and dragged up and down in millimetres, as
//! the window's sill and head grips are; a typed number sets it while it is held. The drag ends by
//! a release, which gives the new height, or by Escape, which gives none. The caller writes the
//! height as one undo step.
//!
//! Heights are kept in the model's unit, so the grip converts with `unit_mm`, the millimetres in one
//! model unit. The first users are a guide's bottom and top elevations.

use crate::grip_drag::{self, Drag, GripSpot};
use crate::wall_arrows::step_aside;
use curva_kernel::Point;
use eframe::egui;
use std::hash::Hash;

/// A dragged height is rounded to this step, in millimetres.
pub(crate) const STEP_MM: f64 = 10.0;

/// A height grip being dragged: the object and key it belongs to, as [`Drag`] keeps them.
pub(crate) type ElevationDrag<K> = Drag<K>;

/// One height grip as it is drawn: what it sets, where it stands and the height it holds.
#[derive(Debug)]
pub(crate) struct ElevationGrip<K> {
    /// Its name for the interaction.
    pub(crate) name: &'static str,
    pub(crate) pane: usize,
    /// The object whose height it sets.
    pub(crate) object: u64,
    /// Which height of that object it sets; grips of one object differ by key.
    pub(crate) key: K,
    /// The grip's place in plan, in model units.
    pub(crate) plan: [f64; 2],
    /// The height it holds, in model units.
    pub(crate) height: f64,
    /// The millimetres in one model unit.
    pub(crate) unit_mm: f64,
    pub(crate) colour: egui::Color32,
}

/// The height a dragged value is rounded to, in millimetres.
#[must_use]
pub(crate) fn rounded_mm(mm: f64) -> f64 {
    (mm / STEP_MM).round() * STEP_MM
}

/// Draws one height grip and runs its drag. Returns the height it ends at, in model units, when a
/// drag was let go with a change; the caller writes it as one undo step. None when the grip is not
/// on screen, or when no drag ended with a change.
pub(crate) fn run_elevation<K: Copy + PartialEq + Hash + std::fmt::Debug>(
    ui: &egui::Ui,
    painter: &egui::Painter,
    slot: &mut Option<ElevationDrag<K>>,
    screen: &dyn Fn(Point) -> Option<egui::Pos2>,
    taken: &[egui::Pos2],
    grip: &ElevationGrip<K>,
) -> Option<f64> {
    let at = |units: f64| -> Point { [grip.plan[0], grip.plan[1], units] };
    let centre = screen(at(grip.height))?;
    // The screen movement of 1000 mm up, which a drag's pointer movement is read along.
    let up = screen(at(grip.height + 1000.0 / grip.unit_mm))?;
    let spot = GripSpot {
        name: grip.name,
        pane: grip.pane,
        object: grip.object,
        key: grip.key,
        drawn: step_aside(centre, taken),
        per_metre: up - centre,
        colour: grip.colour,
        signed: true,
        handle: true,
        label: true,
    };
    let clamp = rounded_mm;
    grip_drag::run_grip(
        ui,
        painter,
        slot,
        &spot,
        grip.height * grip.unit_mm,
        &clamp,
        None,
    )
    .map(|mm| mm / grip.unit_mm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_height_rounds_to_the_step() {
        assert_eq!(rounded_mm(1234.0), 1230.0);
        assert_eq!(rounded_mm(-1236.0), -1240.0);
        assert_eq!(rounded_mm(0.0), 0.0);
    }
}
