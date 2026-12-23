//! The Properties of a schedule table: its kind, the level it lists, how its rows are grouped and
//! sorted, and which columns it shows in what order. Each change is one undo step, and the table is
//! refreshed inside it. The numbers come from curva-document; this keeps only the choices and words.

use crate::*;
use curva_architecture::{doors, members, roofs, slabs, walls, windows};
use curva_document::schedule::{
    self, FIELDS_KEY, Field, GROUP_KEY, LEVEL_FILTER_KEY, SCHEDULE_KEY, SORT_KEY,
};
use curva_document::spaces::{KINDS_KEY, TABLE_KEY};
use std::collections::HashMap;

/// A change to one user text key of a table, applied together as one undo step.
type Change = (&'static str, String);

/// The words the panel shows, by their locale keys.
type Words = HashMap<&'static str, String>;

/// The kinds a table can be: the name it keeps, and the locale key of its label.
const KINDS: &[(&str, &str)] = &[
    ("summary", "ui.schedule.kind.summary"),
    ("spaces", "ui.schedule.kind.spaces"),
    ("doors", "ui.schedule.kind.doors"),
    ("windows", "ui.schedule.kind.windows"),
    ("walls", "ui.schedule.kind.walls"),
    ("columns", "ui.schedule.kind.columns"),
    ("beams", "ui.schedule.kind.beams"),
    ("slabs", "ui.schedule.kind.slabs"),
    ("roofs", "ui.schedule.kind.roofs"),
];

/// How rows are grouped: the value the table keeps, and the locale key of its label.
const GROUPS: &[(&str, &str)] = &[
    ("", "ui.schedule.group.none"),
    ("style", "ui.schedule.group.style"),
    ("level", "ui.schedule.group.level"),
];

/// Every locale key the panel shows.
const WORDS: &[&str] = &[
    "ui.schedule",
    "ui.schedule.kind",
    "ui.schedule.kind.summary",
    "ui.schedule.kind.spaces",
    "ui.schedule.kind.doors",
    "ui.schedule.kind.windows",
    "ui.schedule.kind.walls",
    "ui.schedule.kind.columns",
    "ui.schedule.kind.beams",
    "ui.schedule.kind.slabs",
    "ui.schedule.kind.roofs",
    "ui.schedule.levels",
    "ui.schedule.levels.whole",
    "ui.schedule.group",
    "ui.schedule.group.none",
    "ui.schedule.group.style",
    "ui.schedule.group.level",
    "ui.schedule.sort",
    "ui.schedule.none",
    "ui.schedule.columns",
    "ui.schedule.up",
    "ui.schedule.down",
    "ui.schedule.export",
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

/// A word from the panel's words, or nothing when it has none under that key.
fn word(words: &Words, key: &str) -> String {
    words.get(key).cloned().unwrap_or_default()
}

/// The label of a kind's locale key, looked up by the kind's name.
fn kind_label(words: &Words, kind: &str) -> String {
    KINDS
        .iter()
        .find(|(name, _)| *name == kind)
        .map_or_else(String::new, |(_, key)| word(words, key))
}

/// What a table keeps: its kind, its level filter, grouping and sorting, its shown columns, and the
/// levels of the model it can list.
struct Settings {
    kind: String,
    level: String,
    group: String,
    sort: String,
    shown: Vec<String>,
    levels: Vec<String>,
}

impl Curva {
    /// The settings of a table, or none when the object is not a table.
    fn table_settings(&self, id: u64) -> Option<Settings> {
        let object = self.doc.state().objects.iter().find(|o| o.id == id)?;
        if !object.user_text.contains_key(TABLE_KEY) {
            return None;
        }
        let text = |key: &str| object.user_text.get(key).cloned().unwrap_or_default();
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
        Some(Settings {
            level: text(LEVEL_FILTER_KEY),
            group: text(GROUP_KEY),
            sort: text(SORT_KEY),
            shown: list
                .split(',')
                .filter(|key| !key.is_empty())
                .map(str::to_owned)
                .collect(),
            levels: self
                .doc
                .state()
                .levels
                .highest_first()
                .iter()
                .map(|found| found.name.clone())
                .collect(),
            kind,
        })
    }

    /// The panel's words, rendered in the current language.
    fn words(&self) -> Words {
        WORDS
            .iter()
            .map(|key| (*key, self.text.render(&Message::new(*key))))
            .collect()
    }

    /// The schedule settings of a table, as Properties rows. A table with no kind of its own is a
    /// summary, which has the kind and nothing else to choose.
    pub(crate) fn table_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(settings) = self.table_settings(id) else {
            return;
        };
        let words = self.words();
        ui_kit::section(ui, word(&words, "ui.schedule"));
        if let Some(changes) = kind_row(ui, &words, &settings.kind) {
            self.apply_table_changes(id, &changes);
            return;
        }
        if export_row(ui, &words) {
            self.run_from_button("TableExport");
        }
        if settings.kind == "summary" {
            return;
        }
        let mut changes: Vec<Change> = Vec::new();
        level_row(ui, &words, &settings, &mut changes);
        group_row(ui, &words, &settings.group, &mut changes);
        let offered = schedule::fields_of(&settings.kind);
        let mut shown: Vec<String> = settings
            .shown
            .iter()
            .filter(|key| offered.iter().any(|field| field.key == key.as_str()))
            .cloned()
            .collect();
        sort_row(ui, &words, offered, &shown, &settings.sort, &mut changes);
        let before = shown.clone();
        columns_rows(ui, &words, offered, &mut shown);
        if shown != before {
            changes.push((FIELDS_KEY, shown.join(",")));
        }
        self.apply_table_changes(id, &changes);
    }

    /// Writes the changed settings of a table as one undo step, and refreshes the table with them.
    fn apply_table_changes(&mut self, id: u64, changes: &[Change]) {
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

/// The Export button: starts the CSV export of a table, which asks which table to write. True when
/// it is pressed.
fn export_row(ui: &mut egui::Ui, words: &Words) -> bool {
    ui.button(word(words, "ui.schedule.export")).clicked()
}

/// The Kind row. When the kind is chosen anew, the changes it makes: its columns reset to its
/// defaults. None when the kind stays as it is.
fn kind_row(ui: &mut egui::Ui, words: &Words, current: &str) -> Option<Vec<Change>> {
    let mut chosen = current.to_owned();
    ui_kit::labelled_dropdown(
        ui,
        word(words, "ui.schedule.kind"),
        kind_label(words, current),
        |ui| {
            for (name, key) in KINDS {
                ui_kit::pick(ui, &mut chosen, (*name).to_owned(), word(words, key));
            }
        },
    );
    if chosen == current {
        return None;
    }
    Some(vec![
        (
            SCHEDULE_KEY,
            if chosen == "summary" {
                String::new()
            } else {
                chosen.clone()
            },
        ),
        (KINDS_KEY, kinds_of(&chosen)),
        (FIELDS_KEY, schedule::default_fields(&chosen).to_owned()),
    ])
}

/// The Levels row: the whole model, or one level of it.
fn level_row(ui: &mut egui::Ui, words: &Words, settings: &Settings, changes: &mut Vec<Change>) {
    let whole = word(words, "ui.schedule.levels.whole");
    let mut chosen = settings.level.clone();
    let shown = if chosen.is_empty() {
        whole.clone()
    } else {
        chosen.clone()
    };
    ui_kit::labelled_dropdown(ui, word(words, "ui.schedule.levels"), shown, |ui| {
        ui_kit::pick(ui, &mut chosen, String::new(), whole.as_str());
        for name in &settings.levels {
            ui_kit::pick(ui, &mut chosen, name.clone(), name.as_str());
        }
    });
    if chosen != settings.level {
        changes.push((LEVEL_FILTER_KEY, chosen));
    }
}

/// The Group by row: none, by style, or by level.
fn group_row(ui: &mut egui::Ui, words: &Words, current: &str, changes: &mut Vec<Change>) {
    let mut chosen = current.to_owned();
    let shown = GROUPS
        .iter()
        .find(|(name, _)| *name == current)
        .map_or_else(String::new, |(_, key)| word(words, key));
    ui_kit::labelled_dropdown(ui, word(words, "ui.schedule.group"), shown, |ui| {
        for (name, key) in GROUPS {
            ui_kit::pick(ui, &mut chosen, (*name).to_owned(), word(words, key));
        }
    });
    if chosen != current {
        changes.push((GROUP_KEY, chosen));
    }
}

/// The heading of a column the table can show, or the sort's word for none.
fn column_title(words: &Words, offered: &[Field], key: &str) -> String {
    if key.is_empty() {
        return word(words, "ui.schedule.none");
    }
    offered
        .iter()
        .find(|field| field.key == key)
        .map_or_else(String::new, |field| field.title.to_string())
}

/// The Sort by row: none, or one of the columns shown.
fn sort_row(
    ui: &mut egui::Ui,
    words: &Words,
    offered: &[Field],
    shown: &[String],
    current: &str,
    changes: &mut Vec<Change>,
) {
    let mut chosen = current.to_owned();
    ui_kit::labelled_dropdown(
        ui,
        word(words, "ui.schedule.sort"),
        column_title(words, offered, current),
        |ui| {
            ui_kit::pick(
                ui,
                &mut chosen,
                String::new(),
                word(words, "ui.schedule.none"),
            );
            for key in shown {
                ui_kit::pick(
                    ui,
                    &mut chosen,
                    key.clone(),
                    column_title(words, offered, key),
                );
            }
        },
    );
    if chosen != current {
        changes.push((SORT_KEY, chosen));
    }
}

/// The Columns list: a tick to show each column the kind offers, and up and down to move the
/// shown ones in order.
fn columns_rows(ui: &mut egui::Ui, words: &Words, offered: &[Field], shown: &mut Vec<String>) {
    ui_kit::section(ui, word(words, "ui.schedule.columns"));
    for field in offered {
        let mut on = shown.iter().any(|key| field.key == key.as_str());
        if ui.checkbox(&mut on, field.title.to_string()).changed() {
            if on {
                shown.push(field.key.to_string());
            } else {
                shown.retain(|key| field.key != key.as_str());
            }
        }
    }
    let (up, down) = (
        word(words, "ui.schedule.up"),
        word(words, "ui.schedule.down"),
    );
    let mut moved: Option<(usize, usize)> = None;
    for at in 0..shown.len() {
        ui.horizontal(|ui| {
            ui.label(column_title(words, offered, &shown[at]));
            if at > 0 && ui.small_button(up.as_str()).clicked() {
                moved = Some((at, at - 1));
            }
            if at + 1 < shown.len() && ui.small_button(down.as_str()).clicked() {
                moved = Some((at, at + 1));
            }
        });
    }
    if let Some((from, to)) = moved {
        shown.swap(from, to);
    }
}
