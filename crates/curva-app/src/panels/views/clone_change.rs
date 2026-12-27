//! Changing a clone folder's set-up view and its levels, from the Views panel (spec
//! `layouts-and-views-panels.md` §2.2). The set-up view is named in the template field, and each
//! level is ticked to keep it. A view a level takes out that sits on a sheet is asked about, and is
//! kept as an ordinary view unless the question is answered Yes.

use crate::*;
use eframe::egui;

impl Curva {
    /// Opens the change form for a clone folder, with each level ticked as the folder makes it now.
    pub(super) fn start_clone_change(&mut self, folder: &str) {
        let Some(clones) = self.doc.clone_folder(folder) else {
            return;
        };
        let made: Vec<u64> = clones.views.keys().copied().collect();
        let template = self
            .doc
            .view_by_id(clones.from)
            .map(|view| view.name.clone())
            .unwrap_or_default();
        let levels = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| (level.id, level.name.clone(), made.contains(&level.id)))
            .collect();
        let state = &mut self.frames.views_ui;
        state.clone_change = Some(folder.to_owned());
        state.clone_levels = levels;
        state.template = template;
    }

    /// The change buttons of the clone folders, and the form of the one being changed.
    pub(super) fn clone_change_form(&mut self, ui: &mut egui::Ui) {
        let folders: Vec<String> = self
            .doc
            .clone_folders()
            .iter()
            .map(|c| c.folder.clone())
            .collect();
        if folders.is_empty() {
            return;
        }
        let change = self.text.render(&Message::new("ui.views.change_clone"));
        for folder in &folders {
            if ui.button(format!("{folder}: {change}")).clicked() {
                self.start_clone_change(folder);
            }
        }
        let Some(folder) = self.frames.views_ui.clone_change.clone() else {
            return;
        };
        ui.separator();
        ui.strong(folder.as_str());
        for (_, name, kept) in &mut self.frames.views_ui.clone_levels {
            ui.checkbox(kept, name.as_str());
        }
        let hint = self.text.render(&Message::new("ui.views.clone_template"));
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.template)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        let kept: Vec<u64> = self
            .frames
            .views_ui
            .clone_levels
            .iter()
            .filter(|level| level.2)
            .map(|level| level.0)
            .collect();
        let template = self.frames.views_ui.template.trim().to_owned();
        let from = self.doc.saved_view(&template).map(|saved| saved.id);
        let apply = self
            .text
            .render(&Message::new("ui.views.change_clone_apply"));
        let cancel = self
            .text
            .render(&Message::new("ui.views.change_clone_cancel"));
        let on_sheets = self.doc.clone_views_on_sheets(&folder, &kept);
        // The question only shows when a view a level takes out sits on a sheet. No is the default.
        let question = self.text.render(&Message::new("ui.views.change_clone_ask"));
        let remove = self
            .text
            .render(&Message::new("ui.views.change_clone_remove"));
        if !on_sheets.is_empty() {
            ui.label(format!("{}: {}", on_sheets.join(", "), question));
            ui.checkbox(&mut self.frames.views_ui.clone_remove_on_sheets, remove);
        }
        let remove_on_sheets = self.frames.views_ui.clone_remove_on_sheets;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(from.is_some() && !kept.is_empty(), egui::Button::new(apply))
                .clicked()
            {
                if let Some(from) = from {
                    self.undoable(|doc| {
                        let _ = doc.change_clone_folder(&folder, from, &kept, remove_on_sheets);
                    });
                }
                self.frames.views_ui.clone_change = None;
                self.frames.views_ui.clone_remove_on_sheets = false;
            }
            if ui.button(cancel).clicked() {
                self.frames.views_ui.clone_change = None;
                self.frames.views_ui.clone_remove_on_sheets = false;
            }
        });
    }
}
