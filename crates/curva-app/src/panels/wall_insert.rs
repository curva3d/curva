//! The wall insert dialog's contents: the style picker, then each group of settings. The logic is
//! in `curva_architecture::wall_insert`; this only draws it, with the app's helpers, so the look
//! can change without touching the logic. Colours, corners and spacing come from the theme.

use crate::*;
use curva_architecture::style::Styles;
use curva_architecture::wall_insert::WallInsert;
use serde_json::Value;

/// Draws the wall insert dialog: the style to use, then its settings group by group.
pub(crate) fn wall_insert_contents(ui: &mut egui::Ui, dialog: &mut WallInsert, styles: &Styles) {
    let names = dialog.style_names(styles);
    let current = dialog.style().unwrap_or("None").to_owned();
    ui_kit::section(ui, "Style");
    let mut chosen = current.clone();
    ui_kit::dropdown(ui, "wall insert style", current, |ui| {
        for name in &names {
            ui_kit::pick(ui, &mut chosen, name.clone(), name.as_str());
        }
    });
    if chosen != dialog.style().unwrap_or("None") && names.contains(&chosen) {
        // A name from the list is always a wall style, so the pick cannot be refused.
        let _ = dialog.set_style(styles, &chosen);
    }

    let groups: Vec<(String, Vec<curva_architecture::settings::Setting>)> = dialog
        .groups()
        .into_iter()
        .map(|(g, members)| (g, members.into_iter().cloned().collect()))
        .collect();
    for (group, members) in groups {
        ui_kit::section(ui, group);
        egui::Grid::new(("wall insert", group_key(&members))).show(ui, |ui| {
            for setting in &members {
                ui.label(setting.label.as_str());
                let value = dialog.value(&setting.name).cloned().unwrap_or(Value::Null);
                if let Some(next) = edit(ui, setting, &value) {
                    // The name comes from the list the dialog itself made, so it is accepted.
                    let _ = dialog.set_value(&setting.name, next);
                }
                ui.end_row();
            }
        });
    }
}

/// A stable id for a group's grid, from its first setting's name.
fn group_key(members: &[curva_architecture::settings::Setting]) -> String {
    members.first().map(|s| s.name.clone()).unwrap_or_default()
}

/// Draws one setting's editor for its kind, and returns the new value when the user changed it.
fn edit(
    ui: &mut egui::Ui,
    setting: &curva_architecture::settings::Setting,
    value: &Value,
) -> Option<Value> {
    match setting.kind.as_str() {
        "length" | "angle" | "number" => {
            let mut number = value.as_f64().unwrap_or(0.0);
            let before = number;
            let mut drag = egui::DragValue::new(&mut number);
            if let Some(unit) = setting.unit {
                drag = drag.suffix(format!(" {unit}"));
            }
            ui.add(drag);
            (number != before).then(|| Value::from(number))
        }
        "integer" => {
            let mut number = value.as_i64().unwrap_or(0);
            let before = number;
            ui.add(egui::DragValue::new(&mut number));
            (number != before).then(|| Value::from(number))
        }
        "boolean" => {
            let mut flag = value.as_bool().unwrap_or(false);
            let before = flag;
            ui.checkbox(&mut flag, "");
            (flag != before).then(|| Value::from(flag))
        }
        "choice" => {
            let current = value.as_str().unwrap_or_default().to_owned();
            let mut chosen = current.clone();
            ui_kit::dropdown(ui, ("wall insert choice", setting.name.as_str()), current, |ui| {
                for option in &setting.options {
                    ui_kit::pick(ui, &mut chosen, option.clone(), option.as_str());
                }
            });
            (chosen != value.as_str().unwrap_or_default()).then(|| Value::from(chosen))
        }
        _ => {
            ui.label(value.to_string());
            None
        }
    }
}
impl Curva {
    /// Shows the wall insert panel beside the view while the wall command asks for its points. It
    /// lists the command's own options with their values; it never answers the step.
    pub(crate) fn wall_insert_window(&mut self, ctx: &egui::Context) {
        let asking = self
            .processor
            .current_request()
            .is_some_and(|r| r.panel == Some(curva_commands::Panel::WallInsert));
        if !asking {
            return;
        }
        let options = self.processor.options();
        egui::Window::new("Wall")
            .anchor(egui::Align2::RIGHT_TOP, [-12.0, 60.0])
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::Grid::new("wall insert options").show(ui, |ui| {
                    for (name, value) in &options {
                        ui.label(*name);
                        ui.label(value.as_str());
                        ui.end_row();
                    }
                });
            });
    }
}