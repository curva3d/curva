//! A wall's or door's settings in the Properties panel (spec `docs/specs/opo-walls-and-doors.md`
//! §4): OPO's parameters, grouped as OPO groups them, and a door's hinge and swing sides. A change
//! rebuilds the object at once and is one undo step; a dragged number is one step when let go.

use super::beam_rows::BEAM_ROW_PARAMETERS;
use super::column_rows::COLUMN_ROW_PARAMETERS;
use super::opening_rows::{OpeningEdit, OpeningRows, draw_opening_rows};
use crate::*;
use curva_architecture::doors::is_opening;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_architecture::settings::{Parameter, parameters};
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::wall_types::{wall_type_values, wall_types};
use curva_architecture::walls::{Alignment, WALL_TYPE, WallSettings};
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;
use curva_document::levels::Levels;
use curva_document::opo::{OpoObject, StyleRef};
use serde_json::{Value, json};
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
        if opo.opo_type == WALL_TYPE {
            self.wall_style_row(ui, id);
        }
        if opo.opo_type == WALL_TYPE || opo.opo_type == SLAB_TYPE {
            self.wall_level(ui, id, opo);
        }
        if opo.opo_type == WALL_TYPE {
            self.selected_wall_rows(ui, id, opo);
        }
        if opo.opo_type == BEAM_TYPE {
            self.beam_size_rows(ui, id, opo);
        }
        if opo.opo_type == COLUMN_TYPE {
            self.column_size_rows(ui, id, opo);
        }
        let mut group = String::new();
        for parameter in by_group(parameters(&opo.opo_type)) {
            if opo.opo_type == BEAM_TYPE && BEAM_ROW_PARAMETERS.contains(&parameter.name.as_str()) {
                continue;
            }
            if opo.opo_type == COLUMN_TYPE
                && COLUMN_ROW_PARAMETERS.contains(&parameter.name.as_str())
            {
                continue;
            }
            if opo.host.is_some()
                && is_opening(&opo.opo_type)
                && OPENING_ROW_PARAMETERS.contains(&parameter.name.as_str())
            {
                continue;
            }
            if opo.opo_type == WALL_TYPE && WALL_ROW_PARAMETERS.contains(&parameter.name.as_str()) {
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
        // The first layer is the inside one, the last the outside one (the left of the path is the
        // inside, as OPO defines the first layer); the order is shown as stored.
        let count = layers.len();
        let inside = self.text.render(&Message::new("ui.layers.inside"));
        let outside = self.text.render(&Message::new("ui.layers.outside"));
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
                let side = if index == 0 {
                    inside.as_str()
                } else if index + 1 == count {
                    outside.as_str()
                } else {
                    ""
                };
                ui.horizontal(|ui| {
                    ui.label(side);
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

    /// A door's hinge side and swing side, as Curva keeps them until OPO does (spec decision 4).
    /// The rows of a door or window: its size, and a door's hinge and swing. Each change is one
    /// undo step, the same as typing it in the command.
    fn door_sides(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let Some(host) = opo.host else {
            return;
        };
        let hinge_right = self.text.render(&Message::new("ui.opo.hinge_right"));
        let swing = self.text.render(&Message::new("ui.opo.swing_flipped"));
        let is_window = opo.opo_type == WINDOW_TYPE;
        let rows = OpeningRows {
            width_mm: crate::opening_dimensions::width_mm(&self.doc, opo).unwrap_or(0.0),
            height_mm: crate::opening_dimensions::height_mm(&self.doc, opo).unwrap_or(0.0),
            sill_mm: is_window.then(|| crate::opening_dimensions::sill_mm(opo).unwrap_or(0.0)),
            hinge: (!is_window).then(|| (host.hinge_flipped, hinge_right.clone())),
            swing: Some((host.swing_flipped, swing.clone())),
        };
        let salt = ui.make_persistent_id(("selected opening rows", id));
        for edit in draw_opening_rows(ui, salt, &rows) {
            match edit {
                OpeningEdit::Width(mm) => {
                    crate::opening_dimensions::set_size(
                        &mut self.doc,
                        id,
                        crate::opening_dimensions::Part::Width,
                        mm,
                    );
                }
                OpeningEdit::Height(mm) => {
                    crate::opening_dimensions::set_height(&mut self.doc, id, mm);
                }
                OpeningEdit::Sill(mm) => {
                    crate::opening_dimensions::set_size(
                        &mut self.doc,
                        id,
                        crate::opening_dimensions::Part::Sill,
                        mm,
                    );
                }
                OpeningEdit::HingeRight(on) => {
                    self.doc.edit_opo(id, |object| {
                        if let Some(host) = object.host.as_mut() {
                            host.hinge_flipped = on;
                        }
                    });
                }
                OpeningEdit::SwingFlipped(on) => {
                    self.doc.edit_opo(id, |object| {
                        if let Some(host) = object.host.as_mut() {
                            host.swing_flipped = on;
                        }
                    });
                }
            }
        }
    }
}

/// The size settings a door or window shows in its rows, which the generic list leaves out.
const OPENING_ROW_PARAMETERS: [&str; 5] = [
    "nominal_width",
    "nominal_height",
    "width",
    "height",
    "sill_height",
];

/// The wall settings a selected wall shows above OPO's list, which leaves them out.
const WALL_ROW_PARAMETERS: [&str; 4] = [
    "unconnected_height",
    "location_line",
    "top_mode",
    "base_offset",
];

/// Sets a wall's style, as the wall command does: the style's values, with the wall's own height,
/// alignment and base offset kept on top. One undo step.
pub(crate) fn set_wall_style(doc: &mut Document, id: u64, name: &str) -> bool {
    let Some(values) = wall_type_values(name) else {
        return false;
    };
    let name = name.to_owned();
    doc.edit_opo(id, |wall| {
        let settings = WallSettings::from_values(&wall.values);
        for (key, value) in values {
            wall.values.insert(key, value);
        }
        wall.values.extend(settings.values());
        wall.style = Some(StyleRef { name, size: None });
    });
    true
}

/// Sets a wall's height in millimetres, keeping its alignment. One undo step.
pub(crate) fn set_wall_height(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 {
        return false;
    }
    doc.edit_opo(id, |wall| {
        let mut settings = WallSettings::from_values(&wall.values);
        settings.height = mm;
        wall.values.extend(settings.values());
    });
    true
}

/// Sets a wall's alignment, keeping its height. One undo step.
pub(crate) fn set_wall_alignment(doc: &mut Document, id: u64, alignment: Alignment) -> bool {
    doc.edit_opo(id, |wall| {
        let mut settings = WallSettings::from_values(&wall.values);
        settings.alignment = alignment;
        wall.values.extend(settings.values());
    });
    true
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

/// Sets a wall's own thickness, in millimetres, when it has one layer of its own: the wall's copy
/// of the style's layers, so the style and the other walls keep theirs. False otherwise.
pub(crate) fn set_wall_thickness(doc: &mut Document, id: u64, mm: f64) -> bool {
    let single = doc
        .opo_object(id)
        .and_then(|wall| wall.values.get("layers"))
        .and_then(Value::as_array)
        .is_some_and(|layers| layers.len() == 1);
    if !single || !mm.is_finite() || mm <= 0.0 {
        return false;
    }
    doc.edit_opo(id, |wall| {
        if let Some(layers) = wall.values.get_mut("layers").and_then(Value::as_array_mut)
            && let [only] = layers.as_mut_slice()
        {
            only["thickness"] = json!(mm / 1000.0);
        }
    });
    true
}

/// The values of the wall rows, as the selected wall or the wall command gives them. Each row's
/// value is in the units the panel shows: millimetres for lengths.
pub(crate) struct WallRows {
    /// The style's name, or `None` when the wall has none.
    pub style: Option<String>,
    /// The total thickness in millimetres, or `None` when no layers set it.
    pub thickness_mm: Option<f64>,
    /// The wall's own single layer in millimetres, when it has one: only then is the total typed.
    pub own_layer_mm: Option<f64>,
    pub height_mm: f64,
    /// Whether a level above sets the height, so the row only reads it.
    pub height_by_level: bool,
    pub alignment: Alignment,
    pub base_offset_mm: f64,
    /// The command's Offset, in millimetres, which moves its drawn line. `None` for a selected wall.
    pub offset_mm: Option<f64>,
    /// How the Flip row shows: not at all, as a button that flips a selected wall's layers, or as
    /// the command's switch with its current value.
    pub flip: FlipRow,
}

/// How the shared rows show Flip.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlipRow {
    Hidden,
    Button,
    Switch(bool),
}

/// A change the shared rows report, for the caller to apply to its own wall or command.
pub(crate) enum WallEdit {
    Style(String),
    Thickness(f64),
    Height(f64),
    Alignment(Alignment),
    BaseOffset(f64),
    Offset(f64),
    /// The Flip button: swap a selected wall's layers over.
    Flip,
    /// The command's Flip switch, set to a value.
    SetFlip(bool),
}

/// Draws the wall rows in the command's order: Style, Total thickness, Height, Alignment and Base
/// offset. Returns what the user changed; the caller applies it.
pub(crate) fn draw_wall_rows(ui: &mut egui::Ui, salt: egui::Id, rows: &WallRows) -> Vec<WallEdit> {
    let style_text = rows.style.clone().unwrap_or_else(|| "—".to_owned());
    let mut thickness = rows.own_layer_mm.or(rows.thickness_mm).unwrap_or(0.0);
    let mut height = rows.height_mm;
    let mut offset = rows.base_offset_mm;
    let mut command_offset = rows.offset_mm.unwrap_or(0.0);
    let mut flip_switch = match rows.flip {
        FlipRow::Switch(on) => Some(on),
        _ => None,
    };
    let (mut thickness_changed, mut height_changed, mut offset_changed) = (false, false, false);
    let (mut offset_move_changed, mut flip_clicked, mut flip_switch_changed) =
        (false, false, false);
    let mut style_pick: Option<String> = None;
    let mut alignment_pick: Option<Alignment> = None;

    egui::Grid::new(salt).show(ui, |ui| {
        style_pick = style_row(ui, salt, &style_text);
        thickness_changed = thickness_row(ui, rows, &mut thickness);
        height_changed = height_row(ui, rows, &mut height);
        alignment_pick = alignment_row(ui, salt, rows.alignment);
        ui.label("Base offset");
        let drag = egui::DragValue::new(&mut offset).speed(10.0).suffix(" mm");
        offset_changed = ui.add(drag).changed();
        ui.end_row();
        if rows.offset_mm.is_some() {
            ui.label("Offset");
            let drag = egui::DragValue::new(&mut command_offset)
                .speed(10.0)
                .suffix(" mm");
            offset_move_changed = ui.add(drag).changed();
            ui.end_row();
        }
        (flip_clicked, flip_switch_changed) = flip_row(ui, &rows.flip, &mut flip_switch);
    });

    let mut edits = Vec::new();
    if let Some(name) = style_pick {
        edits.push(WallEdit::Style(name));
    }
    if thickness_changed {
        edits.push(WallEdit::Thickness(thickness));
    }
    if height_changed {
        edits.push(WallEdit::Height(height));
    }
    if let Some(alignment) = alignment_pick {
        edits.push(WallEdit::Alignment(alignment));
    }
    if offset_changed {
        edits.push(WallEdit::BaseOffset(offset));
    }
    if offset_move_changed {
        edits.push(WallEdit::Offset(command_offset));
    }
    if flip_clicked {
        edits.push(WallEdit::Flip);
    }
    if flip_switch_changed && let Some(on) = flip_switch {
        edits.push(WallEdit::SetFlip(on));
    }
    edits
}

/// The Style row: a dropdown of the wall types. Returns the style picked, if any.
fn style_row(ui: &mut egui::Ui, salt: egui::Id, style_text: &str) -> Option<String> {
    let mut pick = None;
    ui.label("Style");
    ui_kit::dropdown(ui, ("wall rows style", salt), style_text, |ui| {
        for wall in wall_types() {
            let on = wall.name == style_text;
            if ui_kit::choice(ui, on, wall.name.as_str()).clicked() {
                pick = Some(wall.name);
            }
        }
    });
    ui.end_row();
    pick
}

/// The Total thickness row: an own layer's thickness can be typed; a style's total only reads.
/// Returns whether the typed value changed.
fn thickness_row(ui: &mut egui::Ui, rows: &WallRows, thickness: &mut f64) -> bool {
    ui.label("Total thickness");
    let mut changed = false;
    if rows.own_layer_mm.is_some() {
        let drag = egui::DragValue::new(thickness)
            .speed(1.0)
            .range(0.0..=f64::MAX)
            .suffix(" mm");
        changed = ui
            .add(drag)
            .on_hover_text("This wall's own layer. The style keeps its own.")
            .changed();
    } else {
        let text = rows
            .thickness_mm
            .map_or("—".to_owned(), |mm| format!("{mm:.0} mm"));
        let hint = match &rows.style {
            Some(name) => format!("The layers of the style {name} set it."),
            None => "The wall's own layers set it.".to_owned(),
        };
        ui.label(text).on_hover_text(hint);
    }
    ui.end_row();
    changed
}

/// The Height row: typed, or said to be set by the level above. Returns whether it changed.
fn height_row(ui: &mut egui::Ui, rows: &WallRows, height: &mut f64) -> bool {
    ui.label("Height");
    let mut changed = false;
    if rows.height_by_level {
        ui.label("Set by the level above");
    } else {
        let drag = egui::DragValue::new(height)
            .speed(10.0)
            .range(0.0..=f64::MAX)
            .suffix(" mm");
        changed = ui.add(drag).changed();
    }
    ui.end_row();
    changed
}

/// The Alignment row: a dropdown of the alignments. Returns the alignment picked, if any.
fn alignment_row(ui: &mut egui::Ui, salt: egui::Id, current: Alignment) -> Option<Alignment> {
    let mut pick = None;
    ui.label("Alignment");
    ui_kit::dropdown(ui, ("wall rows alignment", salt), current.name(), |ui| {
        for alignment in Alignment::ALL {
            if ui_kit::choice(ui, alignment == current, alignment.name()).clicked() {
                pick = Some(alignment);
            }
        }
    });
    ui.end_row();
    pick
}

/// The Flip row: a button, a switch, or nothing. Returns whether the button was clicked and
/// whether the switch changed.
fn flip_row(ui: &mut egui::Ui, flip: &FlipRow, switch: &mut Option<bool>) -> (bool, bool) {
    match flip {
        FlipRow::Hidden => (false, false),
        FlipRow::Button => {
            ui.label("Flip");
            let clicked = ui.button("Flip layers").clicked();
            ui.end_row();
            (clicked, false)
        }
        FlipRow::Switch(_) => {
            ui.label("Flip");
            let mut changed = false;
            if let Some(on) = switch.as_mut() {
                let text = if *on { "On" } else { "Off" };
                changed = crate::ui_kit::toggle(ui, on, text).changed();
            }
            ui.end_row();
            (false, changed)
        }
    }
}

impl Curva {
    /// The rows of a selected wall, drawn by the shared rows, each change one undo step.
    pub(crate) fn selected_wall_rows(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let settings = WallSettings::from_values(&opo.values);
        let layers: Vec<f64> = opo
            .values
            .get("layers")
            .and_then(Value::as_array)
            .map(|layers| {
                layers
                    .iter()
                    .map(|layer| layer["thickness"].as_f64().unwrap_or(0.0))
                    .collect()
            })
            .unwrap_or_default();
        let rows = WallRows {
            style: opo.style.as_ref().map(|s| s.name.clone()),
            thickness_mm: (!layers.is_empty()).then(|| layers.iter().sum::<f64>() * 1000.0),
            own_layer_mm: (layers.len() == 1).then(|| layers[0] * 1000.0),
            height_mm: settings.height,
            height_by_level: set_by_level(&self.doc.state().levels, opo, "unconnected_height"),
            alignment: settings.alignment,
            offset_mm: None,
            flip: FlipRow::Button,
            base_offset_mm: opo
                .values
                .get("base_offset")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                * 1000.0,
        };
        let salt = ui.make_persistent_id(("selected wall rows", id));
        for edit in draw_wall_rows(ui, salt, &rows) {
            match edit {
                WallEdit::Style(name) => {
                    set_wall_style(&mut self.doc, id, &name);
                }
                WallEdit::Thickness(mm) => {
                    set_wall_thickness(&mut self.doc, id, mm);
                }
                WallEdit::Height(mm) => {
                    set_wall_height(&mut self.doc, id, mm);
                }
                WallEdit::Alignment(alignment) => {
                    set_wall_alignment(&mut self.doc, id, alignment);
                }
                WallEdit::Offset(_) | WallEdit::SetFlip(_) => {}
                WallEdit::Flip => {
                    curva_commands::recipe::flip_wall_layers(&mut self.doc, id);
                }
                WallEdit::BaseOffset(mm) => {
                    set_wall_base_offset(&mut self.doc, id, mm);
                }
            }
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
mod selected_wall_tests {
    use super::*;
    use curva_document::opo::PATH;

    fn wall(doc: &mut Document) -> u64 {
        let mut wall =
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
        wall.values
            .insert("unconnected_height".to_owned(), json!(2.8));
        wall.values
            .insert("location_line".to_owned(), json!("core_centre"));
        doc.add_opo(wall)
    }

    fn settings_of(doc: &Document, id: u64) -> WallSettings {
        WallSettings::from_values(&doc.opo_object(id).expect("a wall").values)
    }

    #[test]
    fn a_new_height_keeps_the_alignment() {
        let mut doc = Document::default();
        let id = wall(&mut doc);
        let before = settings_of(&doc, id).alignment;
        assert!(set_wall_height(&mut doc, id, 3000.0));
        let after = settings_of(&doc, id);
        assert!((after.height - 3000.0).abs() < 1e-6);
        assert_eq!(after.alignment, before);
    }

    #[test]
    fn a_new_alignment_keeps_the_height() {
        let mut doc = Document::default();
        let id = wall(&mut doc);
        assert!(set_wall_alignment(&mut doc, id, Alignment::ALL[0]));
        assert!((settings_of(&doc, id).height - 2800.0).abs() < 1e-6);
    }

    #[test]
    fn a_style_keeps_the_height_and_is_one_undo_step() {
        let mut doc = Document::default();
        let id = wall(&mut doc);
        let name = wall_types()[0].name.clone();
        assert!(set_wall_style(&mut doc, id, &name));
        let object = doc.opo_object(id).expect("a wall");
        assert_eq!(
            object.style.as_ref().map(|s| s.name.as_str()),
            Some(name.as_str())
        );
        assert!((settings_of(&doc, id).height - 2800.0).abs() < 1e-6);
        doc.undo();
        assert!(doc.opo_object(id).expect("a wall").style.is_none());
    }

    #[test]
    fn a_single_layer_wall_sets_its_own_thickness_and_leaves_the_style_alone() {
        let mut doc = Document::default();
        let id = wall(&mut doc);
        doc.edit_opo(id, |wall| {
            wall.values.insert(
                "layers".to_owned(),
                json!([{"material": "brick", "thickness": 0.2, "function": "structure", "core": true}]),
            );
        });
        assert!(set_wall_thickness(&mut doc, id, 300.0));
        let layer = &doc.opo_object(id).expect("a wall").values["layers"][0];
        assert_eq!(layer["thickness"].as_f64(), Some(0.3));
        assert_eq!(
            layer["material"].as_str(),
            Some("brick"),
            "its other fields stay"
        );
    }

    #[test]
    fn a_wall_with_two_layers_keeps_its_thickness_as_a_readout() {
        let mut doc = Document::default();
        let id = wall(&mut doc);
        doc.edit_opo(id, |wall| {
            wall.values.insert(
                "layers".to_owned(),
                json!([{"thickness": 0.1}, {"thickness": 0.1}]),
            );
        });
        assert!(!set_wall_thickness(&mut doc, id, 300.0));
    }

    #[test]
    fn a_base_offset_is_stored_in_metres() {
        let mut doc = Document::default();
        let id = wall(&mut doc);
        assert!(set_wall_base_offset(&mut doc, id, 250.0));
        let stored = doc.opo_object(id).expect("a wall").values["base_offset"].as_f64();
        assert_eq!(stored, Some(0.25));
    }
}

#[cfg(test)]
mod opening_row_tests {
    use super::*;

    #[test]
    fn a_window_and_a_door_list_each_size_once_and_the_rows_do_not_repeat_it() {
        for (kind, sizes) in [
            (WINDOW_TYPE, &["width", "height", "sill_height"][..]),
            (
                curva_architecture::doors::DOOR_TYPE,
                &["nominal_width", "nominal_height"][..],
            ),
        ] {
            let names: Vec<String> = parameters(kind).into_iter().map(|p| p.name).collect();
            let generic: Vec<&String> = names
                .iter()
                .filter(|n| !OPENING_ROW_PARAMETERS.contains(&n.as_str()))
                .collect();
            for size in sizes {
                let listed = names.iter().filter(|n| n.as_str() == *size).count();
                let shown_again = generic.iter().filter(|n| n.as_str() == *size).count();
                assert!(listed <= 1, "{kind}: {size} is listed {listed} times");
                assert_eq!(shown_again, 0, "{kind}: {size} is also a generic row");
            }
        }
    }
}
