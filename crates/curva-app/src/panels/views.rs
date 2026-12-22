//! The Views panel (spec `layouts-and-views-panels.md` §2.2): every saved view in its folder, with
//! its scale, whether it is locked and the layouts it is on. A click shows the view in the active
//! viewport, as the view command's Restore does. The rows come from `Document::view_rows`, so this
//! file only draws them.

use crate::*;
use curva_document::view_rows::ViewRow;
use curva_document::{Grouping, PlaceError};

impl Curva {
    /// The Views panel's contents: each folder's heading, then its views.
    pub(crate) fn views_panel(&mut self, ui: &mut egui::Ui) {
        if self.doc.view_rows().is_empty() {
            ui.label(self.text.render(&Message::new("ui.views.none")));
            self.clone_controls(ui);
            return;
        }
        // The search narrows the list; the chosen grouping sets its headings (spec §2.2).
        let hint = self.text.render(&Message::new("ui.views.search"));
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.search)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        let names = [
            "ui.views.by_folder",
            "ui.views.by_kind",
            "ui.views.by_level",
        ]
        .map(|key| self.text.render(&Message::new(key)));
        let by = [Grouping::Folder, Grouping::Kind, Grouping::Level];
        let chosen = by
            .iter()
            .position(|group| *group == self.frames.views_ui.grouping)
            .unwrap_or(0);
        if let Some(index) = ui_kit::segmented(ui, &names, chosen) {
            self.frames.views_ui.grouping = by[index];
        }
        let search = self.frames.views_ui.search.clone();
        let groups = self
            .doc
            .view_rows_grouped(self.frames.views_ui.grouping, &search);
        if groups.is_empty() {
            ui.label(self.text.render(&Message::new("ui.views.no_match")));
        }
        let no_folder = self.text.render(&Message::new("ui.views.no_folder"));
        let mut shown: Option<String> = None;
        for (heading, rows) in groups {
            ui.strong(if heading.is_empty() {
                no_folder.clone()
            } else {
                heading
            });
            for row in &rows {
                // A row is dragged onto a sheet, and a click shows its view.
                let line = self.view_line(row);
                let id = egui::Id::new(("view row", row.name.clone()));
                let response = ui
                    .dnd_drag_source(id, ViewDrag(row.name.clone()), |ui| {
                        ui_kit::list_row(ui, false, false, |ui| ui_kit::row_words(ui, line))
                    })
                    .inner;
                if response.clicked() {
                    shown = Some(row.name.clone());
                }
            }
        }
        if let Some(name) = shown {
            self.show_view_row(&name);
        }
        self.clone_controls(ui);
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
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        response: &egui::Response,
    ) {
        // The outline shows while a view is dragged over the sheet, where it would go.
        ui_kit::drop_outline::<ViewDrag>(ui, response, rect);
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
        self.place_view_at(layout, view, Some(corner));
    }

    /// Places `view` on `layout` as a detail, at `near` when that spot is clear, else in the first
    /// clear space. One undo step, taken only when it is placed.
    fn place_view_at(&mut self, layout: u64, view: u64, near: Option<[f64; 2]>) -> bool {
        let before = self.doc.state().clone();
        let name = self
            .doc
            .view_by_id(view)
            .map(|v| v.name.clone())
            .unwrap_or_default();
        let sheet = self
            .doc
            .layout(layout)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        match self.doc.place_view_in_free_space(view, layout, near) {
            Ok(placed) => {
                self.doc.record_change(before);
                if placed.cropped {
                    let line = self
                        .text
                        .render(&Message::with("ui.views.placed_cropped", vec![name, sheet]));
                    self.notices.push(crate::notices::Notice::new(
                        line,
                        crate::notices::NoticeAction::None,
                    ));
                }
                true
            }
            // A view sits on one sheet: offer a copy of it on this one, as spec §4 says.
            Err(PlaceError::AlreadyPlaced(sheets)) => {
                let on = sheets
                    .first()
                    .and_then(|id| self.doc.layout(*id))
                    .map(|l| l.name.clone())
                    .unwrap_or_default();
                let line = self.text.render(&Message::with(
                    "ui.views.already_on",
                    vec![name.clone(), on, sheet.clone()],
                ));
                self.notices.push(crate::notices::Notice::new(
                    line,
                    crate::notices::NoticeAction::DuplicateOn { view: name, layout },
                ));
                false
            }
            Err(PlaceError::NoSpace) => {
                let line = self
                    .text
                    .render(&Message::with("ui.views.no_space", vec![name, sheet]));
                self.notices.push(crate::notices::Notice::new(
                    line,
                    crate::notices::NoticeAction::None,
                ));
                false
            }
            Err(_) => false,
        }
    }

    /// A copy of a view, made and placed on a sheet: the offer a refused placement makes.
    pub(crate) fn duplicate_onto_sheet(&mut self, view: &str, layout: u64) {
        let before = self.doc.state().clone();
        let Some(copy) = self.doc.duplicate_view(view) else {
            return;
        };
        self.doc.record_change(before);
        if let Some(id) = self.doc.saved_view(&copy).map(|saved| saved.id) {
            self.place_view_at(layout, id, None);
        }
    }

    /// A view dropped on a layout's row is placed in the sheet's first clear space.
    pub(crate) fn place_view_on_row(&mut self, layout: u64, name: &str) {
        let Some(view) = self.doc.saved_view(name).map(|saved| saved.id) else {
            return;
        };
        self.place_view_at(layout, view, None);
    }

    /// The clone folder controls (spec `layouts-and-views-panels.md` §2.4): a view copied once per
    /// level into a folder, and the copies of levels that are gone. Those are listed first and
    /// removed only when asked.
    fn clone_controls(&mut self, ui: &mut egui::Ui) {
        let heading = self.text.render(&Message::new("ui.views.clone"));
        let template_hint = self.text.render(&Message::new("ui.views.clone_template"));
        let folder_hint = self.text.render(&Message::new("ui.views.clone_folder"));
        let make = self.text.render(&Message::new("ui.views.make_clones"));
        let find = self.text.render(&Message::new("ui.views.find_stale"));
        let remove = self.text.render(&Message::new("ui.views.remove_stale"));
        let hint = self.text.render(&Message::new("ui.views.stale_hint"));
        let levels: Vec<(String, f64)> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| (level.name.clone(), level.elevation))
            .collect();
        ui.separator();
        ui.strong(heading);
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.template)
                .hint_text(template_hint)
                .desired_width(f32::INFINITY),
        );
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.folder)
                .hint_text(folder_hint)
                .desired_width(f32::INFINITY),
        );
        let template = self.frames.views_ui.template.trim().to_owned();
        let folder = self.frames.views_ui.folder.trim().to_owned();
        let ready = !template.is_empty() && !folder.is_empty();
        let (mut make_now, mut find_now) = (false, false);
        ui.horizontal(|ui| {
            make_now = ui.add_enabled(ready, egui::Button::new(make)).clicked();
            find_now = ui.add_enabled(ready, egui::Button::new(find)).clicked();
        });
        if make_now {
            let before = self.doc.state().clone();
            if !self
                .doc
                .add_clone_views(&template, &folder, &levels)
                .is_empty()
            {
                self.doc.record_change(before);
            }
        }
        if find_now {
            self.frames.views_ui.stale = self.doc.stale_clone_views(&template, &folder, &levels);
        }
        let stale = self.frames.views_ui.stale.clone();
        if stale.is_empty() {
            return;
        }
        ui.label(hint);
        for name in &stale {
            ui.label(name.as_str());
        }
        if ui.button(remove).clicked() {
            let before = self.doc.state().clone();
            let removed = stale
                .iter()
                .filter(|name| self.doc.delete_view(name.as_str()))
                .count();
            if removed > 0 {
                self.doc.record_change(before);
            }
            self.frames.views_ui.stale.clear();
        }
    }
}

/// The Views panel's own state: what the clone folder controls hold, and the copies found for
/// levels that are gone.
#[derive(Default)]
pub(crate) struct ViewsUi {
    /// The view to copy, one for each level.
    template: String,
    /// The folder the copies go in.
    folder: String,
    /// The copies of levels that are gone, once looked for; removed only when asked.
    stale: Vec<String>,
    /// What the search box holds: the views whose name, kind or folder contain it.
    search: String,
    /// How the list is grouped: by folder, kind or level.
    grouping: Grouping,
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
