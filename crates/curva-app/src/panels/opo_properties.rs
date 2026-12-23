//! A wall's or door's settings in the Properties panel (spec `docs/specs/opo-walls-and-doors.md`
//! §4): OPO's parameters, grouped as OPO groups them, and a door's hinge and swing sides. A change
//! rebuilds the object at once and is one undo step; a dragged number is one step when let go.

use crate::*;
use curva_architecture::doors::{DoorSize, is_opening};
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_architecture::settings::{Parameter, parameters};
use curva_architecture::slabs::{SLAB_TYPE, read_style};
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::levels::Levels;
use curva_document::opo::{BOUNDARY, OpoObject, PATH};
use curva_document::spaces::{m_text, m2_text};
use serde_json::Value;
use std::ops::RangeInclusive;

/// The read-only quantities of a wall from its own path and height: its length, its gross area and
/// its net area, which takes out `openings_m2` of openings with a size. `millimetres` is the
/// document's unit in millimetres.
fn wall_quantities(
    path: &[[f64; 3]],
    height_m: f64,
    millimetres: f64,
    openings_m2: f64,
) -> Vec<String> {
    let figures =
        curva_document::quantities::wall_figures(path, height_m, millimetres, openings_m2);
    vec![
        format!("Length {}", m_text(figures.length_m)),
        format!("Gross area {}", m2_text(figures.gross_m2)),
        format!("Net area {}", m2_text(figures.net_m2)),
    ]
}

/// The thickness limits OPO's wall type gives a layer, in metres.
const LAYER_THICKNESS: RangeInclusive<f64> = 0.001..=2.0;

/// The number of panels of the window type, when a window keeps none of its own.
const TYPE_PANELS: u64 = 2;

/// Stores a setting, or takes it away when it is the type's own, so an object keeps only the
/// values that differ from its type (spec §9, decision 3).
fn store(values: &mut serde_json::Map<String, Value>, name: &str, value: Value, default: &Value) {
    if value == *default {
        values.remove(name);
    } else {
        values.insert(name.to_owned(), value);
    }
}

/// A number edited in place: while it is dragged or typed in, its value waits in egui's memory;
/// it is returned once, when the drag is let go or the typing ends, and only if it changed.
pub(crate) fn committed_number(
    ui: &mut egui::Ui,
    key: egui::Id,
    shown: f64,
    range: RangeInclusive<f64>,
    speed: f64,
) -> Option<f64> {
    committed_drag(ui, key, shown, |number| {
        egui::DragValue::new(number).range(range).speed(speed)
    })
}

/// [`committed_number`] with a number field of the caller's own making.
fn committed_drag(
    ui: &mut egui::Ui,
    key: egui::Id,
    shown: f64,
    field: impl FnOnce(&mut f64) -> egui::DragValue<'_>,
) -> Option<f64> {
    let mut number = ui.data(|d| d.get_temp::<f64>(key)).unwrap_or(shown);
    let response = ui.add(field(&mut number));
    if response.dragged() || response.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, number));
    } else {
        ui.data_mut(|d| d.remove::<f64>(key));
    }
    let done = response.drag_stopped() || response.lost_focus();
    let commit = done || (response.changed() && !response.dragged());
    (commit && number != shown).then_some(number)
}

/// Whether a wall's setting is decided by the level above it: a wall reaching it takes its height
/// from there, so its own top and height say nothing.
fn set_by_level(levels: &Levels, opo: &OpoObject, parameter: &str) -> bool {
    matches!(parameter, "top_mode" | "unconnected_height")
        && opo
            .level
            .is_some_and(|l| l.reaches_above && levels.above(l.id).is_some())
}

/// The parameters with each group's together, groups and parameters otherwise in OPO's order.
fn by_group(mut parameters: Vec<Parameter>) -> Vec<Parameter> {
    let groups: Vec<String> = parameters.iter().map(|p| p.group.clone()).collect();
    parameters.sort_by_key(|p| groups.iter().position(|g| *g == p.group));
    parameters
}

/// Whether a parameter is for a window panel the window does not have.
fn beyond_the_panels(opo: &OpoObject, parameter: &Parameter) -> bool {
    let Some(panel) = parameter
        .name
        .strip_prefix("panel_")
        .and_then(|rest| rest.strip_suffix("_operation"))
        .and_then(|n| n.parse::<u64>().ok())
    else {
        return false;
    };
    let panels = opo.values.get("panels").and_then(Value::as_u64);
    panel > panels.unwrap_or(TYPE_PANELS)
}

