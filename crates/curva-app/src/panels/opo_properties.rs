//! A wall's or door's settings in the Properties panel (spec `docs/specs/opo-walls-and-doors.md`
//! §4): OPO's parameters, grouped as OPO groups them, and a door's hinge and swing sides. A change
//! rebuilds the object at once and is one undo step; a dragged number is one step when let go.

use crate::*;
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::settings::{Parameter, parameters};
use curva_document::opo::OpoObject;
use serde_json::Value;

/// Stores a setting, or takes it away when it is the type's own, so an object keeps only the
/// values that differ from its type (spec §9, decision 3).
fn store(values: &mut serde_json::Map<String, Value>, name: &str, value: Value, default: &Value) {
    if value == *default {
        values.remove(name);
    } else {
        values.insert(name.to_owned(), value);
    }
}

impl Curva {
    /// The settings of a wall or door, in OPO's groups, with a door's hinge and swing after them.
    pub(crate) fn opo_properties(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let mut group = String::new();
        for parameter in parameters(&opo.opo_type) {
            if parameter.group != group {
                group.clone_from(&parameter.group);
                ui_kit::section(ui, group.clone());
            }
            self.opo_setting(ui, id, opo, &parameter);
        }
        if opo.opo_type == DOOR_TYPE && opo.host.is_some() {
            let say = self.text.render(&Message::new("ui.opo.door_sides"));
            ui_kit::section(ui, say);
            self.door_sides(ui, id, opo);
        }
    }

    /// One setting: its label and the widget for its kind. Kinds the panel cannot edit yet
    /// (layers, property sets, materials, colours, components) show as a dash.
    fn opo_setting(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject, parameter: &Parameter) {
        let current = opo
            .values
            .get(&parameter.name)
            .cloned()
            .unwrap_or_else(|| parameter.default.clone());
        let mut value = current.clone();
        ui.horizontal(|ui| {
            ui.label(&parameter.label);
            match parameter.kind.as_str() {
                "length" | "number" | "angle" | "integer" => {
                    let key = ui.make_persistent_id(("opo-number", id, &parameter.name));
                    let shown = current.as_f64().unwrap_or(0.0);
                    let mut number = ui.data(|d| d.get_temp::<f64>(key)).unwrap_or(shown);
                    let response = ui.add(egui::DragValue::new(&mut number).speed(0.01));
                    if response.dragged() || response.has_focus() {
                        ui.data_mut(|d| d.insert_temp(key, number));
                    } else {
                        ui.data_mut(|d| d.remove::<f64>(key));
                    }
                    let done = response.drag_stopped() || response.lost_focus();
                    if (response.changed() && !response.dragged()) || done {
                        value = serde_json::json!(number);
                    }
                }
                "boolean" => {
                    let mut on = current.as_bool().unwrap_or(false);
                    if ui.checkbox(&mut on, "").changed() {
                        value = Value::Bool(on);
                    }
                }
                "choice" => {
                    let mut chosen = current.as_str().unwrap_or_default().to_owned();
                    let before = chosen.clone();
                    egui::ComboBox::from_id_salt(("opo-choice", id, &parameter.name))
                        .selected_text(chosen.clone())
                        .show_ui(ui, |ui| {
                            for option in &parameter.options {
                                ui.selectable_value(&mut chosen, option.clone(), option);
                            }
                        });
                    if chosen != before {
                        value = Value::String(chosen);
                    }
                }
                "text" => {
                    let mut text = current.as_str().unwrap_or_default().to_owned();
                    if ui.text_edit_singleline(&mut text).changed() {
                        value = Value::String(text);
                    }
                }
                _ => {
                    ui.label("—");
                }
            }
        });
        if value != current {
            let (name, default) = (parameter.name.clone(), parameter.default.clone());
            self.doc.edit_opo(id, |object| {
                store(&mut object.values, &name, value, &default);
            });
        }
    }

    /// A door's hinge side and swing side, as Curva keeps them until OPO does (spec decision 4).
    fn door_sides(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let Some(host) = opo.host else {
            return;
        };
        let hinge_right = self.text.render(&Message::new("ui.opo.hinge_right"));
        let swing = self.text.render(&Message::new("ui.opo.swing_flipped"));
        let (mut hinge, mut flipped) = (host.hinge_flipped, host.swing_flipped);
        let hinge_changed = ui.checkbox(&mut hinge, hinge_right).changed();
        let swing_changed = ui.checkbox(&mut flipped, swing).changed();
        if hinge_changed || swing_changed {
            self.doc.edit_opo(id, |object| {
                if let Some(host) = object.host.as_mut() {
                    host.hinge_flipped = hinge;
                    host.swing_flipped = flipped;
                }
            });
        }
    }
}
