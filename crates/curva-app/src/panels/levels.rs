//! The Levels panel (spec `docs/specs/levels.md`): the building's floors, highest first. Add one,
//! rename it, type its height, delete it, and click one to make it the level new walls are drawn
//! on. Each change is one undo step.

use crate::panels::opo_properties::committed_number;
use crate::*;

/// What a row asked for.
enum Change {
    Current(u64),
    Rename(u64, String),
    Height(u64, f64),
    Delete(u64),
}

/// The first of `Level 2`, `Level 3`… (as `numbered` words it) that no level has.
fn free_name(
    levels: &curva_document::levels::Levels,
    numbered: impl Fn(usize) -> String,
) -> String {
    let mut n = levels.highest_first().len() + 1;
    while levels.named(&numbered(n)).is_some() {
        n += 1;
    }
    numbered(n)
}

impl Curva {
    pub(crate) fn levels_panel(&mut self, ui: &mut egui::Ui) {
        let state = self.doc.state();
        let unit = state.unit;
        let current = state.levels.current().map(|l| l.id);
        let rows: Vec<(u64, String, f64, usize)> = state
            .levels
            .highest_first()
            .iter()
            .map(|l| {
                let walls = self.doc.walls_on_level(l.id).len();
                (l.id, l.name.clone(), l.elevation, walls)
            })
            .collect();
        let mut change = None;
        let mut plan = None;
        for (id, name, elevation, walls) in &rows {
            ui.horizontal(|ui| {
                if ui.radio(current == Some(*id), "").clicked() {
                    change = Some(Change::Current(*id));
                }
                let key = ui.make_persistent_id(("level-name", *id));
                let mut text = ui
                    .data(|d| d.get_temp::<String>(key))
                    .unwrap_or_else(|| name.clone());
                let response = ui.add(egui::TextEdit::singleline(&mut text).desired_width(120.0));
                if response.changed() {
                    ui.data_mut(|d| d.insert_temp(key, text.clone()));
                }
                if response.lost_focus() {
                    ui.data_mut(|d| d.remove::<String>(key));
                    if text != *name {
                        change = Some(Change::Rename(*id, text));
                    }
                }
                let key = ui.make_persistent_id(("level-height", *id));
                let speed = unit.tolerance() * 100.0;
                if let Some(height) = committed_number(ui, key, *elevation, -1e9..=1e9, speed) {
                    change = Some(Change::Height(*id, height));
                }
                ui.label(unit.symbol());
                let new_plan = self.text.render(&Message::new("ui.views.new_plan"));
                if ui.button(new_plan).clicked() {
                    plan = Some(*id);
                }
                let delete = self.text.render(&Message::new("ui.levels.delete"));
                let button = ui.add_enabled(*walls == 0, egui::Button::new(delete));
                if *walls > 0 {
                    let why = Message::with("ui.levels.has_walls", vec![walls.to_string()]);
                    button.on_disabled_hover_text(self.text.render(&why));
                } else if button.clicked() {
                    change = Some(Change::Delete(*id));
                }
            });
        }
        let add = if rows.is_empty() {
            "ui.levels.add_ground"
        } else {
            "ui.levels.add"
        };
        if ui.button(self.text.render(&Message::new(add))).clicked() {
            self.add_level();
        }
        self.place_each_buttons(ui);
        if let Some(id) = plan {
            self.views_undoable(|app| app.doc.make_view_from_level(id));
        }
        if let Some(change) = change {
            self.apply_level_change(change);
        }
    }

    /// One Place each on its own layout button per clone folder: the same as the Views panel's,
    /// with the default title block on the plain sheets.
    fn place_each_buttons(&mut self, ui: &mut egui::Ui) {
        let folders: Vec<String> = self
            .doc
            .clone_folders()
            .iter()
            .map(|c| c.folder.clone())
            .collect();
        let mut place_each = None;
        for folder in &folders {
            let label = format!(
                "{} ({folder})",
                self.text.render(&Message::new("ui.views.each_on_sheet"))
            );
            if ui.button(label).clicked() {
                place_each = Some(folder.clone());
            }
        }
        if let Some(folder) = place_each {
            let with_block = !self.frames.layouts_ui.no_title_block;
            self.undoable(|doc| {
                let before: Vec<u64> = doc.layouts().iter().map(|l| l.id).collect();
                doc.place_each_on_sheet(&folder, None);
                Self::block_new_plain_sheets(doc, &before, with_block);
            });
        }
    }