/// What a whole-number setting may be: a window has one to three panels.
fn whole_range(name: &str) -> RangeInclusive<f64> {
    if name == "panels" {
        1.0..=3.0
    } else {
        -1e9..=1e9
    }
}

impl Curva {
    /// The settings of a wall or door, in OPO's groups, with a door's hinge and swing after them.
    pub(crate) fn opo_properties(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type == WALL_TYPE || opo.opo_type == SLAB_TYPE {
            self.wall_level(ui, id, opo);
        }
        // A slab with its own layer thicknesses says what a change of style does to them.
        if opo.opo_type == SLAB_TYPE && !read_style(&opo.values).own.is_empty() {
            let say = self.text.render(&Message::new("ui.slab.own_dropped"));
            ui.label(say);
        }
        self.roof_edge_row(ui, id, opo);
        self.roof_type_row(ui, id, opo);
        self.roof_overhang_row(ui, id, opo);
        let mut group = String::new();
        for parameter in by_group(parameters(&opo.opo_type)) {
            if set_by_level(&self.doc.state().levels, opo, &parameter.name) {
                continue;
            }
            if parameter.group != group {
                group.clone_from(&parameter.group);
                ui_kit::section(ui, group.clone());
            }
            if beyond_the_panels(opo, &parameter) {
                continue;
            }
            self.opo_setting(ui, id, opo, &parameter);
        }
        self.quantities_rows(ui, id, opo);
        if opo.opo_type == COLUMN_TYPE {
            self.column_cover(ui, id, opo);
        }
        if is_opening(&opo.opo_type) && opo.host.is_some() {
            let of = if opo.opo_type == WINDOW_TYPE {
                "ui.opo.window_sides"
            } else {
                "ui.opo.door_sides"
            };
            let say = self.text.render(&Message::new(of));
            ui_kit::section(ui, say);
            self.door_sides(ui, id, opo);
        }
    }

