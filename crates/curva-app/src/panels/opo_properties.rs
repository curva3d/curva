//! A wall's or door's settings in the Properties panel (spec `docs/specs/opo-walls-and-doors.md`
//! §4): OPO's parameters, grouped as OPO groups them, and a door's hinge and swing sides. A change
//! rebuilds the object at once and is one undo step; a dragged number is one step when let go.

use crate::panels::setting_units::MeasureField;
use crate::*;
use curva_architecture::doors::is_opening;
use curva_architecture::library_inputs::{self, Group, Input};
use curva_architecture::library_versions::{self, VERSION_KEY};
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_architecture::settings::{Parameter, current_parameters, parameters};
use curva_architecture::slab_walls::{FOLLOWS, record_of};
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;
use curva_document::Measure;
use curva_document::levels::Levels;
use curva_document::opo::{OpoObject, PATH};
use curva_document::quantities;
use curva_document::quantities::walls::wall_figures;
use serde_json::Value;
use serde_json::json;
use std::ops::RangeInclusive;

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
pub(crate) fn committed_drag(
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

/// The parameters an object declares: the newest version's for an object built with it, the
/// bundled (older) version's for any other.
fn declared(opo: &OpoObject) -> Vec<Parameter> {
    if curva_architecture::slabs::is_newer(&opo.values) {
        return curva_architecture::settings::newer_slab_parameters();
    }
    let current =
        opo.values.get(VERSION_KEY).and_then(Value::as_str) == Some(library_versions::CURRENT);
    if current {
        current_parameters(&opo.opo_type)
    } else {
        parameters(&opo.opo_type)
    }
}

/// A group's heading in Properties.
fn group_title(group: Group) -> &'static str {
    match group {
        Group::Shape => "Shape",
        Group::Frame => "Frame",
        Group::Glass => "Glass",
        Group::Drawing => "Drawing",
        Group::More => "More",
    }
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

/// The first of an object's numbers that is set, under any of `names`.
fn number_of(opo: &OpoObject, names: &[&str]) -> Option<f64> {
    names
        .iter()
        .find_map(|name| opo.values.get(*name)?.as_f64())
}

/// The metres a wall's own layers add up to, when it has layers of its own.
fn layers_thickness_m(opo: &OpoObject) -> Option<f64> {
    let layers = opo.values.get("layers")?.as_array()?;
    Some(
        layers
            .iter()
            .filter_map(|layer| layer.get("thickness").and_then(Value::as_f64))
            .sum(),
    )
}

/// The area in square metres of the openings a wall hosts that have both sizes given.
fn openings_m2(doc: &Document, wall: u64) -> f64 {
    doc.hosted_by(wall)
        .into_iter()
        .filter_map(|id| doc.opo_object(id))
        .filter_map(|opening| {
            let width = number_of(opening, &["nominal_width", "width"])?;
            let height = number_of(opening, &["nominal_height", "height"])?;
            Some(width * height)
        })
        .sum()
}

/// One figure's row: its label, then its value.
fn figure_row(ui: &mut egui::Ui, label: String, value: String) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.label(value);
    });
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
    /// A column's or beam's standard section: its name, or Custom once a size is changed by hand.
    fn member_section_row(&mut self, ui: &mut egui::Ui, opo: &OpoObject) {
        if opo.opo_type != COLUMN_TYPE && opo.opo_type != BEAM_TYPE {
            return;
        }
        let Some(name) = curva_architecture::steel_sections::label(&opo.values) else {
            return;
        };
        let shown = if name == "Custom" {
            self.text.render(&Message::new("ui.member.custom"))
        } else {
            name
        };
        let label = self.text.render(&Message::new("ui.member.section"));
        ui.horizontal(|ui| {
            ui.label(label);
            ui.label(shown);
        });
    }

    pub(crate) fn opo_properties(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        self.member_section_row(ui, opo);
        self.roof_edge_row(ui, id, opo);
        self.roof_type_row(ui, id, opo);
        self.roof_overhang_row(ui, id, opo);
        self.flat_fall_row(ui, id, opo);
        self.follows_walls_row(ui, id, opo);
        if opo.opo_type == WALL_TYPE
            || opo.opo_type == SLAB_TYPE
            || opo.opo_type == curva_architecture::roofs::ROOF_TYPE
        {
            self.wall_level(ui, id, opo);
        }
        self.member_insertion_row(ui, id, opo);
        let declared = declared(opo);
        let drawn = self.library_rows(ui, id, opo, &declared);
        if opo.opo_type == WALL_TYPE {
            self.wall_figures_rows(ui, id, opo);
        }
        let mut group = String::new();
        for parameter in by_group(declared.clone()) {
            if drawn.contains(&parameter.name) || (is_flat_roof(opo) && parameter.name == "fall") {
                continue;
            }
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
        if opo.opo_type == COLUMN_TYPE || opo.opo_type == BEAM_TYPE {
            self.member_quantities(ui, opo);
        }
    }

    /// A roof's form: shed, gable or hip. Its slopes and settings stay as they are; an overhang the
    /// new form refuses is shown under the overhang row.
    fn roof_type_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE || is_flat_roof(opo) {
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
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE || is_flat_roof(opo) {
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
        if opo.opo_type != curva_architecture::roofs::ROOF_TYPE || is_flat_roof(opo) {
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

    /// A flat roof's fall, typed and shown in percent; the object keeps it as rise per metre of run.
    fn flat_fall_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if !is_flat_roof(opo) {
            return;
        }
        let before = opo
            .values
            .get("fall")
            .and_then(Value::as_f64)
            .unwrap_or(0.02)
            * 100.0;
        let mut percent = before;
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.roof.fall")));
            ui.add(
                egui::DragValue::new(&mut percent)
                    .range(0.0..=20.0)
                    .speed(0.1)
                    .suffix(" %"),
            );
        });
        if percent != before {
            self.doc.edit_opo(id, |o| {
                o.values
                    .insert("fall".to_owned(), serde_json::json!(percent / 100.0));
            });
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
    /// A column's or beam's insertion point: its first point, typed in the model's unit. Moving it
    /// moves the whole member, keeping its shape.
    fn member_insertion_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != COLUMN_TYPE && opo.opo_type != BEAM_TYPE {
            return;
        }
        let Some(first) = opo
            .inputs
            .get(curva_document::opo::PATH)
            .and_then(|path| path.first())
            .copied()
        else {
            return;
        };
        let mut at = first;
        let label = self.text.render(&Message::new("ui.member.insertion"));
        ui.horizontal(|ui| {
            ui.label(label);
            for value in &mut at {
                ui.add(egui::DragValue::new(value).speed(1.0));
            }
        });
        if at != first {
            let by: [f64; 3] = std::array::from_fn(|i| at[i] - first[i]);
            self.doc.edit_opo(id, |o| o.move_path(by));
        }
    }

    fn member_quantities(&self, ui: &mut egui::Ui, opo: &OpoObject) {
        let Some(path) = opo.inputs.get(PATH) else {
            return;
        };
        let millimetres = self.doc.state().unit.millimetres();
        let units = quantities::members::path_length_units(path);
        ui_kit::section(ui, "Quantities".to_owned());
        ui.label(format!("Length {:.2} m", units * (millimetres / 1000.0)))
            .on_hover_text("Along the member's axis, not its plan run");
        if let Some(volume) = quantities::members::member_volume_m3(&opo.values, path, millimetres)
        {
            ui.label(format!(
                "Volume {volume:.2} m3, uncut: cuts by slabs or other members are not taken off yet"
            ));
        }
    }

    /// A door's or window's library inputs, in their groups: Shape is open, the others are folded
    /// behind a More switch with how many rows they hold. Returns the names drawn here, so the
    /// settings list does not draw them again. Nothing for a type with no library inputs.
    fn library_rows(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        opo: &OpoObject,
        declared: &[Parameter],
    ) -> Vec<String> {
        let names: Vec<&str> = declared.iter().map(|p| p.name.as_str()).collect();
        let rows = library_inputs::shown(&opo.opo_type, &names);
        let mut drawn = Vec::new();
        for group in [
            Group::Shape,
            Group::Frame,
            Group::Glass,
            Group::Drawing,
            Group::More,
        ] {
            let members: Vec<&Input> = rows.iter().filter(|row| row.group == group).collect();
            if members.is_empty() {
                continue;
            }
            let title = group_title(group);
            let open = if group.folded() {
                let key = ui.make_persistent_id(("library-group", id, title));
                let mut open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
                let words = if open {
                    self.text.render(&Message::new("ui.style.less"))
                } else {
                    self.text.render(&Message::with(
                        "ui.style.more",
                        vec![members.len().to_string()],
                    ))
                };
                if ui_kit::section_with_more(ui, title, Some(words)) {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(key, open));
                }
                open
            } else {
                ui_kit::section(ui, title);
                true
            };
            for row in members {
                drawn.push(row.name.to_owned());
                if !open {
                    continue;
                }
                if let Some(parameter) = declared.iter().find(|p| p.name == row.name) {
                    self.opo_setting(ui, id, opo, parameter);
                }
            }
        }
        drawn
    }

    /// A slab that follows walls says so, with a way to turn the link off.
    fn follows_walls_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        if opo.opo_type != SLAB_TYPE || record_of(&opo.values).is_none() {
            return;
        }
        let say = |key: &'static str| -> String { self.text.render(&Message::new(key)) };
        ui.horizontal(|ui| {
            ui.label(say("ui.slab.follows_walls"));
            if ui.button(say("ui.slab.stop_following")).clicked() {
                self.doc.edit_opo(id, |slab| {
                    slab.values.remove(FOLLOWS);
                });
            }
        });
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

    /// The figures of a wall, read-only: its length, gross and net areas, thickness and volume.
    /// They come from the quantities module, the same one the schedules use, so the two agree.
    /// The volume is the net area times the thickness of the layers, and is left out when the
    /// wall has no layers of its own.
    fn wall_figures_rows(&self, ui: &mut egui::Ui, wall: u64, opo: &OpoObject) {
        let Some(path) = opo.inputs.get(PATH) else {
            return;
        };
        let Some(height) = number_of(opo, &["unconnected_height"]) else {
            return;
        };
        let millimetres = self.doc.state().unit.millimetres();
        let figures = wall_figures(path, height, millimetres, openings_m2(&self.doc, wall));
        let say = |key: &'static str| -> String { self.text.render(&Message::new(key)) };
        ui_kit::section(ui, say("ui.opo.wall_figures"));
        figure_row(
            ui,
            say("ui.opo.wall_length"),
            format!("{:.3} m", figures.length_m),
        );
        figure_row(
            ui,
            say("ui.opo.wall_gross_area"),
            format!("{:.2} m²", figures.gross_m2),
        );
        figure_row(
            ui,
            say("ui.opo.wall_net_area"),
            format!("{:.2} m²", figures.net_m2),
        );
        match layers_thickness_m(opo) {
            Some(thickness) => {
                figure_row(
                    ui,
                    say("ui.opo.wall_thickness"),
                    format!("{:.0} mm", thickness * 1000.0),
                );
                figure_row(
                    ui,
                    say("ui.opo.wall_volume"),
                    format!("{:.3} m³", figures.net_m2 * thickness),
                );
            }
            None => figure_row(ui, say("ui.opo.wall_thickness"), "—".to_owned()),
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
                    let measure = Measure::of(&parameter.kind, self.doc.state().unit);
                    if let Some(number) = measure.edit(ui, key, shown, &(-1e9..=1e9), 0.01) {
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
        self.commit_setting(id, opo, parameter, value, &current);
    }

    /// Stores a changed setting as one undo step. A library input changed on an object saved
    /// before versions moves it to the newest version, keeping the meaning it was drawn with.
    fn commit_setting(
        &mut self,
        id: u64,
        opo: &OpoObject,
        parameter: &Parameter,
        value: Value,
        current: &Value,
    ) {
        if value == *current {
            return;
        }
        let (name, default) = (parameter.name.clone(), parameter.default.clone());
        let library = library_inputs::of(&opo.opo_type)
            .iter()
            .any(|input| input.name == name);
        self.doc.edit_opo(id, |object| {
            if library {
                library_versions::switch_to_current(&object.opo_type, &mut object.values);
            }
            store(&mut object.values, &name, value, &default);
        });
        if name == "unconnected_height" {
            curva_architecture::wall_openings::warn_taller_openings(&self.doc, &[id]);
        }
    }

    /// A wall's layers, each with its thickness. Returns the whole list when one of
    /// the thicknesses is committed; the layers themselves are not added or removed here.
    fn layer_thicknesses(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        name: &str,
        current: &Value,
    ) -> Option<Value> {
        let measure = Measure::length(self.doc.state().unit);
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
                    if let Some(thickness) = measure.edit(ui, key, shown, &LAYER_THICKNESS, 0.001) {
                        layer["thickness"] = serde_json::json!(thickness);
                        changed = true;
                    }
                });
            }
        });
        changed.then_some(Value::Array(layers))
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

/// Sets a wall's base offset in millimetres, stored in metres as the command stores it. One step.
pub(crate) fn set_wall_base_offset(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() {
        return false;
    }
    doc.edit_opo(id, |wall| {
        wall.values
            .insert("base_offset".to_owned(), json!(mm / 1000.0));
    });
    true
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

/// The locale key of a roof form's name.
fn form_key(form: &str) -> &'static str {
    match form {
        "shed" => "ui.roof.type.shed",
        "hip" => "ui.roof.type.hip",
        _ => "ui.roof.type.gable",
    }
}

/// Whether a roof is the flat roof: its form is `flat`, and it has no shed, gable or hip to change.
fn is_flat_roof(opo: &OpoObject) -> bool {
    opo.values.get("form").and_then(Value::as_str) == Some("flat")
}