    /// Applies one change to a level, as one undo step.
    fn apply_level_change(&mut self, change: Change) {
        let with_block = !self.frames.layouts_ui.no_title_block;
        self.undoable(|doc| {
            let before: Vec<u64> = doc.layouts().iter().map(|l| l.id).collect();
            match change {
                Change::Current(id) => {
                    doc.set_current_level(id);
                }
                Change::Rename(id, name) => {
                    doc.rename_level(id, &name);
                }
                Change::Height(id, height) => {
                    doc.set_level_elevation(id, height);
                }
                Change::Delete(id) => {
                    doc.remove_level(id);
                }
            }
            Self::block_new_plain_sheets(doc, &before, with_block);
            // Walls move and stretch with their levels.
            doc.refresh_history();
        });
    }

    /// Gives each sheet made since `before` the default title block, when its clone folder places
    /// its levels plainly: the same as Place each on its own layout gives.
    fn block_new_plain_sheets(
        doc: &mut curva_document::Document,
        before: &[u64],
        with_block: bool,
    ) {
        if !with_block {
            return;
        }
        let made: Vec<(u64, Option<String>)> = doc
            .layouts()
            .iter()
            .filter(|l| !before.contains(&l.id))
            .map(|l| (l.id, l.folder().map(str::to_owned)))
            .collect();
        for (id, folder) in made {
            if folder.is_some_and(|f| doc.sheet_template_for(&f).is_none()) {
                curva_commands::commands::add_default_block(doc, id);
            }
        }
    }

    /// Adds the ground floor, or a level a storey above the highest.
    fn add_level(&mut self) {
        let levels = &self.doc.state().levels;
        let name = if levels.is_empty() {
            self.text.render(&Message::new("ui.levels.ground"))
        } else {
            free_name(levels, |n| {
                let numbered = Message::with("ui.levels.numbered", vec![n.to_string()]);
                self.text.render(&numbered)
            })
        };
        let elevation = levels.offered_elevation(self.doc.state().unit);
        let with_block = !self.frames.layouts_ui.no_title_block;
        self.undoable(|doc| {
            let before: Vec<u64> = doc.layouts().iter().map(|l| l.id).collect();
            doc.add_level(&name, elevation);
            Self::block_new_plain_sheets(doc, &before, with_block);
            doc.refresh_history();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::free_name;
    use curva_document::Document;

    fn shapes_on(doc: &Document, sheet: u64) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.space == Some(sheet))
            .count()
    }

    /// A sheet already in the folder, then one made after it, the folder being plain.
    fn plain_folder_with_old_and_new_sheet() -> (Document, u64, u64, Vec<u64>) {
        let mut doc = Document::default();
        let paper = || curva_document::layouts::paper_size("A3").unwrap();
        let old = doc.add_layout("Old".to_owned(), paper(), true);
        doc.add_layout_folder("Plans");
        doc.place_layout(old, Some("Plans"), None);
        let before: Vec<u64> = doc.layouts().iter().map(|l| l.id).collect();
        let made = doc.add_layout("New".to_owned(), paper(), true);
        doc.place_layout(made, Some("Plans"), None);
        (doc, old, made, before)
    }

    #[test]
    fn a_sheet_made_now_gets_the_block_and_an_older_one_is_left_alone() {
        let (mut doc, old, made, before) = plain_folder_with_old_and_new_sheet();
        crate::Curva::block_new_plain_sheets(&mut doc, &before, true);
        assert_eq!(shapes_on(&doc, old), 0);
        assert!(shapes_on(&doc, made) > 0);
    }

    #[test]
    fn the_no_title_block_choice_leaves_a_new_sheet_bare() {
        let (mut doc, _, made, before) = plain_folder_with_old_and_new_sheet();
        crate::Curva::block_new_plain_sheets(&mut doc, &before, false);
        assert_eq!(shapes_on(&doc, made), 0);
    }

    #[test]
    fn a_new_level_takes_a_number_no_level_has() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0);
        doc.add_level("Level 3", 3000.0);
        let name = free_name(&doc.state().levels, |n| format!("Level {n}"));
        assert_eq!(name, "Level 4");
    }
}