    /// A roof's form: shed, gable or hip. Its slopes and settings stay as they are; an overhang the
    /// new form refuses is shown under the overhang row.
    fn roof_type_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE {
            return;
        }
        let current = opo
            .values
            .get("form")
            .and_then(Value::as_str)
            .unwrap_or("gable")
            .to_owned();
        let mut chosen = current.clone();
        let label = self.text.render(&Message::new("ui.roof.type"));
        let selected = self.text.render(&Message::new(form_key(&current)));
        ui_kit::labelled_dropdown(ui, label, selected, |ui| {
            for form in ["shed", "gable", "hip"] {
                let name = self.text.render(&Message::new(form_key(form)));
                ui_kit::pick(ui, &mut chosen, form.to_owned(), name);
            }
        });
        if chosen != current {
            self.doc.edit_opo(id, |o| {
                curva_architecture::roofs::set_form(&mut o.values, &chosen);
            });
        }
    }

    /// A roof's edge: its number along the outline, and a slope for it, or Gable (90°). The rule
    /// keeps a gable's ends, so only the picked edge changes; a failure is shown under the row.
    fn roof_edge_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE {
            return;
        }
        let Some(count) = opo
            .inputs
            .get(curva_document::opo::BOUNDARY)
            .map(|b| b.len() as u64)
        else {
            return;
        };
        let edge_key = egui::Id::unique(("roof-edge", id));
        let slope_key = egui::Id::unique(("roof-edge-slope", id));
        let error_key = egui::Id::unique(("roof-edge-error", id));
        let mut edge = ui
            .data(|d| d.get_temp::<u64>(edge_key))
            .unwrap_or(1)
            .clamp(1, count.max(1));
        let mut angle = ui
            .data(|d| d.get_temp::<f64>(slope_key))
            .unwrap_or(curva_architecture::roofs::DEFAULT_SLOPE);
        let mut apply = None;
        let set = self.text.render(&Message::new("ui.roof.set_edge"));
        let gable = self.text.render(&Message::new("ui.roof.gable"));
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.roof.edge")));
            ui.add(egui::DragValue::new(&mut edge).range(1..=count.max(1)));
            ui.add(
                egui::DragValue::new(&mut angle)
                    .range(curva_architecture::roofs::MIN_SLOPE..=90.0)
                    .suffix("°"),
            );
            if ui.button(set).clicked() {
                apply = Some(angle);
            }
            if ui.button(gable).clicked() {
                apply = Some(90.0);
            }
        });
        ui.data_mut(|d| {
            d.insert_temp(edge_key, edge);
            d.insert_temp(slope_key, angle);
        });
        if let Some(angle) = apply {
            let error = self.apply_roof_edge(id, edge, angle).unwrap_or_default();
            ui.data_mut(|d| d.insert_temp(error_key, error));
        }
        if let Some(message) = ui
            .data(|d| d.get_temp::<String>(error_key))
            .filter(|m| !m.is_empty())
        {
            ui.label(message);
        }
    }

    /// A roof's overhang in metres, remembered on the roof. Zero leaves the roof as it was. When the
    /// roof's sides differ in slope, or its shape refuses an overhang, the reason is shown under it.
    fn roof_overhang_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE {
            return;
        }
        let key = curva_architecture::roof_overhang::OVERHANG_KEY;
        let before = opo.values.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        let mut overhang = before;
        let label = self.text.render(&Message::new("ui.roof.overhang"));
        ui.horizontal(|ui| {
            ui.label(label);
            ui.add(
                egui::DragValue::new(&mut overhang)
                    .range(0.0..=100.0)
                    .speed(0.01)
                    .suffix(" m"),
            );
        });
        if overhang != before {
            self.doc.edit_opo(id, |o| {
                curva_architecture::roof_overhang::set_overhang(&mut o.values, overhang);
            });
        }
        let boundary = opo.inputs.get(curva_document::opo::BOUNDARY);
        if let (true, Some(boundary)) = (overhang > 0.0, boundary) {
            let check = curva_architecture::roof_overhang::edge_angles(&opo.values, boundary)
                .and_then(|angles| curva_architecture::roof_overhang::overhang_drop(&angles, 1.0));
            if let Err(refusal) = check {
                ui.label(self.text.render(&Message::new(refusal.key())));
            }
        }
    }

    /// Gives the roof's edge its own slope through the one rule the command also uses. Returns the
    /// reason when the rule refuses, and nothing changes then.
    fn apply_roof_edge(&mut self, id: u64, edge: u64, angle: f64) -> Option<String> {
        let opo = self.doc.opo_object(id)?.clone();
        let boundary = opo.inputs.get(curva_document::opo::BOUNDARY)?.clone();
        let mut values = opo.values.clone();
        match curva_architecture::roofs::edge_slope(&mut values, &boundary, edge, angle) {
            Ok(()) => {
                self.doc.edit_opo(id, |o| o.values = values);
                None
            }
            Err(refusal) => Some(self.text.render(&Message::new(refusal.key()))),
        }
    }

    /// A column's or beam's length and volume, read-only, under its settings. The volume is uncut
    /// for now: cuts by slabs or other members are not taken off.
    fn member_quantities(&self, ui: &mut egui::Ui, opo: &OpoObject) {
        let Some(path) = opo.inputs.get(PATH) else {
            return;
        };
        let millimetres = self.doc.state().unit.millimetres();
        let units = curva_document::quantities::path_length_units(path);
        ui_kit::section(ui, "Quantities".to_owned());
        ui.label(format!(
            "Length {}",
            m_text(curva_document::spaces::metres(units, millimetres))
        ));
        if let Some(volume) =
            curva_document::quantities::member_volume_m3(&opo.values, path, millimetres)
        {
            ui.label(format!(
                "Volume {volume:.2} m3, uncut: cuts by slabs or other members are not taken off yet"
            ));
        }
    }

    /// The quantities of an object as read-only rows at the end of its settings: a wall's length and
    /// area. The values are its own, in the document's unit, and nothing is written.
    fn quantities_rows(&self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type == COLUMN_TYPE || opo.opo_type == BEAM_TYPE {
            self.member_quantities(ui, opo);
            return;
        }
        if opo.opo_type != WALL_TYPE {
            return;
        }
        let (Some(path), Some(height)) = (
            opo.inputs.get(PATH),
            opo.values.get("unconnected_height").and_then(Value::as_f64),
        ) else {
            return;
        };
        // An opening with both its sizes given takes its width times its height out of the wall.
        // Openings on their type's own size are not counted yet.
        let openings_m2: f64 = self
            .doc
            .hosted_by(id)
            .into_iter()
            .filter_map(|door| {
                self.doc
                    .opo_object(door)
                    .filter(|o| is_opening(&o.opo_type))
            })
            .filter_map(|o| {
                let size = DoorSize::of(&o.opo_type, &o.values);
                Some(size.width? * size.height? / 1.0e6)
            })
            .sum();
        let millimetres = self.doc.state().unit.millimetres();
        ui_kit::section(ui, "Quantities".to_owned());
        for line in wall_quantities(path, height, millimetres, openings_m2) {
            ui.label(line);
        }
    }

    /// The level a wall or slab is on, and whether a wall reaches the one above; nothing in a model
    /// with no levels.
    fn wall_level(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let levels = &self.doc.state().levels;
        if levels.is_empty() {
            return;
        }
        let none = self.text.render(&Message::new("ui.levels.none"));
        let names: Vec<(u64, String)> = levels
            .highest_first()
            .iter()
            .map(|l| (l.id, l.name.clone()))
            .collect();
        let was = opo.level.map(|l| l.id);
        let mut chosen = was;
        let shown = names
            .iter()
            .find(|(level, _)| Some(*level) == was)
            .map_or_else(|| none.clone(), |(_, name)| name.clone());
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.levels.level")));
            ui_kit::dropdown(ui, ("opo-level", id), shown, |ui| {
                ui_kit::pick(ui, &mut chosen, None, &none);
                for (level, name) in &names {
                    ui_kit::pick(ui, &mut chosen, Some(*level), name);
                }
            });
        });
        if chosen != was {
            self.doc.put_on_level(id, chosen);
        } else if let Some(level) = opo.level.filter(|_| opo.opo_type == WALL_TYPE) {
            let mut reaches = level.reaches_above;
            let say = self.text.render(&Message::new("ui.levels.reaches_above"));
            ui.horizontal(|ui| {
                ui.label(say);
                if ui_kit::toggle(ui, &mut reaches, "").changed() {
                    self.doc.edit_opo(id, |wall| {
                        if let Some(level) = &mut wall.level {
                            level.reaches_above = reaches;
                        }
                    });
                }
            });
        }
    }

    /// One setting: its label and the widget for its kind. Kinds the panel cannot edit yet
    /// (property sets, materials, colours, components) show as a dash.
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
                "integer" => {
                    let key = ui.make_persistent_id(("opo-number", id, &parameter.name));
                    let shown = current.as_f64().unwrap_or(0.0);
                    let range = whole_range(&parameter.name);
                    if let Some(number) = committed_drag(ui, key, shown, |number| {
                        let field = egui::DragValue::new(number).range(range).speed(0.02);
                        field.fixed_decimals(0)
                    }) {
                        value = serde_json::json!(number.round() as i64);
                    }
                }
                "length" | "number" | "angle" => {
                    let key = ui.make_persistent_id(("opo-number", id, &parameter.name));
                    let shown = current.as_f64().unwrap_or(0.0);
                    if let Some(number) = committed_number(ui, key, shown, -1e9..=1e9, 0.01) {
                        value = serde_json::json!(number);
                    }
                }
                "boolean" => {
                    let mut on = current.as_bool().unwrap_or(false);
                    if ui_kit::toggle(ui, &mut on, "").changed() {
                        value = Value::Bool(on);
                    }
                }
                "choice" => {
                    let mut chosen = current.as_str().unwrap_or_default().to_owned();
                    let before = chosen.clone();
                    ui_kit::dropdown(
                        ui,
                        ("opo-choice", id, &parameter.name),
                        chosen.clone(),
                        |ui| {
                            for option in &parameter.options {
                                ui_kit::pick(ui, &mut chosen, option.clone(), option);
                            }
                        },
                    );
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
                "layers" => {
                    if let Some(layers) = self.layer_thicknesses(ui, id, &parameter.name, &current)
                    {
                        value = layers;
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

    /// A wall's layers, each with its thickness in metres. Returns the whole list when one of
    /// the thicknesses is committed; the layers themselves are not added or removed here.
    fn layer_thicknesses(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        name: &str,
        current: &Value,
    ) -> Option<Value> {
        let mut layers = current.as_array().cloned().unwrap_or_default();
        let mut changed = false;
        ui.vertical(|ui| {
            for (index, layer) in layers.iter_mut().enumerate() {
                let material = layer
                    .get("material")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let shown = layer
                    .get("thickness")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let key = ui.make_persistent_id(("opo-layer", id, name, index));
                ui.horizontal(|ui| {
                    ui.label(&material);
                    if let Some(thickness) =
                        committed_number(ui, key, shown, LAYER_THICKNESS, 0.001)
                    {
                        layer["thickness"] = serde_json::json!(thickness);
                        changed = true;
                    }
                });
            }
        });
        changed.then_some(Value::Array(layers))
    }

    /// A column's cover: the slab that covers its top, how far the cut goes past the section, and a
    /// way to remove the link. The slab is kept as a link, so the top follows it.
    fn column_cover(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let none = self.text.render(&Message::new("ui.column.cover_none"));
        let heading = self.text.render(&Message::new("ui.column.covered_by"));
        ui_kit::section(ui, heading);
        let slabs: Vec<(u64, String)> = self
            .doc
            .state()
            .objects
            .iter()
            .filter(|o| {
                self.doc
                    .opo_object(o.id)
                    .is_some_and(|x| x.inputs.contains_key(BOUNDARY))
            })
            .map(|o| {
                let name = if o.name.is_empty() {
                    format!("#{}", o.id)
                } else {
                    o.name.clone()
                };
                (o.id, name)
            })
            .collect();
        let was = opo.cover.map(|c| c.slab);
        let mut chosen = was;
        let shown = slabs
            .iter()
            .find(|(slab, _)| Some(*slab) == was)
            .map_or_else(|| none.clone(), |(_, name)| name.clone());
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.column.slab")));
            ui_kit::dropdown(ui, ("column-slab", id), shown, |ui| {
                ui_kit::pick(ui, &mut chosen, None, &none);
                for (slab, name) in &slabs {
                    ui_kit::pick(ui, &mut chosen, Some(*slab), name);
                }
            });
        });
        if chosen != was {
            match chosen {
                None => self.doc.edit_opo(id, |column| column.cover = None),
                Some(slab) => {
                    let extension = opo.cover.map_or(0.0, |c| c.extension);
                    self.doc.link_column_cover(id, slab, extension);
                }
            }
            return;
        }
        let Some(cover) = opo.cover else {
            return;
        };
        let label = self.text.render(&Message::new("ui.column.extension"));
        let key = egui::Id::new(("column-cover-extension", id));
        ui.horizontal(|ui| {
            ui.label(label);
            if let Some(metres) = committed_number(ui, key, cover.extension, 0.0..=2.0, 0.01) {
                self.doc.edit_opo(id, |column| {
                    if let Some(cover) = column.cover.as_mut() {
                        cover.extension = metres;
                    }
                });
            }
        });
        let unlink = self.text.render(&Message::new("ui.column.unlink"));
        if ui.button(unlink).clicked() {
            self.doc.edit_opo(id, |column| column.cover = None);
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
        let hinge_changed = ui_kit::toggle(ui, &mut hinge, hinge_right).changed();
        let swing_changed = ui_kit::toggle(ui, &mut flipped, swing).changed();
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

#[cfg(test)]
mod tests {
    use super::set_by_level;
    use curva_document::Document;
    use curva_document::levels::OnLevel;
    use curva_document::opo::OpoObject;

    #[test]
    fn a_wall_reaching_the_level_above_has_no_height_of_its_own_to_set() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let mut wall = OpoObject::new("IfcWall");
        wall.level = Some(OnLevel {
            id: ground,
            reaches_above: true,
        });
        // With no level above, the wall's own height counts.
        assert!(!set_by_level(
            &doc.state().levels,
            &wall,
            "unconnected_height"
        ));
        doc.add_level("First floor", 3000.0).unwrap();
        let levels = &doc.state().levels;
        assert!(set_by_level(levels, &wall, "unconnected_height"));
        assert!(set_by_level(levels, &wall, "top_mode"));
        assert!(!set_by_level(levels, &wall, "top_offset"));
        wall.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        assert!(!set_by_level(levels, &wall, "unconnected_height"));
    }
}

#[cfg(test)]
mod quantity_tests {
    use super::*;

    #[test]
    fn a_wall_reads_the_same_length_and_area_in_a_metre_and_a_millimetre_model() {
        // A 3 m wall, 3 m high: 9 m2 of gross area whether the model is in metres or millimetres.
        let metre = wall_quantities(&[[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]], 3.0, 1000.0, 0.0);
        let millimetre = wall_quantities(&[[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]], 3.0, 1.0, 0.0);
        assert_eq!(
            metre,
            ["Length 3.00 m", "Gross area 9.00 m2", "Net area 9.00 m2"]
        );
        assert_eq!(millimetre, metre);
    }

    #[test]
    fn a_door_in_a_wall_comes_out_of_its_net_area_only() {
        // The same 3 m wall with a 900 by 2100 mm door in it: 1.89 m2 out, the gross stays 9.00.
        let with_door = wall_quantities(&[[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]], 3.0, 1000.0, 1.89);
        assert_eq!(with_door[1], "Gross area 9.00 m2");
        assert_eq!(with_door[2], "Net area 7.11 m2");
    }
}

/// The locale key of a roof form's name.
fn form_key(form: &str) -> &'static str {
    match form {
        "shed" => "ui.roof.type.shed",
        "hip" => "ui.roof.type.hip",
        _ => "ui.roof.type.gable",
    }
}
