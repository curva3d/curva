//! The Views panel (spec `layouts-and-views-panels.md` §2.2): every saved view in its folder, with
//! its scale, whether it is locked and the layouts it is on. A click shows the view in the active
//! viewport, as the view command's Restore does. The rows come from `Document::view_rows`, so this
//! file only draws them.

use crate::*;
use curva_document::view_rows::ViewRow;

impl Curva {
    /// The Views panel's contents: each folder's heading, then its views.
    pub(crate) fn views_panel(&mut self, ui: &mut egui::Ui) {
        let rows = self.doc.view_rows();
        if rows.is_empty() {
            ui.label(self.text.render(&Message::new("ui.views.none")));
            return;
        }
        let mut shown: Option<String> = None;
        let mut folder: Option<Option<String>> = None;
        for row in &rows {
            if folder.as_ref() != Some(&row.folder) {
                folder = Some(row.folder.clone());
                let heading = row
                    .folder
                    .clone()
                    .unwrap_or_else(|| self.text.render(&Message::new("ui.views.no_folder")));
                ui.strong(heading);
            }
            // A row is dragged onto a sheet, and a click shows its view.
            let line = self.view_line(row);
            let id = egui::Id::unique(("view row", row.name.clone()));
            let response = ui
                .dnd_drag_source(id, ViewDrag(row.name.clone()), |ui| {
                    ui_kit::list_row(ui, false, false, |ui| ui_kit::row_words(ui, line))
                })
                .inner;
            if response.clicked() {
                shown = Some(row.name.clone());
            }
        }
        if let Some(name) = shown {
            self.show_view_row(&name);
        }
    }

    /// A row's text: its name, its scale, whether it is locked, and where it is placed.
    fn view_line(&self, row: &ViewRow) -> String {
        let mut parts = vec![row.name.clone()];
        if let Some(scale) = row.scale {
            parts.push(curva_document::layouts::scale_text(scale));
        }
        if row.locked {
            parts.push(self.text.render(&Message::new("ui.views.locked")));
        }
        parts.push(match row.placed_on.len() {
            0 => self.text.render(&Message::new("ui.views.not_placed")),
            n => self
                .text
                .render(&Message::with("ui.views.placed", vec![n.to_string()])),
        });
        parts.join("  ·  ")
    }

    /// A click on a row shows its view in the active viewport: the view is restored to the pane,
    /// and the document is told it is the active view, so new annotation joins it.
    pub(crate) fn show_view_row(&mut self, name: &str) {
        self.restore_view(name);
        self.sync_active_view();
    }
}

/// A view dragged from its row in the panel, by its name, to a sheet.
#[derive(Clone)]
pub(crate) struct ViewDrag(String);

/// The sheet point under a screen position, given where the sheet's origin and its unit steps along
/// x and y fall on screen, in pixels. `None` when the steps are parallel (the sheet seen edge on).
pub(crate) fn sheet_point(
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

impl Curva {
    /// A view dropped on the open sheet is placed as a detail at the pointer, showing the view
    /// (spec §4: a view dragged from the panel onto a layout). Nothing happens unless a sheet is
    /// open and the drop is on `pane`'s area.
    pub(crate) fn drop_view_on_sheet(
        &mut self,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        response: &egui::Response,
    ) {
        let Some(drag) = response.dnd_release_payload::<ViewDrag>() else {
            return;
        };
        let (Some(layout), Some(at)) = (self.open_layout(), response.hover_pos()) else {
            return;
        };
        let Some(view) = self.doc.saved_view(&drag.0).map(|saved| saved.id) else {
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
        let local = [f64::from(at.x - rect.min.x), f64::from(at.y - rect.min.y)];
        let Some(corner) = sheet_point(origin, step(x), step(y), local) else {
            return;
        };
        // Recorded before the change, so Undo takes the detail back.
        let before = self.doc.state().clone();
        if self.doc.place_view_at(layout, view, corner).is_ok() {
            self.doc.record_change(before);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sheet_point;

    #[test]
    fn a_screen_point_is_its_place_on_the_sheet() {
        // The sheet's origin at (10, 20) on screen, one unit two pixels along x and down 2 pixels per
        // unit along y: a point three units along and four down is at (16, 12).
        let got = sheet_point([10.0, 20.0], [2.0, 0.0], [0.0, -2.0], [16.0, 12.0]).unwrap();
        assert!((got[0] - 3.0).abs() < 1e-9 && (got[1] - 4.0).abs() < 1e-9);
        // Parallel steps have no inverse: the sheet seen edge on.
        assert!(sheet_point([0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [1.0, 1.0]).is_none());
    }
}
