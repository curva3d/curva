//! A viewport's plan drawn from its vector page: the marks the PDF prints, drawn on the screen.
//! Behind the `plan_pages` setting, off until the screen and the PDF are shown to match (live-plans
//! spec §2). Only a top view is drawn this way; the other views keep the 3D model.

use crate::*;
use curva_viewport::page_hatch::MODEL_VIEW_DENOMINATOR;
use curva_viewport::print::{PrintColour, plan_page};
use curva_viewport::{MeshVertex, StandardView, Vertex, plan_screen};

impl Curva {
    /// The lines and faces viewport `pane` draws from its plan's page, or `None` when the setting is
    /// off, the pane is not a top view, it shows a sheet, or there is no level to cut at.
    #[allow(clippy::cast_possible_truncation)]
    pub(crate) fn plan_page_drawing(
        &self,
        pane: usize,
    ) -> Option<(Arc<Vec<Vertex>>, Arc<Vec<MeshVertex>>)> {
        if !self.settings.plan_pages
            || self.shows_sheet(pane)
            || self.panes[pane].view != StandardView::Top
        {
            return None;
        }
        let state = self.doc.state();
        let unit_mm = state.unit.millimetres();
        // The cut is the level's elevation plus the plan height of the pane's style, or of the
        // standard style when the pane has none.
        let plan_height = crate::styles::style_of(&self.doc, &self.panes[pane])
            .drawings
            .cut
            .plan_height;
        let cut = plan_screen::pane_plan_cut(state.levels.current(), plan_height, unit_mm)?;
        let project = |point: Point| Some([point[0] * unit_mm, point[1] * unit_mm]);
        let marks = plan_page(
            state,
            cut,
            &[],
            &project,
            None,
            MODEL_VIEW_DENOMINATOR,
            PrintColour::Display,
        );
        // The page is in millimetres on paper; the screen draws model units, so this undoes `project`.
        let to_screen =
            |page: [f64; 2]| [(page[0] / unit_mm) as f32, (page[1] / unit_mm) as f32, 0.0];
        let lines = plan_screen::page_vertices(&marks, &to_screen);
        let faces = plan_screen::page_faces(&marks, &to_screen);
        Some((Arc::new(lines), Arc::new(faces)))
    }
}
