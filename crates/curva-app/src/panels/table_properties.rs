//! The Properties of a schedule table: what it lists, the level it lists, how its rows are grouped
//! and sorted, and which columns it shows in what order. Each change is one undo step, and the
//! table is refreshed inside it. The numbers come from curva-document; this only keeps the choices.

use crate::*;
use curva_architecture::{doors, members, roofs, slabs, walls, windows};
use curva_document::schedule::{
    self, FIELDS_KEY, GROUP_KEY, LEVEL_FILTER_KEY, SCHEDULE_KEY, SORT_KEY,
};
use curva_document::spaces::{KINDS_KEY, TABLE_KEY};

/// The kinds a table can be, by the name the table keeps and the label Properties shows.
const KINDS: [(&str, &str); 9] = [
    ("summary", "Summary"),
    ("spaces", "Spaces"),
    ("doors", "Doors"),
    ("windows", "Windows"),
    ("walls", "Walls"),
    ("columns", "Columns"),
    ("beams", "Beams"),
    ("slabs", "Slabs"),
    ("roofs", "Roofs"),
];

/// The object types a kind lists, written as the table keeps them: `Label=type` pairs, `;` apart.
fn kinds_of(kind: &str) -> String {
    match kind {
        "doors" => format!("Doors={}", doors::DOOR_TYPE),
        "windows" => format!("Windows={}", windows::WINDOW_TYPE),
        "walls" => format!("Walls={}", walls::WALL_TYPE),
        "columns" => format!("Columns={}", members::COLUMN_TYPE),
        "beams" => format!("Beams={}", members::BEAM_TYPE),
        "slabs" => format!("Slabs={}", slabs::SLAB_TYPE),
        "roofs" => format!("Roofs={}", roofs::ROOF_TYPE),
        "summary" => format!(
            "Doors={};Windows={};Walls={}",
            doors::DOOR_TYPE,
            windows::WINDOW_TYPE,
            walls::WALL_TYPE
        ),
        _ => String::new(),
    }
}

/// The label of a kind, or the kind's name when it is not one.
fn kind_label(kind: &str) -> String {
    KINDS
        .iter()
        .find(|(name, _)| *name == kind)
        .map_or_else(|| kind.to_owned(), |(_, label)| (*label).to_owned())
}

impl Curva {
    /// The schedule settings of a table, as Properties rows. A table without a kind of its own is
    /// a summary, which has the kind and nothing else to choose.
    pub(crate) fn table_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(object) = self.doc.state().objects.iter().find(|o| o.id == id) else {
            return;
        };
        if !object.user_text.contains_key(TABLE_KEY) {
            return;
        }
        let kind = object
            .user_text
            .get(SCHEDULE_KEY)
            .cloned()
            .unwrap_or_else(|| "summary".to_owned());
        let list = object
            .user_text
            .get(FIELDS_KEY)
            .cloned()
            .unwrap_or_else(|| schedule::default_fields(&kind).to_owned());
        let level = object
            .user_text
            .get(LEVEL_FILTER_KEY)
            .cloned()
            .unwrap_or_default();
        let group = object.user_text.get(GROUP_KEY).cloned().unwrap_or_default();
        let sort = object.user_text.get(SORT_KEY).cloned().unwrap_or_default();
        let levels: Vec<String> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|found| found.name.clone())
            .collect();

        let mut changes: Vec<(&'static str, String)> = Vec::new();
        ui_kit::section(ui, "Schedule".to_owned());

        let mut chosen_kind = kind.clone();
        ui_kit::labelled_dropdown(ui, "Kind", kind_label(&kind), |ui| {
            for (name, label) in KINDS {
                ui_kit::pick(ui, &mut chosen_kind, name.to_owned(), label);
            }
        });
        if chosen_kind != kind {
            changes.push((
                SCHEDULE_KEY,
                if chosen_kind == "summary" {
                    String::new()
                } else {
                    chosen_kind.clone()
                },
            ));
            changes.push((KINDS_KEY, kinds_of(&chosen_kind)));
            changes.push((
                FIELDS_KEY,
                schedule::default_fields(&chosen_kind).to_owned(),
            ));
        }
        if chosen_kind == "summary" {
            self.apply_table_changes(id, &changes);
            return;
        }

        let mut chosen_level = level.clone();
        let shown_level = if level.is_empty() {
            "Whole model".to_owned()
        } else {
            level.clone()
        };
        ui_kit::labelled_dropdown(ui, "Levels", shown_level, |ui| {
            ui_kit::pick(ui, &mut chosen_level, String::new(), "Whole model");
            for name in &levels {
                ui_kit::pick(ui, &mut chosen_level, name.clone(), name.as_str());
            }
        });
        if chosen_level != level {
            changes.push((LEVEL_FILTER_KEY, chosen_level));
        }

        let mut chosen_group = group.clone();
        let group_words = |key: &str| match key {
            "style" => "Style",
            "level" => "Level",
            _ => "None",
        };
        ui_kit::labelled_dropdown(ui, "Group by", group_words(&group), |ui| {
            for key in ["", "style", "level"] {
                ui_kit::pick(ui, &mut chosen_group, key.to_owned(), group_words(key));
            }
        });
        if chosen_group != group {
            changes.push((GROUP_KEY, chosen_group));
        }

        let offered = schedule::fields_of(&kind);
        let mut shown: Vec<String> = list
            .split(',')
            .filter(|key| offered.iter().any(|field| field.key == *key))
            .map(str::to_owned)
            .collect();

        let mut chosen_sort = sort.clone();
        let sort_words = |key: &str| {
            offered
                .iter()
                .find(|field| field.key == key)
                .map_or("None", |field| field.title)
        };
        ui_kit::labelled_dropdown(ui, "Sort by", sort_words(&sort), |ui| {
            ui_kit::pick(ui, &mut chosen_sort, String::new(), "None");
            for key in &shown {
                ui_kit::pick(ui, &mut chosen_sort, key.clone(), sort_words(key));
            }
        });
        if chosen_sort != sort {
            changes.push((SORT_KEY, chosen_sort));
        }

        ui_kit::section(ui, "Columns".to_owned());
        let before = shown.clone();
        for field in offered {
            let mut on = shown.iter().any(|key| key == field.key);
            if ui.checkbox(&mut on, field.title).changed() {
                if on {
                    shown.push(field.key.to_owned());
                } else {
                    shown.retain(|key| key != field.key);
                }
            }
        }
        let mut moved: Option<(usize, usize)> = None;
        for at in 0..shown.len() {
            ui.horizontal(|ui| {
                let title = sort_words(&shown[at]);
                ui.label(title);
                if at > 0 && ui.small_button("Up").clicked() {
                    moved = Some((at, at - 1));
                }
                if at + 1 < shown.len() && ui.small_button("Down").clicked() {
                    moved = Some((at, at + 1));
                }
            });
        }
        if let Some((from, to)) = moved {
            shown.swap(from, to);
        }
        if shown != before {
            changes.push((FIELDS_KEY, shown.join(",")));
        }

        self.apply_table_changes(id, &changes);
    }

    /// Writes the changed settings of a table as one undo step, and refreshes the table with them.
    fn apply_table_changes(&mut self, id: u64, changes: &[(&'static str, String)]) {
        if changes.is_empty() {
            return;
        }
        self.undoable(|doc| {
            for (key, value) in changes {
                doc.set_user_text(&[id], key, value);
            }
            doc.refresh_history();
        });
    }
}
