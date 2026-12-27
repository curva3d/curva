//! The Levels panel (spec `docs/specs/levels.md`): the building's floors, highest first. Add one,
//! insert one above a floor (the floors above it move up), rename it, type its height, delete it, and
//! click one to make it the level new walls are drawn on. A floor with anything on it cannot be
//! deleted; its hover names what is on it. Each change is one undo step.

use crate::panels::opo_properties::committed_number;
use crate::*;

/// What a row asked for.
enum Change {
    Current(u64),
    Rename(u64, String),
    Height(u64, f64),
    Delete(u64),
    InsertAbove(u64),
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
        let rows: Vec<(u64, String, f64, Vec<(&'static str, usize)>)> = state
            .levels
            .highest_first()
            .iter()
            .map(|l| (l.id, l.name.clone(), l.elevation, self.doc.level_contents(l.id)))
            .collect();
        let mut change = None;
        let mut start_delete: Option<String> = None;
        let place = |id: u64| {
            let highest = rows.first().is_some_and(|row| row.0 == id);
            if highest { "highest" } else { "lower" }
        };
        for (id, name, elevation, contents) in &rows {
            ui.horizontal(|ui| {
                let dot = ui.radio(current == Some(*id), "");
                ui_checks::note_spot(ui.ctx(), ("level-dot", place(*id)), dot.rect);
                if dot.clicked() {
                    change = Some(Change::Current(*id));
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
                let empty = contents.is_empty();
                let button = ui.button(delete);
                if button.clicked() {
                    if empty {
                        change = Some(Change::Delete(*id));
                    } else {
                        // Starts the Level command, which names what is on the level and offers
                        // MoveObjectsTo and DeleteObjects.
                        start_delete = Some(name.clone());
                    }
                }
                if !empty {
                    let why = curva_commands::occupied_message(name, contents);
                    button.on_hover_text(self.text.render(&why));
                }
                let insert = ui.button(self.text.render(&Message::new("ui.levels.insert")));
                if insert.clicked() {
                    change = Some(Change::InsertAbove(*id));
                }
            });
        }
        let add = if rows.is_empty() {
            "ui.levels.add_ground"
        } else {
            "ui.levels.add"
        };
        let add = ui.button(self.text.render(&Message::new(add)));
        ui_checks::note_spot(ui.ctx(), ("levels", "add"), add.rect);
        if add.clicked() {
            self.add_level();
        }
        if let Some(change) = change {
            self.change_level(change);
        }
        if let Some(name) = start_delete {
            self.start_level_delete(&name);
        }
    }

    /// Starts the Level command to delete a level, so that it names what is on the level.
    fn start_level_delete(&mut self, name: &str) {
        self.processor.submit(&mut self.doc, "Level");
        self.processor.submit(&mut self.doc, "delete");
        self.processor.submit(&mut self.doc, name);
    }

    /// Makes one change of the panel, as one undo step.
    fn change_level(&mut self, change: Change) {
        if let Change::InsertAbove(below) = change {
            self.insert_level_above(below);
            return;
        }
        self.undoable(|doc| {
            match change {
                Change::Current(id) => {
                    doc.set_current_level(id);
                }
                Change::Rename(id, name) => {
                    doc.rename_level(id, &name);
                }
                Change::Height(id, height) => {
                    doc.set_level_elevation(id, height);
                    // The walls on the level below take their height from this one.
                    curva_architecture::wall_openings::warn_all_taller_openings(doc);
                }
                Change::Delete(id) => {
                    doc.remove_level(id);
                }
                // Handled above, before the undoable step.
                Change::InsertAbove(_) => {}
            }
            // Walls move and stretch with their levels.
            doc.refresh_history();
        });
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

    /// Inserts a level above `below`, a storey (the default storey height) above it; the levels above
    /// move up by that height, as one undo step. The height can be typed afterwards in its row.
    fn insert_level_above(&mut self, below: u64) {
        let unit = self.doc.state().unit;
        let levels = &self.doc.state().levels;
        let storey = levels.offered_elevation(unit)
            - levels.highest_first().first().map_or(0.0, |l| l.elevation);
        let name = free_name(levels, |n| {
            let numbered = Message::with("ui.levels.numbered", vec![n.to_string()]);
            self.text.render(&numbered)
        });
        self.undoable(|doc| {
            doc.insert_level_above(below, &name, storey);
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
