//! Views and construction planes saved by name, and the views a file was saved with.

use crate::viewports::Pane;
use crate::*;

impl Curva {
    /// Saves the last-used viewport's camera under `name`.
    pub(crate) fn save_view_as(&mut self, name: String) {
        let pane = &self.panes[self.active];
        let mut view = pane.camera.saved(name.clone(), pane.view);
        view.style = Some(pane.style_name());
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

    /// The saved view that belongs to this level, if one does. Seam: views that belong to a level
    /// come with `check/views-tidy` (`follow_levels`) and `check/stack-2-view-cut`, which are not
    /// on main yet. Until then no view belongs to a level, so every level takes the top view.
    /// Another level's view is never used.
    fn level_plan_view(&self, _level: u64) -> Option<String> {
        None
    }

    /// Shows the floor plan of `level` in the active viewport, for the Levels panel (spec
    /// `levels.md`): the level's own saved view if there is one, else a plain top view. The
    /// level's cut is taken from the level (`Document::plan_cut_height`) once the viewport can
    /// carry a cut; until then the viewport keeps the style's cut.
    pub(crate) fn set_view_to_floor_plan(&mut self, level: u64) {
        match self.level_plan_view(level) {
            Some(name) => self.restore_view(&name),
            None => {
                let pane = &mut self.panes[self.active];
                *pane = Pane::new(StandardView::Top);
            }
        }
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
        }
    }
}
