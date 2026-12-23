//! Views and construction planes saved by name, and the views a file was saved with.

use crate::viewports::Pane;
use crate::*;

impl Curva {
    /// Saves the last-used viewport's camera under `name`.
    pub(crate) fn save_view_as(&mut self, name: String) {
        let pane = &self.panes[self.active];
        let mut view = pane.camera.saved(name.clone(), pane.view);
        view.style = Some(pane.style_name());
        view.hidden_layers = (!pane.layers_off.is_empty()).then(|| pane.layers_off.clone());
        self.doc.save_new_view(view);
        // The view carries the cut the pane has now (spec §4, the view's own cut).
        if let Some(id) = self.doc.saved_view(&name).map(|saved| saved.id) {
            self.doc.save_pane_cut_to_view(id, self.active);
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
            }
        }
    }

    /// Saves the layers the active pane hides into the view it shows, or into a new view. The
    /// view changes only here: the pane\'s own toggles stay in the pane until then.
    pub(crate) fn save_pane_layers(&mut self, as_new: bool) {
        if as_new {
            if let Some(name) = self.unused_view_name() {
                self.save_view_as(name);
            }
            return;
        }
        let pane = &self.panes[self.active];
        let (Some(name), layers) = (pane.named.clone(), pane.layers_off.clone()) else {
            return;
        };
        self.views_undoable(|app| {
            if let Some(id) = app.doc.saved_view(&name).map(|saved| saved.id) {
                app.doc
                    .set_view_layers(id, (!layers.is_empty()).then_some(layers));
            }
        });
        self.doc.mark_unsaved();
        self.drawn = None;
    }

    /// A name no saved view has yet: the views panel\'s "New view", then "New view 2" and so on.
    pub(crate) fn unused_view_name(&self) -> Option<String> {
        let base = self.text.render(&Message::new("ui.views.new_view_name"));
        (1..=1000)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base} {n}")
                }
            })
            .find(|name| self.doc.saved_view(name).is_none())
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
            pane.layers_off = saved.hidden_layers.clone().unwrap_or_default();
            pane.named = Some(saved.name);
            saved.style.inspect(|style| pane.set_style(style));
            // The pane cuts what the view cuts; its own later edits stay with the pane.
            self.doc.pane_takes_view_cut(saved.id, self.active);
        }
    }

    /// The Update action: the model is drawn again for the view, and the details' copies of the
    /// model with it, so a plan or section waiting for its update shows the model as it is now.
    pub(crate) fn update_view(&mut self, name: &str) {
        if let Some(id) = self.doc.saved_view(name).map(|saved| saved.id) {
            // Updating from the pane that shows the view gives the view that pane's cut.
            if self.panes[self.active].named.as_deref() == Some(name) {
                self.doc.save_pane_cut_to_view(id, self.active);
            }
            // The scenes that show this view are drawn again, the active one now.
            self.scenes.retain(|(key, _), _| key.shown != Some(id));
            if self.current_scene.0.shown == Some(id) {
                self.drawn = None;
            }
            self.sheets.model.forget();
        }
    }

    /// Tells the document which saved view the active viewport shows, for the annotation added
    /// there. Each pane's drawing follows its own view in `viewports`.
    pub(crate) fn sync_active_view(&mut self) {
        let shown = self.panes[self.active]
            .named
            .as_ref()
            .and_then(|name| self.doc.saved_view(name))
            .map(|saved| saved.id);
        if self.doc.active_view() != shown {
            self.doc.set_active_view(shown);
        }
    }
}
