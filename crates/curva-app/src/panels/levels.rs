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
        // What stands on each level, counted by kind: walls, slabs and stairs.
        let rows: Vec<(u64, String, f64, [usize; 3])> = state
            .levels
            .highest_first()
            .iter()
            .map(|l| (l.id, l.name.clone(), l.elevation, self.kind_counts(l.id)))
            .collect();
        let mut change = None;
        for (id, name, elevation, counts) in &rows {
            ui.horizontal(|ui| {
                if ui.radio(current == Some(*id), "").clicked() {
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
                if let Some(height) = committed_number(ui, key, *elevation, -1e9..=1e9, speed) {
                    change = Some(Change::Height(*id, height));
                }
                ui.label(unit.symbol());
                let delete = self.text.render(&Message::new("ui.levels.delete"));
                let blocked = counts.iter().sum::<usize>() > 0;
                let button = ui.add_enabled(!blocked, egui::Button::new(delete));
                if blocked {
                    button.on_disabled_hover_text(self.blocked_message(*counts));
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
        if let Some(change) = change {
            let mut kept = None;
            self.undoable(|doc| {
                match change {
                    Change::Current(id) => {
                        doc.set_current_level(id);
                    }
                    Change::Rename(id, name) => {
                        doc.rename_level(id, &name);
                    }
                    Change::Height(id, height) => {
                        kept = doc.set_level_elevation_counted(id, height);
                    }
                    Change::Delete(id) => {
                        doc.remove_level(id);
                    }
                }
                // Walls move and stretch with their levels.
                doc.refresh_history();
            });
            if let Some(n) = kept.filter(|&n| n > 0) {
                let said = self.text.render(&Message::with("done.level.typed_rise", vec![n.to_string()]));
                self.processor.note(said);
            }
        }
    }

    /// What stands on a level, counted by kind: walls, slabs and stairs.
    fn kind_counts(&self, level: u64) -> [usize; 3] {
        let mut counts = [0usize; 3];
        for id in self.doc.walls_on_level(level) {
            let kind = match self.doc.opo_object(id) {
                Some(o) if curva_architecture::stairs::is_stair(&o.opo_type) => 2,
                Some(o) if o.inputs.contains_key(curva_document::opo::BOUNDARY) => 1,
                _ => 0,
            };
            counts[kind] += 1;
        }
        counts
    }

    /// What blocks a level's deletion, counted by kind: "3 walls, 2 slabs and 1 stair on this level."
    fn blocked_message(&self, counts: [usize; 3]) -> String {
        let kinds = [
            (
                counts[0],
                "ui.levels.count.wall.one",
                "ui.levels.count.wall.many",
            ),
            (
                counts[1],
                "ui.levels.count.slab.one",
                "ui.levels.count.slab.many",
            ),
            (
                counts[2],
                "ui.levels.count.stair.one",
                "ui.levels.count.stair.many",
            ),
        ];
        let parts: Vec<String> = kinds
            .into_iter()
            .filter(|(n, _, _)| *n > 0)
            .map(|(n, one, many)| {
                let key = if n == 1 { one } else { many };
                self.text.render(&Message::with(key, vec![n.to_string()]))
            })
            .collect();
        let list = match parts.as_slice() {
            [] => String::new(),
            [only] => only.clone(),
            [init @ .., last] => self.text.render(&Message::with(
                "ui.levels.two",
                vec![init.join(", "), last.clone()],
            )),
        };
        self.text
            .render(&Message::with("ui.levels.blocked", vec![list]))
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
