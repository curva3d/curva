//! The views on a layout, listed under its row: a click opens the layout with that detail chosen.

use super::Asked;
use crate::panels::views::kind_icon;
use crate::*;
use curva_document::default_view_folder;
use curva_document::layouts::{Detail, Layout, scale_text};

impl Curva {
    pub(super) fn placed_rows(&self, ui: &mut egui::Ui, layout: &Layout) -> Option<Asked> {
        let mut asked = None;
        let open = self.open_layout() == Some(layout.id);
        for detail in &layout.details {
            let chosen = open && self.doc.selection().contains(&detail.frame);
            let row = ui_kit::list_row(ui, chosen, false, |ui| {
                ui_kit::tight(ui);
                ui_kit::tree_indent(ui, 1.0);
                ui_kit::tree_icon(ui, kind_icon(default_view_folder(&detail.projection)));
                let scale = |ui: &mut egui::Ui| {
                    if let Some(scale) = detail.scale {
                        ui_kit::row_words(ui, ui_kit::quiet(scale_text(scale)));
                    }
                };
                let name = self.detail_name(detail);
                ui_kit::row_marks(ui, scale, |ui| ui_kit::row_words(ui, name));
            });
            ui_checks::note_spot(ui.ctx(), ("placed", &self.detail_name(detail)), row.rect);
            if row.clicked() {
                asked = Some(Asked::Detail(layout.id, detail.frame));
            }
        }
        asked
    }

    /// The view a detail shows, or what it looks from when it shows none of the saved ones.
    fn detail_name(&self, detail: &Detail) -> String {
        let view = detail.view.and_then(|id| self.doc.view_by_id(id));
        if let Some(view) = view {
            return view.name.clone();
        }
        StandardView::from_key(&detail.projection).map_or_else(
            || detail.projection.clone(),
            |view| self.text.render(&Message::new(view_label(view))),
        )
    }
}
