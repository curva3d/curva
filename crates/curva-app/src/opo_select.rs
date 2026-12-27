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

    /// Double-clicking a section line, or a callout or interior mark, opens its view in the pane (an interior
    /// mark's first view, side A's). False when the press is on none of them, or on no view.
    pub(crate) fn mark_double_click(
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
        let state = self.doc.state();
        let name = if let Some(settings) = curva_document::section_line::settings_of(state, id) {
            Some(settings.reference)
        } else {
            state
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.group)
                .and_then(|group| state.group_views.get(&group))
                .and_then(|views| views.first())
                .and_then(|view| self.doc.view_by_id(*view))
                .map(|view| view.name.clone())
        };
        let Some(name) = name else {
            return false;
        };
        self.active = pane;
        self.restore_view(&name);
        true
    }
}
