//! The clone folder forms of the Views panel (spec `layouts-and-views-panels.md` §2.4): making a folder
//! of views, one per level, and changing its set-up view and its levels, each level ticked or not.

use crate::*;

impl Curva {
    /// The clone folder controls (spec `layouts-and-views-panels.md` §2.4): a view copied once per
    /// level into a folder, and the copies of levels that are gone. Those are listed first and
    /// removed only when asked.
    pub(super) fn clone_controls(&mut self, ui: &mut egui::Ui) {
        let heading = self.text.render(&Message::new("ui.views.clone"));
        let template_hint = self.text.render(&Message::new("ui.views.clone_template"));
        let folder_hint = self.text.render(&Message::new("ui.views.clone_folder"));
        let make = self.text.render(&Message::new("ui.views.make_clones"));
        // Every level, by id, each ticked as the form has it: the clone folder follows the levels
        // on its own from here.
        let now: Vec<(u64, String)> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| (level.id, level.name.clone()))
            .collect();
        let before = std::mem::take(&mut self.frames.views_ui.make_levels);
        self.frames.views_ui.make_levels = synced_levels(&before, now);
        ui.separator();
        ui.strong(heading);
        clone_fields(
            ui,
            &mut self.frames.views_ui.template,
            template_hint,
            &mut self.frames.views_ui.make_levels,
        );
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.folder)
                .hint_text(folder_hint)
                .desired_width(f32::INFINITY),
        );
        let template = self.frames.views_ui.template.trim().to_owned();
        let folder = self.frames.views_ui.folder.trim().to_owned();
        let chosen = ticked(&self.frames.views_ui.make_levels);
        let ready = !template.is_empty() && !folder.is_empty();
        if ui.add_enabled(ready, egui::Button::new(make)).clicked() {
            // The set-up view is named in the template field; the folder is made from it.
            if let Some(from) = self.doc.saved_view(&template).map(|saved| saved.id) {
                self.views_undoable(|app| app.doc.add_clone_folder(&folder, from, &chosen));
            }
        }
        self.each_on_sheet_controls(ui, &folder);
        self.stale_clone_controls(ui);
    }

    /// The copies of removed levels, in each clone folder that has any: how many, their names, and
    /// a control to remove them. Nothing goes until it is asked; a copy on a sheet stays unless its
    /// tick is set. Removing is one undo step.
    fn stale_clone_controls(&mut self, ui: &mut egui::Ui) {
        let folders: Vec<String> = self
            .doc
            .clone_folders()
            .iter()
            .map(|clones| clones.folder.clone())
            .collect();
        for folder in folders {
            let stale = self.doc.stale_clone_views(&folder);
            if stale.is_empty() {
                continue;
            }
            let names = stale
                .iter()
                .map(|(_, name, _)| name.clone())
                .collect::<Vec<_>>()
                .join(", ");
            let count = stale.len().to_string();
            ui.label(self.text.render(&Message::with(
                "ui.views.stale_count",
                vec![count, folder.clone(), names],
            )));
            let id = ui
                .scope_id()
                .with(("stale copies on sheets", folder.clone()));
            let mut on_sheets: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
            let tick = self.text.render(&Message::new("ui.views.stale_on_sheets"));
            ui.checkbox(&mut on_sheets, tick);
            ui.data_mut(|d| d.insert_temp(id, on_sheets));
            let remove = self.text.render(&Message::new("ui.views.remove_stale"));
            let hint = self.text.render(&Message::new("ui.views.stale_hint"));
            if ui.button(remove).on_hover_text(hint).clicked() {
                self.views_undoable(|app| {
                    app.doc.remove_stale_clone_views(&folder, on_sheets);
                });
            }
        }
    }

    /// Places each level of a clone folder on a sheet of its own. The
    /// title block is chosen from the model's templates; the folder keeps the choice.
    fn each_on_sheet_controls(&mut self, ui: &mut egui::Ui, folder: &str) {
        let each = self.text.render(&Message::new("ui.views.each_on_sheet"));
        let plain = self.text.render(&Message::new("ui.views.plain_sheet"));
        let id = ui.scope_id().with(("clone sheet template", folder));
        let stored: Option<Option<u64>> = ui.data(|d| d.get_temp(id));
        let mut choice = stored.unwrap_or_else(|| self.doc.sheet_template_for(folder));
        let shown = match choice {
            Some(sheet) => self
                .doc
                .layout(sheet)
                .map_or_else(|| plain.clone(), |found| found.name.clone()),
            None => plain.clone(),
        };
        let templates: Vec<(u64, String)> = self
            .doc
            .templates()
            .iter()
            .map(|sheet| (sheet.id, sheet.name.clone()))
            .collect();
        egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut choice, None, plain.as_str());
                for (sheet, name) in &templates {
                    ui.selectable_value(&mut choice, Some(*sheet), name.as_str());
                }
            });
        ui.data_mut(|d| d.insert_temp(id, Some(choice)));
        let ready = self.doc.clone_folder(folder).is_some();
        if ui.add_enabled(ready, egui::Button::new(each)).clicked() {
            let before = self.doc.state().clone();
            let sheets_before: Vec<u64> = self.doc.layouts().iter().map(|l| l.id).collect();
            if self.doc.place_each_on_sheet(folder, choice) {
                // Plain sheets get the default title block; sheets from a template have their own.
                if choice.is_none() && !self.frames.layouts_ui.no_title_block {
                    let made: Vec<u64> = self
                        .doc
                        .layouts()
                        .iter()
                        .map(|l| l.id)
                        .filter(|id| !sheets_before.contains(id))
                        .collect();
                    for sheet in made {
                        curva_commands::commands::add_default_block(&mut self.doc, sheet);
                    }
                }
                self.doc.record_change(before);
            }
        }
    }
}

