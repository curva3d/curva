//! Views and construction planes saved by name, and the views a file was saved with.

use crate::viewports::Pane;
use crate::*;

impl Curva {
    /// Saves the last-used viewport's camera under `name`. An empty name takes the default one its
    /// kind gives, such as `Top`, then `Top 2`.
    pub(crate) fn save_view_as(&mut self, name: String) {
        let pane = &self.panes[self.active];
        let name = if name.trim().is_empty() {
            self.doc.unused_view_name(pane.view.key())
        } else {
            name
        };
        let mut view = pane.camera.saved(name.clone(), pane.view);
        view.style = Some(pane.style_name());
        // A level's plan is saved as that level's plan.
        view.level = pane.level;
        // Saved again, a view keeps its folder, its scale and all else the camera doesn't say.
        if let Some(held) = self.doc.saved_view(&name).cloned() {
            view.folder = held.folder;
            view.scale = held.scale;
            view.locked = held.locked;
            view.crop = held.crop;
            view.hidden_layers = held.hidden_layers;
            view.sun = held.sun;
            view.section_cut = held.section_cut;
            view.shows_above = held.shows_above;
        }
        if !self.doc.save_view(view) {
            let said = self.text.render(&Message::new("error.view_locked"));
            self.processor.note(said);
            return;
        }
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
                pane.level = saved.level;
                pane.saved_view = Some(saved.id);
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
            // The view's level comes with it: a level's plan stays a level's plan.
            pane.level = saved.level;
            pane.saved_view = Some(saved.id);
            saved.style.inspect(|style| pane.set_style(style));
        }
    }
}
