//! Views and construction planes saved by name, and the views a file was saved with.

use crate::viewports::Pane;
use crate::*;

impl Curva {
    /// Saves the last-used viewport's camera under `name`.
    pub(crate) fn save_view_as(&mut self, name: String) {
        let pane = &self.panes[self.active];
        let mut view = pane.camera.saved(name.clone(), pane.view);
        view.style = Some(pane.style_name());
        view.plane = Some(curva_document::ViewPlane {
            origin: pane.plane.origin,
            x: pane.plane.x,
            y: pane.plane.y,
            grid_spacing: pane.grid_look.spacing,
            grid_major_every: pane.grid_look.major_every,
        });
        self.doc.save_view(view);
        let said = self
            .text
            .render(&Message::with("done.namedview.save", vec![name]));
        self.processor.note(said);
    }

    /// Each viewport takes the view the file just opened was saved with for it, as Rhino shows a
    /// file as it was left; the others stay fitted to the model (#479).
    pub(crate) fn show_opened_views(&mut self) {
        let opened = self.doc.take_opened_views();
        let keys = self.panes.each_ref().map(|pane| pane.view.key());
        let found = curva_document::views_for_viewports(&opened, &keys);
        for (pane, saved) in self.panes.iter_mut().zip(found) {
            if let Some(saved) = saved {
                pane.camera = Camera::from_saved(saved);
            }
        }
    }

    /// Saves the active viewport's plane under `name`.
    pub(crate) fn save_cplane_as(&mut self, name: String) {
        let plane = self.panes[self.active].plane;
        self.doc.save_cplane(curva_document::SavedCPlane {
            name: name.clone(),
            origin: plane.origin,
            x: plane.x,
            y: plane.y,
        });
        let said = self
            .text
            .render(&Message::with("done.namedcplane.save", vec![name]));
        self.processor.note(said);
    }

    /// Shows the view saved as `name` in the active viewport, which becomes the saved view's
    /// kind (top, perspective and so on) if it was another.
    pub(crate) fn restore_view(&mut self, name: &str) {
        if let Some(saved) = self.doc.saved_view(name).cloned() {
            let pane = &mut self.panes[self.active];
            if let Some(kind) = StandardView::from_key(&saved.kind)
                && kind != pane.view
            {
                *pane = Pane::new(kind);
            }
            pane.camera = Camera::from_saved(&saved);
            pane.named = Some(saved.name);
            saved.style.inspect(|style| pane.set_style(style));
            // The plane the view was saved with comes back, with its grid drawn afresh on it.
            if let Some(plane) = &saved.plane {
                let (x, y) = (plane.x, plane.y);
                let normal = [
                    x[1] * y[2] - x[2] * y[1],
                    x[2] * y[0] - x[0] * y[2],
                    x[0] * y[1] - x[1] * y[0],
                ];
                pane.set_plane(curva_viewport::CPlane {
                    origin: plane.origin,
                    x,
                    y,
                    normal,
                });
            }
        }
    }
}
