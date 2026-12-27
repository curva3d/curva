//! A wall's or door's settings in the Properties panel (spec `docs/specs/opo-walls-and-doors.md`
//! §4): OPO's parameters, grouped as OPO groups them, and a door's hinge and swing sides. A change
//! rebuilds the object at once and is one undo step; a dragged number is one step when let go.

use super::member_profile;
use crate::panels::setting_units::MeasureField;
use crate::*;
use curva_architecture::doors::is_opening;
use curva_architecture::library_inputs::{self, Group, Input};
use curva_architecture::library_versions::{self, VERSION_KEY};
use curva_architecture::settings::{Parameter, current_parameters, parameters};
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Measure;
use curva_document::levels::Levels;
use curva_document::opo::OpoObject;
use curva_document::opo::PATH;
use curva_document::quantities::members::own_member_volume_m3;
use curva_document::units::{Unit, format_volume};
use serde_json::Value;
use serde_json::json;
use std::ops::RangeInclusive;

/// The thickness limits OPO's wall type gives a layer, in metres.
const LAYER_THICKNESS: RangeInclusive<f64> = 0.001..=2.0;

/// The number of panels of the window type, when a window keeps none of its own.
const TYPE_PANELS: u64 = 2;

/// Stores a setting, or takes it away when it is the type's own, so an object keeps only the
/// values that differ from its type (spec §9, decision 3).
/// The member sizes the IFC export reads from the values: they are kept even at the type's default,
/// so the file never depends on a default the values do not hold.
const KEPT_SIZES: [&str; 6] = [
    "width",
    "depth",
    "diameter",
    "wall_thickness",
    "web_thickness",
    "flange_thickness",
];

