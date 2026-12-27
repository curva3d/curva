//! The flip handle of a selected stair (item five of `check/stair-edit`): a small arrow at its start. A click on it flips the
//! stair, as the `StairFlip` command does, so the stair goes up the other way.

use crate::*;
use curva_architecture::stairs::{self, PATH};
use curva_kernel::Point;

/// How near a click must be to the arrow to flip the stair, in screen points.
const CLICK_REACH: f64 = 12.0;

impl Curva {
    /// The selected stair's id, and where its start is on screen, when exactly one stair is selected.
    fn flip_handle_at(&self, pane: usize, size: [f64; 2]) -> Option<(u64, [f64; 2])> {
        let selection = self.doc.selection();
        let [id] = selection.as_slice() else {
            return None;
        };
        let stair = self
            .doc
            .opo_object(*id)
            .filter(|o| stairs::is_stair(&o.opo_type))?;
        let start: Point = *stair.inputs.get(PATH)?.first()?;
        let screen = self.panes[pane].camera.project(start, size)?;
        Some((*id, screen))
    }

    /// Paints the flip handle of the selected stair, with the wall corner marks.
    pub(crate) fn paint_stair_flip_handle(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        if let Some((_, screen)) = self.flip_handle_at(pane, size) {
            Curva::paint_wall_marks(ui, rect, &[], &[screen]);
        }
    }

    /// A click on the flip handle flips the stair. Returns true when the click was taken.
    pub(crate) fn stair_flip_click(
        &mut self,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if !response.clicked() {
            return false;
        }
        let Some(at) = response.interact_pointer_pos() else {
            return false;
        };
        let local = [
            f64::from(at.x - response.rect.min.x),
            f64::from(at.y - response.rect.min.y),
        ];
        let Some((id, handle)) = self.flip_handle_at(pane, size) else {
            return false;
        };
        if (local[0] - handle[0]).hypot(local[1] - handle[1]) > CLICK_REACH {
            return false;
        }
        crate::stair_direction::swap_direction(&mut self.doc, id)
    }
}
