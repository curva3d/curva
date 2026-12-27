//! A column's or beam's Properties rows: its turn and load bearing, its width and depth, and its
//! profile and justification. Each change is one undo step, as the command's settings are.

use crate::*;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_document::opo::OpoObject;
use serde_json::Value;

impl Curva {
    /// A column's or beam's profile and justification, as the Column and Beam commands take them.
    /// Each change is one undo step.
    pub(super) fn member_shape_rows(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != COLUMN_TYPE && opo.opo_type != BEAM_TYPE {
            return;
        }
        let kind = opo
            .values
            .get("profile_kind")
            .and_then(Value::as_str)
            .unwrap_or("rectangle");
        let current = curva_commands::member_settings::profile_name(kind).unwrap_or("Rectangle");
        let mut profile = current.to_owned();
        let label = self.text.render(&Message::new("ui.member.profile"));
        ui.horizontal(|ui| {
            ui.label(label);
            let names = curva_commands::member_settings::profile_names();
            ui_kit::dropdown(ui, ("member-profile", id), profile.clone(), |ui| {
                for name in &names {
                    ui_kit::pick(ui, &mut profile, name.clone(), name);
                }
            });
        });
        if profile != current {
            if let Some(stored) = curva_commands::member_settings::profile_kind(&profile) {
                self.doc.edit_opo(id, |o| {
                    o.values
                        .insert("profile_kind".to_owned(), Value::String(stored.to_owned()));
                });
            }
        }
        let horizontal = opo
            .values
            .get("justification_h")
            .and_then(Value::as_str)
            .unwrap_or("centre");
        let vertical = opo
            .values
            .get("justification_v")
            .and_then(Value::as_str)
            .unwrap_or("centre");
        let current = curva_commands::member_settings::justification_name(horizontal, vertical)
            .unwrap_or("Centre");
        let mut justification = current.to_owned();
        let label = self.text.render(&Message::new("ui.member.justification"));
        ui.horizontal(|ui| {
            ui.label(label);
            let names = curva_commands::member_settings::justification_names();
            ui_kit::dropdown(
                ui,
                ("member-justification", id),
                justification.clone(),
                |ui| {
                    for name in &names {
                        ui_kit::pick(ui, &mut justification, name.clone(), name);
                    }
                },
            );
        });
        if justification != current {
            if let Some((h, v)) =
                curva_commands::member_settings::justification_pair(&justification)
            {
                self.doc.edit_opo(id, |o| {
                    o.values
                        .insert("justification_h".to_owned(), Value::String(h.to_owned()));
                    o.values
                        .insert("justification_v".to_owned(), Value::String(v.to_owned()));
                });
            }
        }
    }

    /// A column's or beam's width and depth, in millimetres, as the command takes them (stored in
    /// metres). Each is one undo step when let go.
    pub(super) fn member_size_rows(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != COLUMN_TYPE && opo.opo_type != BEAM_TYPE {
            return;
        }
        for (name, label_key) in [("width", "ui.member.width"), ("depth", "ui.member.depth")] {
            let shown = opo.values.get(name).and_then(Value::as_f64).unwrap_or(0.3) * 1000.0;
            let key = egui::Id::unique(("member-size", id, name));
            let label = self.text.render(&Message::new(label_key));
            let mut committed = None;
            ui.horizontal(|ui| {
                ui.label(label);
                committed = committed_number(ui, key, shown, 1.0..=100_000.0, 1.0);
            });
            if let Some(millimetres) = committed {
                self.doc.edit_opo(id, |o| {
                    o.values
                        .insert(name.to_owned(), serde_json::json!(millimetres / 1000.0));
                });
            }
        }
    }

    /// A column's or beam's rotation about its axis, load bearing and, for a column, mirror: the
    /// same settings the Column and Beam commands take. Each change is one undo step.
    pub(super) fn member_orientation_rows(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != COLUMN_TYPE && opo.opo_type != BEAM_TYPE {
            return;
        }
        let roll = opo
            .values
            .get("roll")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let mut turned = roll;
        let label = self.text.render(&Message::new("ui.member.rotation"));
        ui.horizontal(|ui| {
            ui.label(label);
            ui.add(
                egui::DragValue::new(&mut turned)
                    .speed(0.5)
                    .suffix("\u{00b0}"),
            );
        });
        if turned != roll {
            self.doc.edit_opo(id, |o| {
                store(
                    &mut o.values,
                    "roll",
                    serde_json::json!(turned),
                    &serde_json::json!(0.0),
                );
            });
        }
        let bearing = opo
            .values
            .get("load_bearing")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let mut load_bearing = bearing;
        let label = self.text.render(&Message::new("ui.member.load_bearing"));
        ui.checkbox(&mut load_bearing, label);
        if load_bearing != bearing {
            self.doc.edit_opo(id, |o| {
                store(
                    &mut o.values,
                    "load_bearing",
                    Value::Bool(load_bearing),
                    &Value::Bool(true),
                );
            });
        }
        if opo.opo_type != COLUMN_TYPE {
            return;
        }
        let mirror = opo
            .values
            .get("mirror")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut turned_over = mirror;
        let label = self.text.render(&Message::new("ui.member.mirror"));
        ui.checkbox(&mut turned_over, label);
        if turned_over != mirror {
            self.doc.edit_opo(id, |o| {
                store(
                    &mut o.values,
                    "mirror",
                    Value::Bool(turned_over),
                    &Value::Bool(false),
                );
            });
        }
    }
}