fn store(values: &mut serde_json::Map<String, Value>, name: &str, value: Value, default: &Value) {
    if value == *default && !KEPT_SIZES.contains(&name) {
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
        if member_profile::is_member(opo) {
            self.member_volume_row(ui, id, opo);
            self.member_ends(ui, id, opo);
        }
        let declared = declared(opo);
        let drawn = self.library_rows(ui, id, opo, &declared);
        let mut group = String::new();
        for parameter in by_group(declared.clone()) {
            if drawn.contains(&parameter.name) {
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
        if parameter.name == "profile_kind" && member_profile::is_member(opo) {
            self.member_profile_row(ui, id, opo, parameter);
            return;
        }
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

    /// A column's or beam's volume, when it stands on a profile the designer drew: its profile's
    /// area times its path's length, read-only. Nothing for a library profile.
    /// A member's plan switch, and at each end its cut (none, square, vertical or by angle) and its
    /// joint with the partner beam, which can be taken off here.
    fn member_ends(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let mut shown = curva_architecture::members::show_in_plan(&opo.values);
        let plan_label = self.text.render(&Message::new("ui.properties.showinplan"));
        if ui.checkbox(&mut shown, plan_label).changed() {
            self.doc.edit_opo(id, |object| {
                object.values.insert("show_in_plan".into(), json!(shown));
            });
        }
        // Cuts and joints are for beams only: BeamCut and JoinBeams refuse a column.
        if opo.opo_type == curva_document::opo::COLUMN_TYPE {
            return;
        }
        let path: [curva_kernel::Point; 2] = match opo.inputs.get(PATH).map(Vec::as_slice) {
            Some([a, b]) => [*a, *b],
            _ => return,
        };
        let words = ["none", "square", "vertical", "angle"];
        let mut removal = None;
        for end in 0..2 {
            let cut = if end == 0 { "start_cut" } else { "end_cut" };
            let end_label = self.text.render(&Message::new(if end == 0 {
                "ui.properties.end.start"
            } else {
                "ui.properties.end.end"
            }));
            let current = if opo.values.contains_key(cut) {
                opo.values
                    .get(&format!("{cut}_kind"))
                    .and_then(Value::as_str)
                    .unwrap_or("none")
            } else {
                "none"
            };
            let current_index = words.iter().position(|word| *word == current);
            let mut chosen = current_index;
            let mut degrees = opo
                .values
                .get(&format!("{cut}_angle"))
                .and_then(Value::as_f64)
                .unwrap_or(45.0);
            let mut angle_changed = false;
            ui.horizontal(|ui| {
                ui.label(end_label);
                ui_kit::dropdown(ui, ("opo-member-cut", id, end), current.to_owned(), |ui| {
                    for (index, word) in words.iter().enumerate() {
                        ui_kit::pick(ui, &mut chosen, Some(index), *word);
                    }
                });
                if current == "angle" {
                    angle_changed = ui
                        .add(
                            egui::DragValue::new(&mut degrees)
                                .range(-89.0..=89.0)
                                .suffix("°"),
                        )
                        .changed();
                }
            });
            if chosen != current_index
                && let Some(word) = chosen.and_then(|index| words.get(index)).copied()
            {
                let kind = match word {
                    "square" => Some(curva_architecture::member_cuts::EndCut::Square),
                    "vertical" => Some(curva_architecture::member_cuts::EndCut::Vertical),
                    "angle" => Some(curva_architecture::member_cuts::EndCut::Angle(degrees)),
                    _ => None,
                };
                self.doc.edit_opo(id, |object| match kind {
                    Some(kind) => {
                        curva_architecture::member_cuts::set_end_cut(
                            &mut object.values,
                            &path,
                            end,
                            kind,
                        );
                    }
                    None => curva_architecture::member_cuts::clear_end_cut(&mut object.values, end),
                });
            }
            if angle_changed {
                self.doc.edit_opo(id, |object| {
                    curva_architecture::member_cuts::set_end_cut(
                        &mut object.values,
                        &path,
                        end,
                        curva_architecture::member_cuts::EndCut::Angle(degrees),
                    );
                });
            }
            if let Some(record) = curva_architecture::member_cuts::joints_of(&opo.values)[end] {
                let kind = match record.kind {
                    curva_architecture::member_cuts::Joint::Mitre => "mitre",
                    curva_architecture::member_cuts::Joint::Butt => "butt",
                };
                // The partner by its name; an unnamed one by its kind, never by its id.
                let partner = self.doc.state().objects.iter().find(|o| o.id == record.with);
                let partner_label = partner
                    .map(|o| o.name.clone())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| {
                        let column = self
                            .doc
                            .opo_object(record.with)
                            .is_some_and(|p| p.opo_type == curva_document::opo::COLUMN_TYPE);
                        if column { "an unnamed column" } else { "an unnamed beam" }.to_owned()
                    });
                let joint = self.text.render(&Message::with(
                    "ui.properties.joint",
                    vec![partner_label, kind.to_owned()],
                ));
                let remove = self.text.render(&Message::new("ui.properties.joint.remove"));
                ui.horizontal(|ui| {
                    // The partner's name is a link: clicking it selects the partner.
                    if ui.link(joint).clicked() {
                        self.doc.select(&[record.with]);
                    }
                    if ui.button(remove).clicked() {
                        removal = Some((end, record));
                    }
                });
            }
        }
        if let Some((end, record)) = removal {
            self.remove_joint(id, end, record);
        }
    }

    /// Takes a joint off both its ends: this beam's, and the partner's, which names this beam.
    fn remove_joint(
        &mut self,
        id: u64,
        end: usize,
        record: curva_architecture::member_cuts::JointRecord,
    ) {
        let partner_end = self.doc.opo_object(record.with).and_then(|partner| {
            curva_architecture::member_cuts::joints_of(&partner.values)
                .iter()
                .position(|joint| joint.is_some_and(|joint| joint.with == id))
        });
        let ids = [id, record.with];
        self.doc.edit_opos(&ids, |object_id, object| {
            if object_id == id {
                curva_architecture::member_cuts::clear_joint(&mut object.values, end);
            } else if let Some(partner_end) = partner_end {
                curva_architecture::member_cuts::clear_joint(&mut object.values, partner_end);
            }
        });
    }

    fn member_volume_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let Some(profile) = opo.own_profile.and_then(|id| self.doc.own_profile(id)) else {
            return;
        };
        let Some(path) = opo.inputs.get(PATH) else {
            return;
        };
        let millimetres = self.doc.state().unit.millimetres();
        // The volume in cubic metres, shown in metres whatever the model's unit.
        let volume = curva_document::quantities::members::built_volume_m3(&self.doc, id, millimetres)
            .unwrap_or_else(|| own_member_volume_m3(profile, path, millimetres));
        let shown = format_volume(volume, Unit::Metres);
        let line = self
            .text
            .render(&Message::with("ui.properties.volume", vec![shown]));
        ui.label(line);
    }

    /// A column's or beam's profile: the library's profiles and the document's own, in one list.
    fn member_profile_row(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        opo: &OpoObject,
        parameter: &Parameter,
    ) {
        let shown = member_profile::shown(&self.doc, opo);
        let choices = member_profile::choices(&self.doc);
        // The entry the object uses: by its own profile id, else the library name. Picks are by list
        // position, so a document profile named like a library one is its own choice.
        let current = choices.iter().position(|(name, own)| match opo.own_profile {
            Some(profile) => *own == Some(profile),
            None => own.is_none() && *name == shown,
        });
        let mut chosen = current;
        ui.horizontal(|ui| {
            ui.label(&parameter.label);
            ui_kit::dropdown(ui, ("opo-member-profile", id), shown.clone(), |ui| {
                for (index, (name, _)) in choices.iter().enumerate() {
                    ui_kit::pick(ui, &mut chosen, Some(index), name);
                }
            });
        });
        if chosen != current
            && let Some(choice) = chosen.and_then(|index| choices.get(index))
        {
            member_profile::choose(&mut self.doc, id, choice);
        }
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

impl Curva {
    /// The rows several selected objects share: the level, and each setting they all hold. A
    /// number is typed for the whole selection in the model's units, as one row of the single
    /// object's panel is, and a text setting is typed the same way. A setting the objects differ
    /// in shows "varies" until it is typed. Each typed change is one undo step.
    pub(crate) fn multi_rows(&mut self, ui: &mut egui::Ui, ids: &[u64]) {
        let (placed, rows, declared_here) = {
            let objects: Vec<&OpoObject> = ids
                .iter()
                .filter_map(|id| self.doc.opo_object(*id))
                .collect();
            let declared_here = objects.first().map(|o| declared(o)).unwrap_or_default();
            let placed = curva_document::multi_edit::placement(&self.doc, ids);
            (
                placed,
                curva_document::multi_edit::shared_values(&objects),
                declared_here,
            )
        };
        if let Some(level) = &placed.level {
            let text = match level {
                curva_document::multi_edit::Shared::Same(Some(_)) => {
                    self.text.render(&Message::new("ui.multi.one_level"))
                }
                curva_document::multi_edit::Shared::Same(None) => {
                    self.text.render(&Message::new("ui.multi.no_level"))
                }
                curva_document::multi_edit::Shared::Varies => {
                    self.text.render(&Message::new("ui.width.varies"))
                }
            };
            let label = self.text.render(&Message::new("ui.multi.level"));
            ui.label(format!("{label}: {text}"));
        }
        for (key, value) in rows {
            let parameter = declared_here.iter().find(|p| p.name == key);
            let label = parameter.map_or_else(|| key.clone(), |p| p.label.clone());
            let kind = parameter.map(|p| p.kind.clone());
            let shown = match &value {
                curva_document::multi_edit::Shared::Same(v) => v.clone(),
                curva_document::multi_edit::Shared::Varies => serde_json::Value::Null,
            };
            let varies = self.text.render(&Message::new("ui.width.varies"));
            ui.horizontal(|ui| {
                ui.label(&label);
                match kind.as_deref() {
                    Some(kind @ ("length" | "number" | "angle")) => {
                        let measure = Measure::of(kind, self.doc.state().unit);
                        let key_id = ui.make_persistent_id(("multi-number", &key));
                        if let Some(number) = measure.edit(
                            ui,
                            key_id,
                            shown.as_f64().unwrap_or(0.0),
                            &(-1e9..=1e9),
                            0.01,
                        ) {
                            self.doc
                                .set_many_value(ids, &key, &serde_json::json!(number));
                        }
                    }
                    _ => {
                        let mut text = match &shown {
                            serde_json::Value::Null => String::new(),
                            other => other
                                .as_str()
                                .map_or_else(|| other.to_string(), str::to_owned),
                        };
                        let before = text.clone();
                        if kind.is_none() {
                            ui.label(self.text.render(&Message::new("ui.multi.no_kind")));
                        }
                        let response = ui
                            .add(egui::TextEdit::singleline(&mut text).hint_text(varies.as_str()));
                        if response.lost_focus() && text != before && !text.trim().is_empty() {
                            // The typed text is converted by the setting's kind; a key with no
                            // known kind, or text that does not fit it, changes nothing.
                            if let Some(k) = kind.as_deref()
                                && let Ok(value) = curva_document::multi_edit::stored_value(
                                    k,
                                    text.trim(),
                                    self.doc.state().unit,
                                )
                            {
                                self.doc.set_many_value(ids, &key, &value);
                            }
                        }
                    }
                }
            });
        }
    }
}
