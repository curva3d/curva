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
    Shown(u64, bool),
    Isolate(u64),
    ShowAll,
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

/// One level as its row in the panel shows it.
struct LevelRow<'a> {
    id: u64,
    name: &'a str,
    elevation: f64,
    walls: usize,
    shown: bool,
    current: bool,
}

impl Curva {
    pub(crate) fn levels_panel(&mut self, ui: &mut egui::Ui) {
        let state = self.doc.state();
        let current = state.levels.current().map(|l| l.id);
        let rows: Vec<(u64, String, f64, usize, bool)> = state
            .levels
            .highest_first()
            .iter()
            .map(|l| {
                let walls = self.doc.walls_on_level(l.id).len();
                (l.id, l.name.clone(), l.elevation, walls, !l.hidden)
            })
            .collect();
        let mut change = None;
        let mut plan = None;
        for (id, name, elevation, walls, shown) in &rows {
            let row = LevelRow {
                id: *id,
                name,
                elevation: *elevation,
                walls: *walls,
                shown: *shown,
                current: current == Some(*id),
            };
            self.level_row(ui, &row, &mut change, &mut plan);
        }
        self.level_list_footer(ui, rows.is_empty(), &mut change);
        if let Some(change) = change {
            self.apply_level_change(change);
        }
        if let Some(id) = plan {
            self.level_floor_plan(id);
        }
    }

    /// One level's row: its current choice, its show box, isolate and floor plan, its name, its
    /// height and its delete. A change it asks for is left in `change`, and a floor plan in `plan`.
    fn level_row(
        &mut self,
        ui: &mut egui::Ui,
        row: &LevelRow<'_>,
        change: &mut Option<Change>,
        plan: &mut Option<u64>,
    ) {
        let id = row.id;
        let unit = self.doc.state().unit;
        ui.horizontal(|ui| {
            if ui.radio(row.current, "").clicked() {
                *change = Some(Change::Current(id));
            }
            let mut shown_now = row.shown;
            let eye = ui.add_enabled(!row.current, egui::Checkbox::new(&mut shown_now, ""));
            if row.current {
                eye.on_disabled_hover_text(
                    self.text.render(&Message::new("ui.levels.current_shown")),
                );
            } else if eye
                .on_hover_text(self.text.render(&Message::new("ui.levels.show")))
                .changed()
            {
                *change = Some(Change::Shown(id, shown_now));
            }
            if ui
                .small_button(self.text.render(&Message::new("ui.levels.isolate")))
                .clicked()
            {
                *change = Some(Change::Isolate(id));
            }
            if ui
                .small_button(self.text.render(&Message::new("ui.levels.floor_plan")))
                .clicked()
            {
                *plan = Some(id);
            }
            let key = ui.make_persistent_id(("level-name", id));
            let mut text = ui
                .data(|d| d.get_temp::<String>(key))
                .unwrap_or_else(|| row.name.to_owned());
            let response = ui.add(ui_kit::field(&mut text).desired_width(ui_kit::NAME_BOX));
            if response.changed() {
                ui.data_mut(|d| d.insert_temp(key, text.clone()));
            }
            if response.lost_focus() {
                ui.data_mut(|d| d.remove::<String>(key));
                if text != row.name {
                    *change = Some(Change::Rename(id, text));
                }
            }
            let key = ui.make_persistent_id(("level-height", id));
            let speed = unit.tolerance() * 100.0;
            if let Some(height) = committed_number(ui, key, row.elevation, -1e9..=1e9, speed) {
                *change = Some(Change::Height(id, height));
            }
            ui.label(unit.symbol());
            let delete = self.text.render(&Message::new("ui.levels.delete"));
            let button = ui.add_enabled(row.walls == 0, egui::Button::new(delete));
            if row.walls > 0 {
                let why = Message::with("ui.levels.has_walls", vec![row.walls.to_string()]);
                button.on_disabled_hover_text(self.text.render(&why));
            } else if button.clicked() {
                *change = Some(Change::Delete(id));
            }
        });
    }

    /// The line under the rows: add a level, which says ground when there is none yet, and show
    /// every level again.
    fn level_list_footer(&mut self, ui: &mut egui::Ui, empty: bool, change: &mut Option<Change>) {
        let add = if empty {
            "ui.levels.add_ground"
        } else {
            "ui.levels.add"
        };
        ui.horizontal(|ui| {
            if ui.button(self.text.render(&Message::new(add))).clicked() {
                self.add_level();
            }
            if ui
                .button(self.text.render(&Message::new("ui.levels.show_all")))
                .clicked()
            {
                *change = Some(Change::ShowAll);
            }
        });
    }

    /// Makes one change to the levels as one undo step, and refreshes the walls that move with them.
    fn apply_level_change(&mut self, change: Change) {
        self.undoable(|doc| {
            match change {
                Change::Current(id) => {
                    doc.set_current_level(id);
                }
                Change::Shown(id, shown) => {
                    doc.set_level_hidden(id, !shown);
                }
                Change::Isolate(id) => {
                    doc.isolate_level(id);
                }
                Change::ShowAll => {
                    doc.show_all_levels();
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
            // Walls move and stretch with their levels.
            doc.refresh_history();
        });
    }

    /// Makes a level current, so new walls go on the floor being shown, and turns the view to its
    /// floor plan.
    fn level_floor_plan(&mut self, id: u64) {
        self.undoable(|doc| {
            doc.set_current_level(id);
            doc.refresh_history();
        });
        self.set_view_to_floor_plan(id);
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
        self.undoable(|doc| {
            doc.add_level(&name, elevation);
            doc.refresh_history();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::free_name;
    use curva_document::Document;

    #[test]
    fn a_new_level_takes_a_number_no_level_has() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0);
        doc.add_level("Level 3", 3000.0);
        let name = free_name(&doc.state().levels, |n| format!("Level {n}"));
        assert_eq!(name, "Level 4");
    }
}
