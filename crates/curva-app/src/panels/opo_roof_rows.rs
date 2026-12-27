//! A roof's height, alignment and load bearing in the Properties panel: the settings the Roof
//! command takes, each one undo step. Kept apart from the panel's own file for its size.

use crate::*;
use curva_document::opo::OpoObject;

impl Curva {
    /// A roof's ridge height in metres, as the Roof command's Height takes it: the roof is then
    /// given by height, not by slope. Each change is one undo step when let go.
    pub(super) fn roof_height_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE {
            return;
        }
        let form = opo
            .values
            .get("form")
            .and_then(Value::as_str)
            .unwrap_or("gable")
            .to_owned();
        let before = opo
            .values
            .get("ridge_height")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let key = egui::Id::unique(("roof-height", id));
        let label = self.text.render(&Message::new("ui.roof.height"));
        let mut committed = None;
        ui.horizontal(|ui| {
            ui.label(label);
            committed = super::opo_properties::committed_number(ui, key, before, 0.0..=100.0, 0.01);
        });
        if let Some(height) = committed {
            self.doc.edit_opo(id, |o| {
                curva_architecture::roofs::place(
                    &form,
                    &mut o.values,
                    &curva_architecture::roofs::Placement {
                        ridge_height: Some(height),
                        reference: None,
                        elevation_offset: None,
                        load_bearing: true,
                        ridge: None,
                    },
                );
            });
        }
    }

    /// A roof's alignment: where it sits on its boundary, as the Roof command's Alignment takes it.
    pub(super) fn roof_alignment_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE {
            return;
        }
        const CHOICES: [(&str, &str); 4] = [
            ("top", "ui.roof.alignment.top"),
            ("core_top", "ui.roof.alignment.core_top"),
            ("centre", "ui.roof.alignment.centre"),
            ("bottom", "ui.roof.alignment.bottom"),
        ];
        let form = opo
            .values
            .get("form")
            .and_then(Value::as_str)
            .unwrap_or("gable")
            .to_owned();
        let current = opo
            .values
            .get("reference")
            .and_then(Value::as_str)
            .unwrap_or("top")
            .to_owned();
        let label = self.text.render(&Message::new("ui.roof.alignment"));
        let mut chosen = current.clone();
        let names: Vec<(String, String)> = CHOICES
            .iter()
            .map(|(value, key)| (self.text.render(&Message::new(key)), (*value).to_owned()))
            .collect();
        let shown = names
            .iter()
            .find(|(_, value)| *value == current)
            .map_or_else(String::new, |(name, _)| name.clone());
        let mut shown_name = shown.clone();
        ui.horizontal(|ui| {
            ui.label(label);
            ui_kit::dropdown(ui, ("roof-alignment", id), shown.clone(), |ui| {
                for (name, value) in &names {
                    if ui_kit::pick(ui, &mut shown_name, name.clone(), name) {
                        chosen = value.clone();
                    }
                }
            });
        });
        if chosen != current {
            self.doc.edit_opo(id, |o| {
                curva_architecture::roofs::place(
                    &form,
                    &mut o.values,
                    &curva_architecture::roofs::Placement {
                        ridge_height: None,
                        reference: CHOICES.iter().find(|(v, _)| *v == chosen).map(|(v, _)| *v),
                        elevation_offset: None,
                        load_bearing: true,
                        ridge: None,
                    },
                );
            });
        }
    }

    /// Whether a roof is load bearing, as the Roof command's Load bearing takes it. OPO's default
    /// is yes, so the setting is kept only when it is off.
    pub(super) fn roof_load_bearing_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE {
            return;
        }
        let bearing = opo
            .values
            .get("load_bearing")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let mut load_bearing = bearing;
        let label = self.text.render(&Message::new("ui.roof.load_bearing"));
        ui.checkbox(&mut load_bearing, label);
        if load_bearing != bearing {
            self.doc.edit_opo(id, |o| {
                if load_bearing {
                    o.values.remove("load_bearing");
                } else {
                    o.values
                        .insert("load_bearing".to_owned(), Value::Bool(false));
                }
            });
        }
    }

    /// A gable's ridge: Auto (the longer side), Along or Across, as the Roof command's Ridge takes
    /// it. A roof of another form has no ridge, so no row.
    pub(super) fn roof_ridge_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE {
            return;
        }
        let form = opo
            .values
            .get("form")
            .and_then(Value::as_str)
            .unwrap_or("gable")
            .to_owned();
        if form != "gable" {
            return;
        }
        const CHOICES: [(&str, &str); 3] = [
            ("auto", "ui.roof.ridge.auto"),
            ("x", "ui.roof.ridge.along"),
            ("y", "ui.roof.ridge.across"),
        ];
        let current = opo
            .values
            .get("ridge_along")
            .and_then(Value::as_str)
            .unwrap_or("auto")
            .to_owned();
        let label = self.text.render(&Message::new("ui.roof.ridge"));
        let names: Vec<(String, &str)> = CHOICES
            .iter()
            .map(|(value, key)| (self.text.render(&Message::new(key)), *value))
            .collect();
        let shown = names
            .iter()
            .find(|(_, value)| *value == current)
            .map_or_else(String::new, |(name, _)| name.clone());
        let mut shown_name = shown.clone();
        let mut chosen = current.clone();
        ui.horizontal(|ui| {
            ui.label(label);
            ui_kit::dropdown(ui, ("roof-ridge", id), shown.clone(), |ui| {
                for (name, value) in &names {
                    if ui_kit::pick(ui, &mut shown_name, name.clone(), name) {
                        chosen = (*value).to_owned();
                    }
                }
            });
        });
        if chosen != current {
            self.doc.edit_opo(id, |o| {
                curva_architecture::roofs::place(
                    "gable",
                    &mut o.values,
                    &curva_architecture::roofs::Placement {
                        ridge_height: None,
                        reference: None,
                        elevation_offset: None,
                        load_bearing: true,
                        ridge: CHOICES.iter().find(|(v, _)| *v == chosen).map(|(v, _)| *v),
                    },
                );
            });
        }
    }
}
