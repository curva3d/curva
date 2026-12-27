//! Dropping a view straight onto the open sheet (spec `layouts-and-views-panels.md` §4). While the view is dragged over
//! the sheet, the outline of its frame follows the pointer at the view's real scale; a drop places the view there, or in
//! the first free space when that spot is taken.

use crate::panels::views::DraggedView;
use crate::*;
use curva_document::USUAL_SCALE;

impl Curva {
    /// Shows the outline of a view dragged over the sheet pane, where it would go, and places the view when it is let go.
    pub(crate) fn drop_view_on_sheet(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        response: &egui::Response,
    ) {
        let Some(layout) = self.open_layout() else {
            return;
        };
        let camera = self.panes[pane].camera;
        let (Some(origin), Some(x), Some(y)) = (
            camera.project([0.0, 0.0, 0.0], size),
            camera.project([1.0, 0.0, 0.0], size),
            camera.project([0.0, 1.0, 0.0], size),
        ) else {
            return;
        };
        let step = |to: [f64; 2]| [to[0] - origin[0], to[1] - origin[1]];
        let (step_x, step_y) = (step(x), step(y));
        let released = response.dnd_release_payload::<DraggedView>();
        let Some(drag) = released
            .clone()
            .or_else(|| response.dnd_hover_payload::<DraggedView>())
        else {
            return;
        };
        let Some(at) = response.hover_pos() else {
            return;
        };
        let local = [f64::from(at.x - rect.min.x), f64::from(at.y - rect.min.y)];
        let Some(middle) = sheet_point(origin, step_x, step_y, local) else {
            return;
        };
        let Some(saved) = self.doc.view_by_id(drag.0).cloned() else {
            return;
        };
        if released.is_some() {
            self.place_view(drag.0, &saved.name, layout, Some(middle));
            return;
        }
        let unit = self
            .doc
            .layout(layout)
            .map_or(1.0, |sheet| sheet.unit.millimetres());
        let own = (saved.kind != "Perspective").then(|| saved.scale.unwrap_or(USUAL_SCALE));
        let shows = self.shown_size(drag.0);
        let Some(place) = self.doc.placing_on(layout, shows, own, Some(middle)) else {
            return;
        };
        let [px, py] = place.corner;
        let [w, h] = place.size.map(|side| side / unit);
        let to_screen = |p: [f64; 2]| {
            egui::pos2(
                rect.min.x + (origin[0] + p[0] * step_x[0] + p[1] * step_y[0]) as f32,
                rect.min.y + (origin[1] + p[0] * step_x[1] + p[1] * step_y[1]) as f32,
            )
        };
        let corners: Vec<egui::Pos2> = [[px, py], [px + w, py], [px + w, py + h], [px, py + h]]
            .map(to_screen)
            .to_vec();
        let stroke = ui.visuals().widgets.active.fg_stroke;
        ui.painter().add(egui::Shape::closed_line(corners, stroke));
    }
}

/// The point of the paper (in its units) under `at`, from the paper's origin and its two steps across and up, all in
/// the pane's own pixels. None when the steps are parallel.
fn sheet_point(
    origin: [f64; 2],
    step_x: [f64; 2],
    step_y: [f64; 2],
    at: [f64; 2],
) -> Option<[f64; 2]> {
    let (dx, dy) = (at[0] - origin[0], at[1] - origin[1]);
    let det = step_x[0] * step_y[1] - step_y[0] * step_x[1];
    if det.abs() < 1e-12 {
        return None;
    }
    let x = (dx * step_y[1] - step_y[0] * dy) / det;
    let y = (step_x[0] * dy - dx * step_x[1]) / det;
    Some([x, y])
}
