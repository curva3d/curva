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
            if ui.selectable_label(false, self.view_line(row)).clicked() {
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
