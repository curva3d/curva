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

impl Curva {
    pub(crate) fn levels_panel(&mut self, ui: &mut egui::Ui) {
        let state = self.doc.state();
        let unit = state.unit;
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
        let place = |id: u64| {
            let highest = rows.first().is_some_and(|row| row.0 == id);
            if highest { "highest" } else { "lower" }
        };
        for (id, name, elevation, walls, shown) in &rows {
            ui.horizontal(|ui| {
                let dot = ui.radio(current == Some(*id), "");
                ui_checks::note_spot(ui.ctx(), ("level-dot", place(*id)), dot.rect);
                if dot.clicked() {
                    change = Some(Change::Current(*id));
                }
                let shown_now = *shown;
                let is_current = current == Some(*id);
                // The same eye as the Layers panel: an open eye when the level is shown, a shut one
                // when it is hidden. The current level cannot be hidden, so its eye is greyed.
                let hint = if shown_now {
                    self.text.render(&Message::new("ui.levels.hide"))
                } else {
                    self.text.render(&Message::new("ui.levels.show"))
                };
                let eye = ui.add_enabled_ui(!is_current, |ui| {
                    ui_kit::icon_button(
                        ui,
                        if shown_now { "show" } else { "hide" },
                        ui_kit::TOOL_BUTTON,
                        &hint,
                    )
                    .clicked()
                });
                if is_current {
                    eye.response.on_disabled_hover_text(
                        self.text.render(&Message::new("ui.levels.current_shown")),
                    );
                } else if eye.inner {
                    change = Some(Change::Shown(*id, !shown_now));
                }
                if ui
                    .small_button(self.text.render(&Message::new("ui.levels.isolate")))
                    .clicked()
                {
                    change = Some(Change::Isolate(*id));
                }
                let key = ui.make_persistent_id(("level-name", *id));
                let mut text = ui
                    .data(|d| d.get_temp::<String>(key))
                    .unwrap_or_else(|| name.clone());
                let response = ui.add(ui_kit::field(&mut text).desired_width(ui_kit::NAME_BOX));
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
                let height =
                    ui.scope(|ui| committed_number(ui, key, *elevation, -1e9..=1e9, speed));
                ui_checks::note_spot(ui.ctx(), ("level-height", place(*id)), height.response.rect);
                if let Some(height) = height.inner {
                    change = Some(Change::Height(*id, height));
                }
                ui.label(unit.symbol());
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
        ui.horizontal(|ui| {
            let add = ui.button(self.text.render(&Message::new(add)));
            ui_checks::note_spot(ui.ctx(), ("levels", "add"), add.rect);
            if add.clicked() {
                self.add_level();
            }
            if ui
                .button(self.text.render(&Message::new("ui.levels.show_all")))
                .clicked()
            {
                change = Some(Change::ShowAll);
            }
        });
        if let Some(change) = change {
            self.change_level(change);
        }
    }

    /// Makes one change of the panel, as one undo step.
    fn change_level(&mut self, change: Change) {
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

    /// Adds the ground floor, or a level a storey above the highest.
    pub(crate) fn add_level(&mut self) {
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
