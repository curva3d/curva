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
        let place = |id: u64| {
            let highest = rows.first().is_some_and(|row| row.0 == id);
            if highest { "highest" } else { "lower" }
        };
        let ring = self.text.render(&Message::new("ui.levels.current"));
        for (id, name, elevation, walls) in &rows {
            let key = ui.make_persistent_id(("level", *id));
            let of_row = Some((current == Some(*id), ring.as_str()));
            let row = ui_kit::named_row(ui, key, of_row, name, |ui| {
                if self.delete_level_mark(ui, *walls) {
                    change = Some(Change::Delete(*id));
                }
                ui.label(unit.symbol());
                let key = ui.make_persistent_id(("level-height", *id));
                let speed = unit.tolerance() * 100.0;
                let height =
                    ui.scope(|ui| committed_number(ui, key, *elevation, -1e9..=1e9, speed));
                ui_checks::note_spot(ui.ctx(), ("level-height", place(*id)), height.response.rect);
                if let Some(height) = height.inner {
                    change = Some(Change::Height(*id, height));
                }
            });
            if let Some(ring) = row.ring {
                ui_checks::note_spot(ui.ctx(), ("level-dot", place(*id)), ring.rect);
                let ring = ui_kit::described(ring, || self.about("ui.levels.current"));
                if ring.clicked() {
                    change = Some(Change::Current(*id));
                }
            }
            if let Some(name) = row.renamed {
                change = Some(Change::Rename(*id, name));
            }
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
    }

    /// The mark that deletes a level, faint while `walls` stand on it. Returns whether to.
    fn delete_level_mark(&self, ui: &mut egui::Ui, walls: usize) -> bool {
        let name = self.text.render(&Message::new("ui.levels.delete"));
        let mark = ui_kit::icon_switch(ui, walls == 0, true, "delete", &name);
        let why = if walls > 0 {
            self.text.render(&Message::with(
                "ui.levels.has_walls",
                vec![walls.to_string()],
            ))
        } else {
            name
        };
        ui_kit::described(mark, || why.into()).clicked()
    }

    /// Makes one change of the panel, as one undo step.
    fn change_level(&mut self, change: Change) {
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
