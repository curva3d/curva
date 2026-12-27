//! The rows a table's text has in Properties, and the number an opening, wall or slab goes by. Each
//! change is one undo step, and the table's lines follow it.

use crate::*;
use curva_document::annotation::TextAlign;
use curva_document::schedule as table;

/// `1` for on, `0` for off: how a table's switch is kept in its marks.
fn flag(on: bool) -> &'static str {
    if on { "1" } else { "0" }
}

impl Curva {
    /// Sets one of a table's marks as one undo step.
    fn set_table_mark(&mut self, id: u64, key: &str, value: &str) {
        self.undoable(|doc| doc.set_user_text(&[id], key, value));
    }

    /// The rows of a table's text: its kind and options, its level, its columns and its numbers.
    /// Nothing is shown for a text that is not a table.
    pub(crate) fn table_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(marks) = self.marks_of(id) else {
            return;
        };
        let Some(settings) = table::Settings::of(&marks) else {
            return;
        };
        self.table_options(ui, id, &settings);
        self.table_columns(ui, id, &settings);
        self.table_sheet(ui, id, &settings);
        self.table_cells(ui, id);
    }

    /// The rows of a legend's text, read from the model: each type's mark, count and main sizes, and
    /// a line saying the legend is redrawn with the model. Nothing is shown for a text that is not a legend.
    pub(crate) fn legend_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let is_legend = self
            .doc
            .state()
            .objects
            .iter()
            .any(|object| object.id == id && object.user_text.contains_key(curva_document::legend::LEGEND_KEY));
        if !is_legend {
            return;
        }
        let rows = curva_document::legend::rows(&self.doc, None);
        ui.label(self.text.render(&Message::new("ui.legend.redrawn")));
        if rows.is_empty() {
            ui.label(self.text.render(&Message::new("ui.legend.empty")));
        }
        egui::Grid::new(egui::Id::new(("legend.rows", id))).show(ui, |ui| {
            for row in &rows {
                ui.label(&row.mark);
                ui.label(&row.opo_type);
                ui.label(row.count.to_string());
                ui.label(row.sizes.iter().map(|(key, cell)| format!("{key} {cell}")).collect::<Vec<_>>().join(", "));
                ui.end_row();
            }
        });
    }

    /// The table's lines as a grid. A name or a number is typed into its object; a cell worked out
    /// from the model says why it cannot be typed when it is hovered. Each change is one undo step.
    fn table_cells(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(marks) = self.marks_of(id) else {
            return;
        };
        let Some(mut settings) = table::Settings::of(&marks) else {
            return;
        };
        settings.from = self.doc.continued_start(&marks, 0);
        let lines = table::lines(&self.doc, &settings);
        let heading = lines.heading_rows;
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        egui::Grid::new(('table.cells', id)).show(ui, |ui| {
            for (row, line) in lines.cells.iter().enumerate() {
                for (column, cell) in line.iter().enumerate() {
                    if row < heading {
                        ui.strong(cell.as_str());
                        continue;
                    }
                    match self.doc.cell_target(id, row, column) {
                        Ok(_) => {
                            let key = egui::Id::new(('table.cell', id, row, column));
                            let mut text: String =
                                ui.data_mut(|data| data.get_temp(key)).unwrap_or_else(|| cell.clone());
                            let response =
                                ui.add(egui::TextEdit::singleline(&mut text).desired_width(90.0));
                            if response.changed() {
                                ui.data_mut(|data| data.insert_temp(key, text.clone()));
                            }
                            if response.lost_focus() {
                                ui.data_mut(|data| data.remove::<String>(key));
                                if text != *cell {
                                    edits.push((row, column, text));
                                }
                            }
                        }
                        Err(reason) => {
                            let why = self.text.render(&Message::new(reason));
                            ui.label(cell.as_str()).on_hover_text(why);
                        }
                    }
                }
                ui.end_row();
            }
        });
        for (row, column, text) in edits {
            self.undoable(|doc| {
                let _ = doc.set_table_cell(id, row, column, &text);
            });
        }
    }

    /// The row a table carries on from, and how many rows it shows on its sheet (zero for all).
    /// Each change is one undo step.
    fn table_sheet(&mut self, ui: &mut egui::Ui, id: u64, settings: &table::Settings<'_>) {
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.table.from")));
            let from_key = egui::Id::new(("table.from", id));
            if let Some(from) = crate::panels::opo_properties::committed_number(
                ui,
                from_key,
                settings.from as f64,
                0.0..=1e6,
                1.0,
            ) {
                let from = from.max(0.0).round() as usize;
                self.undoable(|doc| doc.set_table_from(id, from));
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.table.rows")));
            let rows_key = egui::Id::new(("table.rows", id));
            if let Some(rows) = crate::panels::opo_properties::committed_number(
                ui,
                rows_key,
                settings.rows as f64,
                0.0..=1e6,
                1.0,
            ) {
                let rows = rows.max(0.0).round() as usize;
                self.undoable(|doc| doc.set_table_rows(id, rows));
            }
        });
    }

    /// The user text of the object `id`, when it is a table.
    fn marks_of(&self, id: u64) -> Option<std::collections::BTreeMap<String, String>> {
        self.doc
            .state()
            .objects
            .iter()
            .find(|object| object.id == id && object.user_text.contains_key(table::TABLE_KEY))
            .map(|object| object.user_text.clone())
    }

    /// A table's kind, heading, totals, group and level.
    fn table_options(&mut self, ui: &mut egui::Ui, id: u64, settings: &table::Settings<'_>) {
        ui_kit::section(ui, self.text.render(&Message::new("ui.table")));
        let label = settings
            .kinds
            .split(';')
            .next()
            .and_then(|pair| pair.split('=').next())
            .unwrap_or_default();
        let kind = self.text.render(&Message::new("ui.table.kind"));
        ui.label(format!("{kind}: {label}"));

        let (mut heading, mut totals, mut group) =
            (settings.heading, settings.totals, settings.view.group);
        let text = self.text.render(&Message::new("ui.table.heading"));
        if ui_kit::toggle(ui, &mut heading, text).changed() {
            self.set_table_mark(id, table::HEADING_KEY, flag(heading));
        }
        let text = self.text.render(&Message::new("ui.table.totals"));
        if ui_kit::toggle(ui, &mut totals, text).changed() {
            self.set_table_mark(id, table::TOTALS_KEY, flag(totals));
        }
        let text = self.text.render(&Message::new("ui.table.group"));
        if ui_kit::toggle(ui, &mut group, text).changed() {
            self.set_table_mark(id, table::GROUP_KEY, flag(group));
        }
        self.table_level(ui, id, settings.view.level);
    }

    /// The level a table's rows are taken from, or every level.
    fn table_level(&mut self, ui: &mut egui::Ui, id: u64, held: &str) {
        let levels: Vec<String> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| level.name.clone())
            .collect();
        let shown = if held.is_empty() {
            self.text.render(&Message::new("ui.table.level_all"))
        } else {
            held.to_owned()
        };
        let all = self.text.render(&Message::new("ui.table.level_all"));
        let label = self.text.render(&Message::new("ui.table.level"));
        let mut level = held.to_owned();
        ui.horizontal(|ui| {
            ui.label(label);
            egui::ComboBox::from_id_salt(("table.level", id))
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut level, String::new(), all);
                    for name in &levels {
                        ui.selectable_value(&mut level, name.clone(), name.as_str());
                    }
                });
        });
        if level != held {
            self.set_table_mark(id, table::LEVEL_FILTER_KEY, &level);
        }
    }

    /// A table's columns, ticked, in the order its kind has them; then its numbers.
    /// One row for each column: shown or hidden, its heading, its width and its alignment. Each
    /// change is one undo step.
    fn table_columns(&mut self, ui: &mut egui::Ui, id: u64, _settings: &table::Settings<'_>) {
        ui.label(self.text.render(&Message::new("ui.table.columns")));
        for column in self.doc.table_columns_of(id) {
            ui.horizontal(|ui| {
                let mut shown = column.shown;
                ui_kit::toggle(ui, &mut shown, column.title.as_str());
                if shown != column.shown {
                    self.undoable(|doc| doc.set_table_column_hidden(id, &column.key, !shown));
                }
                if !column.shown {
                    return;
                }
                let width_id = egui::Id::new(("table.width", id, column.key.as_str()));
                if let Some(width) = crate::panels::opo_properties::committed_number(
                    ui,
                    width_id,
                    column.width,
                    0.0..=f64::MAX,
                    1.0,
                ) {
                    self.undoable(|doc| doc.set_table_width(id, &column.key, width));
                }
                let mut picked = None;
                egui::ComboBox::from_id_salt(("table.align", id, column.key.as_str()))
                    .selected_text(align_name(column.align))
                    .show_ui(ui, |ui| {
                        for choice in [TextAlign::Left, TextAlign::Centre, TextAlign::Right] {
                            if ui
                                .selectable_label(choice == column.align, align_name(choice))
                                .clicked()
                            {
                                picked = Some(choice);
                            }
                        }
                    });
                if let Some(align) = picked {
                    self.undoable(|doc| doc.set_table_align(id, &column.key, align));
                }
                let mut heading = column.title.clone();
                let response = ui.add(egui::TextEdit::singleline(&mut heading).desired_width(140.0));
                if response.lost_focus() && heading != column.title {
                    self.undoable(|doc| doc.set_table_title(id, &column.key, &heading));
                }
            });
        }
    }

    /// Numbers the objects of the table's kinds: those with no number, or all of them afresh in plan
    /// order. Each click is one undo step.
    fn table_numbers(&mut self, ui: &mut egui::Ui, settings: &table::Settings<'_>) {
        let types = table::types_of(settings.kinds);
        let kinds: Vec<&str> = types.iter().map(String::as_str).collect();
        let prefix = table::prefix_of(settings.schedule);
        let blank_text = self.text.render(&Message::new("ui.table.number"));
        let all_text = self.text.render(&Message::new("ui.table.renumber"));
        let (blank, all) = ui
            .horizontal(|ui| {
                (
                    ui.button(blank_text).clicked(),
                    ui.button(all_text).clicked(),
                )
            })
            .inner;
        let numbers = if all {
            table::renumbering(&self.doc, prefix, &kinds)
        } else if blank {
            table::numbering(&self.doc, prefix, &kinds)
        } else {
            return;
        };
        if !numbers.is_empty() {
            self.undoable(|doc| {
                for (object, number) in &numbers {
                    doc.set_user_text(&[*object], table::NUMBER_KEY, number);
                }
            });
        }
    }

    /// The number an opening, wall or slab goes by in its table, edited here as one undo step.
    pub(crate) fn number_property(&mut self, ui: &mut egui::Ui, id: u64) {
        use curva_architecture::{doors, slabs, walls, windows};
        let Some(object) = self.doc.state().objects.iter().find(|o| o.id == id) else {
            return;
        };
        let Shape::Opo(opo) = &object.shape else {
            return;
        };
        let numbered = [
            walls::WALL_TYPE,
            doors::DOOR_TYPE,
            windows::WINDOW_TYPE,
            slabs::SLAB_TYPE,
        ];
        if !numbered.contains(&opo.opo_type.as_str()) {
            return;
        }
        let held = object
            .user_text
            .get(table::NUMBER_KEY)
            .cloned()
            .unwrap_or_default();
        let mut typed = held.clone();
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.number")));
            ui.add(ui_kit::field(&mut typed).desired_width(ui_kit::LONG_BOX));
        });
        if typed != held {
            self.undoable(|doc| doc.set_user_text(&[id], table::NUMBER_KEY, &typed));
        }
    }
}

/// The name of an alignment, as the Properties row shows it.
fn align_name(align: TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "Left",
        TextAlign::Centre => "Centre",
        TextAlign::Right => "Right",
    }
}