/// A clone folder being changed while its form is open.
#[derive(Default)]
pub(crate) struct CloneChange {
    folder: String,
    template: String,
    /// Each level, its name, and whether it stays in the folder.
    levels: Vec<(u64, String, bool)>,
    /// The views on sheets that the change would remove, while the user is asked.
    asking: Option<Vec<String>>,
    /// Why the last change failed, shown in the form.
    message: Option<String>,
}

/// The clone form's fields, shared by making a folder and changing one: the set-up view's name and
/// each level with its tick.
fn clone_fields(
    ui: &mut egui::Ui,
    template: &mut String,
    hint: String,
    levels: &mut [(u64, String, bool)],
) {
    ui.add(
        egui::TextEdit::singleline(template)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
    for (_, name, included) in levels.iter_mut() {
        ui.checkbox(included, name.as_str());
    }
}

/// The levels of a clone form, each with its tick: a level the form did not have starts ticked.
fn synced_levels(
    before: &[(u64, String, bool)],
    now: Vec<(u64, String)>,
) -> Vec<(u64, String, bool)> {
    now.into_iter()
        .map(|(id, name)| {
            let on = before
                .iter()
                .find(|(old, _, _)| *old == id)
                .is_none_or(|(_, _, on)| *on);
            (id, name, on)
        })
        .collect()
}

/// The ids of the levels that are ticked.
fn ticked(levels: &[(u64, String, bool)]) -> Vec<u64> {
    levels
        .iter()
        .filter(|(_, _, on)| *on)
        .map(|(id, _, _)| *id)
        .collect()
}

impl Curva {
    /// Opens the change form of the clone folder `folder`: its set-up view and its levels, each
    /// ticked as the folder has them now.
    pub(super) fn start_clone_change(&mut self, folder: &str) {
        let Some(clones) = self.doc.clone_folder(folder) else {
            return;
        };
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
            .map(|level| {
                (
                    level.id,
                    level.name.clone(),
                    !clones.left_out.contains(&level.id),
                )
            })
            .collect();
        self.frames.views_ui.change = Some(CloneChange {
            folder: folder.to_owned(),
            template,
            levels,
            asking: None,
            message: None,
        });
    }

    /// The change form of the clone folder being changed, when one is open. It asks first when the
    /// change would remove views that sit on sheets, and says why a change failed.
    pub(super) fn clone_change_form(&mut self, ui: &mut egui::Ui) {
        let Some(mut change) = self.frames.views_ui.change.take() else {
            return;
        };
        let hint = self.text.render(&Message::new("ui.views.clone_template"));
        let apply_label = self
            .text
            .render(&Message::new("ui.views.change_clone_apply"));
        let cancel = self
            .text
            .render(&Message::new("ui.views.change_clone_cancel"));
        let ask = self.text.render(&Message::new("ui.views.change_clone_ask"));
        let remove = self
            .text
            .render(&Message::new("ui.views.change_clone_remove"));
        let keep = self
            .text
            .render(&Message::new("ui.views.change_clone_keep"));
        let (mut apply, mut close, mut answer) = (false, false, None);
        ui.separator();
        ui.strong(change.folder.clone());
        clone_fields(ui, &mut change.template, hint, &mut change.levels);
        if let Some(message) = change.message.clone() {
            ui.label(message);
        }
        if let Some(names) = change.asking.clone() {
            ui.label(format!("{} {}", ask, names.join(", ")));
            ui.horizontal(|ui| {
                if ui.button(remove).clicked() {
                    answer = Some(true);
                }
                if ui.button(keep).clicked() {
                    answer = Some(false);
                }
                if ui.button(cancel).clicked() {
                    close = true;
                }
            });
        } else {
            ui.horizontal(|ui| {
                if ui.button(apply_label).clicked() {
                    apply = true;
                }
                if ui.button(cancel).clicked() {
                    close = true;
                }
            });
        }
        let chosen = ticked(&change.levels);
        match answer {
            Some(remove_on_sheets) => {
                close |= self.finish_clone_change(&mut change, &chosen, remove_on_sheets);
            }
            None if apply => {
                let on_sheets = self.doc.clone_views_on_sheets(&change.folder, &chosen);
                if on_sheets.is_empty() {
                    close |= self.finish_clone_change(&mut change, &chosen, false);
                } else {
                    change.asking = Some(on_sheets);
                }
            }
            None => {}
        }
        if !close {
            self.frames.views_ui.change = Some(change);
        }
    }

    /// Makes the change; true when the form may close. On a failure the form keeps open and says why.
    fn finish_clone_change(
        &mut self,
        change: &mut CloneChange,
        chosen: &[u64],
        remove_on_sheets: bool,
    ) -> bool {
        match self.apply_clone_change(change, chosen, remove_on_sheets) {
            None => true,
            Some(key) => {
                change.message = Some(self.text.render(&Message::new(key)));
                false
            }
        }
    }

    /// Makes the change to the clone folder as one undo step. Returns the key of the message for a
    /// failure, or None when it was made.
    fn apply_clone_change(
        &mut self,
        change: &CloneChange,
        chosen: &[u64],
        remove_on_sheets: bool,
    ) -> Option<&'static str> {
        let Some(from) = self.doc.saved_view(&change.template).map(|view| view.id) else {
            return Some("ui.views.change_clone_no_view");
        };
        match self.views_undoable(|app| {
            app.doc
                .change_clone_folder(&change.folder, from, chosen, remove_on_sheets)
        }) {
            Ok(()) => None,
            Err(_) if self.doc.clone_folder(&change.folder).is_none() => {
                Some("error.clone_no_folder")
            }
            Err(_) => Some("ui.views.change_clone_no_view"),
        }
    }
}
