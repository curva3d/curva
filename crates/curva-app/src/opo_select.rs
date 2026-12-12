//! Double-clicking a wall or door selects it, so its settings show in the Properties panel (spec
//! `docs/specs/opo-walls-and-doors.md` §4). Input only: the object is picked as a click picks it,
//! and the panel does the rest. Nothing here draws.

use crate::*;
use curva_document::Shape;

impl Curva {
    /// Selects the wall or door under a double-click; returns whether one was.
    pub(crate) fn opo_double_click(
        &mut self,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if !response.double_clicked() || self.processor.is_running() {
            return false;
        }
        let Some(at) = response.interact_pointer_pos() else {
            return false;
        };
        let local = at - response.rect.min;
        let screen = [f64::from(local.x), f64::from(local.y)];
        let camera = self.panes[pane].camera;
        let Some(id) = self.outlines.pick(&camera, screen, size, PICK_REACH) else {
            return false;
        };
        let is_opo = self
            .doc
            .state()
            .objects
            .iter()
            .any(|o| o.id == id && matches!(o.shape, Shape::Opo(_)));
        if !is_opo {
            return false;
        }
        self.doc.select(&[id]);
        true
    }
}
