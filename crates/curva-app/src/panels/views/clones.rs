//! The dialog of a clone folder: its name, its set-up view and its levels, with what it will make.

use crate::*;
use curva_document::clone_folders::CloneError;
use std::collections::BTreeSet;

/// A clone folder being set up.
pub(super) struct Draft {
    /// The folder it changes, or `None` for a new one.
    folder: Option<String>,
    name: String,
    from: Option<u64>,
    levels: BTreeSet<u64>,
    /// Why it was not made, as a line under the levels.
    refused: Option<CloneError>,
}

impl Curva {
    /// Opens the dialog: for the clone folder called `folder`, or a new one with every level.
    pub(super) fn set_up_clones(&mut self, folder: Option<String>) {
        let levels = self.doc.state().levels.highest_first();
        let all = levels.iter().map(|level| level.id);
        let there = folder
            .as_deref()
            .and_then(|name| self.doc.clone_folder(name));
        let draft = match there {
            Some(clones) => Draft {
                name: clones.folder.clone(),
                from: Some(clones.from),
                levels: all.filter(|id| !clones.left_out.contains(id)).collect(),
                refused: None,
                folder,
            },
            None => Draft {
                folder: None,
                name: self.text.render(&Message::new("ui.views.clones_named")),
                from: self.set_up_choices().first().map(|(id, _)| *id),
                levels: all.collect(),
                refused: None,
            },
        };
        self.frames.views_ui.clones = Some(draft);
    }

    /// The views that can set a clone folder up: plans first, and none that such a folder made.
    fn set_up_choices(&self) -> Vec<(u64, String)> {
        let views = self.doc.views().iter();
        let mut views: Vec<_> = views
            .filter(|view| self.doc.clone_of_view(view.id).is_none())
            .collect();
        views.sort_by_key(|view| super::Kind::of(&view.kind) != super::Kind::Plan);
        views
            .iter()
            .map(|view| (view.id, view.name.clone()))
            .collect()
    }

    /// The dialog, while one is being set up.
    pub(crate) fn clone_folder_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.frames.views_ui.clones.take() else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let (title, done) = match &draft.folder {
            Some(name) => {
                let title = Message::with("ui.views.clones_levels", vec![name.clone()]);
                (self.text.render(&title), say("ui.views.clones_done"))
            }
            None => (say("ui.views.clones_new"), say("ui.views.clones_create")),
        };
        let buttons = [
            ui_kit::main_choice(done),
            ui_kit::other_choice(say("ui.close.cancel")),
        ];
        let answer = ui_kit::dialog(ctx, "clones", &title, &buttons, |ui| {
            self.clone_fields(ui, &mut draft);
        });
        match answer {
            Some(0) => {
                if let Err(refused) = self.make_clones(&draft) {
                    draft.refused = Some(refused);
                    self.frames.views_ui.clones = Some(draft);
                }
            }
            Some(_) => {}
            None => self.frames.views_ui.clones = Some(draft),
        }
    }

    fn clone_fields(&self, ui: &mut egui::Ui, draft: &mut Draft) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        if draft.folder.is_none() {
            ui_kit::form_row(ui, say("ui.views.clones_name"), |ui| {
                let width = ui.available_width();
                ui.add(ui_kit::field(&mut draft.name).desired_width(width));
            });
        }
        let choices = self.set_up_choices();
        let from = choices.iter().find(|(id, _)| Some(*id) == draft.from);
        let from = from.map_or_else(|| say("ui.views.clones_none"), |(_, name)| name.clone());
        ui_kit::form_row(ui, say("ui.views.clones_from"), |ui| {
            let id = ui.scope_id().with("set-up view");
            ui_kit::dropdown(ui, id, from.clone(), |ui| {
                for (id, name) in &choices {
                    if ui_kit::choice(ui, draft.from == Some(*id), name.as_str()).clicked() {
                        draft.from = Some(*id);
                    }
                }
            });
        });
        let levels = self.doc.state().levels.highest_first();
        for level in levels.iter().rev() {
            let mut on = draft.levels.contains(&level.id);
            if ui_kit::tick_row(ui, &mut on, &level.name).changed() {
                if on {
                    draft.levels.insert(level.id);
                } else {
                    draft.levels.remove(&level.id);
                }
            }
        }
        let line = if let Some(refused) = draft.refused {
            say(match refused {
                CloneError::NoName => "ui.views.clones_no_name",
                CloneError::NameTaken => "ui.views.clones_taken",
                CloneError::NoView => "ui.views.clones_no_view",
            })
        } else if levels.is_empty() {
            say("ui.views.clones_no_levels")
        } else {
            let makes = vec![draft.levels.len().to_string(), from];
            let line = Message::with("ui.views.clones_makes", makes);
            self.text.render(&line)
        };
        ui.label(ui_kit::quiet(line));
    }

    fn make_clones(&mut self, draft: &Draft) -> Result<(), CloneError> {
        let from = draft.from.ok_or(CloneError::NoView)?;
        let levels: Vec<u64> = draft.levels.iter().copied().collect();
        match &draft.folder {
            Some(folder) => self.doc.change_clone_folder(folder, from, &levels),
            None => self.doc.add_clone_folder(&draft.name, from, &levels),
        }
    }
}
