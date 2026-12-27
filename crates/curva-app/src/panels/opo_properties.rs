//! A wall's or door's settings in the Properties panel (spec `docs/specs/opo-walls-and-doors.md`
//! §4): OPO's parameters, grouped as OPO groups them, and a door's hinge and swing sides. A change
//! rebuilds the object at once and is one undo step; a dragged number is one step when let go.

use super::{member_profile, member_rows};
use crate::panels::setting_units::MeasureField;
use crate::*;
use curva_architecture::doors::is_opening;
use curva_architecture::library_inputs::{self, Group};
use curva_architecture::library_versions::{self, VERSION_KEY};
use curva_architecture::settings::{Parameter, current_parameters, parameters};
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Measure;
use curva_document::levels::Levels;
use curva_document::opo::OpoObject;
use serde_json::Value;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;

/// The thickness limits OPO's wall type gives a layer, in metres.
const LAYER_THICKNESS: RangeInclusive<f64> = 0.001..=2.0;

/// The number of panels of the window type, when a window keeps none of its own.
const TYPE_PANELS: u64 = 2;

/// Stores a setting, or takes it away when it is the type's own, so an object keeps only the
/// values that differ from its type (spec §9, decision 3). The member sizes of
/// [`member_rows::KEPT_SIZES`] are kept even at the type's default.
fn store(values: &mut serde_json::Map<String, Value>, name: &str, value: Value, default: &Value) {
    if value == *default && !member_rows::KEPT_SIZES.contains(&name) {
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

/// Whether a group describes an object to other software; those are listed after the ones that
/// shape it.
fn describes(group: &str) -> bool {
    group == "Data" || group.starts_with("IFC")
}

/// A name of OPO's as words: `concrete_block` is "Concrete block".
fn plain(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => words,
    }
}

/// The parameters with each group's together, groups and parameters otherwise in OPO's order.
fn by_group(mut parameters: Vec<Parameter>) -> Vec<Parameter> {
    let groups: Vec<String> = parameters.iter().map(|p| p.group.clone()).collect();
    parameters.sort_by_key(|p| {
        let place = groups.iter().position(|g| *g == p.group);
        (describes(&p.group), place)
    });
    parameters
}

/// Whether an object is built with the newest version of its library object.
fn is_current(opo: &OpoObject) -> bool {
    opo.values.get(VERSION_KEY).and_then(Value::as_str) == Some(library_versions::CURRENT)
}

/// The parameters an object declares: the newest version's for an object built with it, the
/// bundled (older) version's for any other.
fn declared(opo: &OpoObject) -> Vec<Parameter> {
    if curva_architecture::slabs::is_newer(&opo.values) {
        return curva_architecture::settings::newer_slab_parameters();
    }
    if is_current(opo) {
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

/// Which of the settings to show: the ones that shape the object come before its layer and
/// colour, the ones that only describe it after.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Part {
    Shapes,
    Describes,
}

/// An object's type, and the version of its library object: each version has settings of its own.
fn kind_of(opo: &OpoObject) -> (String, String) {
    let version = opo.values.get(VERSION_KEY).and_then(Value::as_str);
    (opo.opo_type.clone(), version.unwrap_or_default().to_owned())
}

/// A setting's own value in each type and version of the objects chosen.
type Defaults = HashMap<(String, String), Value>;

/// What the objects chosen have in common: which they are, and their settings.
struct Chosen {
    ids: Vec<u64>,
    objects: Vec<OpoObject>,
}

impl Chosen {
    /// The OPO objects among `ids`, or `None` when none of them is one.
    fn of(doc: &Document, ids: &[u64]) -> Option<Self> {
        let wanted: HashSet<u64> = ids.iter().copied().collect();
        let mut chosen = Self {
            ids: Vec::new(),
            objects: Vec::new(),
        };
        for object in doc
            .state()
            .objects
            .iter()
            .filter(|o| wanted.contains(&o.id))
        {
            // Of a mixed selection, the OPO objects are the ones whose settings show; the others
            // (lines, solids and the rest) have none here, and are left out of the edits.
            let Shape::Opo(opo) = &object.shape else {
                continue;
            };
            chosen.ids.push(object.id);
            chosen.objects.push(opo.clone());
        }
        (!chosen.objects.is_empty()).then_some(chosen)
    }

    /// The settings every one of them has, with the defaults of each type and version.
    fn parameters(&self) -> Vec<(Parameter, Defaults)> {
        let mut kinds: HashMap<(String, String), Vec<Parameter>> = HashMap::new();
        for object in &self.objects {
            kinds
                .entry(kind_of(object))
                .or_insert_with(|| declared(object));
        }
        let first = by_group(kinds[&kind_of(&self.objects[0])].clone());
        first
            .into_iter()
            .filter_map(|parameter| {
                let mut defaults = Defaults::new();
                for (of, parameters) in &kinds {
                    let same = parameters.iter().find(|p| {
                        p.name == parameter.name
                            && p.kind == parameter.kind
                            && p.options == parameter.options
                    })?;
                    defaults.insert(of.clone(), same.default.clone());
                }
                Some((parameter, defaults))
            })
            .collect()
    }

    /// What `of` gives for all of them, if it is the same.
    fn same<T: PartialEq>(&self, of: impl Fn(&OpoObject) -> T) -> Option<T> {
        let mut values = self.objects.iter().map(of);
        let first = values.next()?;
        values.all(|value| value == first).then_some(first)
    }

    fn all(&self, is: impl Fn(&OpoObject) -> bool) -> bool {
        self.objects.iter().all(is)
    }

    fn any(&self, is: impl Fn(&OpoObject) -> bool) -> bool {
        self.objects.iter().any(is)
    }
}

/// The library inputs doors or windows share, in their groups, each with the object's other
/// settings of the same group after them, so no group shows twice. None for a type with no
/// library inputs.
fn library_groups<'a>(
    chosen: &Chosen,
    settings: &'a [(Parameter, Defaults)],
) -> Vec<(Group, Vec<&'a (Parameter, Defaults)>)> {
    let names: Vec<&str> = settings.iter().map(|(p, _)| p.name.as_str()).collect();
    let inputs = library_inputs::shown(&chosen.objects[0].opo_type, &names);
    let is_input = |name: &str| inputs.iter().any(|input| input.name == name);
    let groups = [
        Group::Shape,
        Group::Frame,
        Group::Glass,
        Group::Drawing,
        Group::More,
    ];
    let with_rows = groups.into_iter().map(|group| {
        let of_library = inputs.iter().filter(|input| input.group == group);
        let mut rows: Vec<&(Parameter, Defaults)> = of_library
            .filter_map(|input| settings.iter().find(|(p, _)| p.name == input.name))
            .collect();
        if !rows.is_empty() {
            let title = group_title(group);
            let others = settings.iter();
            rows.extend(others.filter(|(p, _)| p.group == title && !is_input(&p.name)));
            rows.retain(|(p, _)| !chosen.any(|o| beyond_the_panels(o, p)));
        }
        (group, rows)
    });
    with_rows.filter(|(_, rows)| !rows.is_empty()).collect()
}

impl Curva {
    /// The settings the objects `ids` share, in OPO's groups, `part` of them, with the hinge and
    /// swing of doors after the ones that shape them; nothing unless all of them are OPO's.
    pub(crate) fn opo_properties(&mut self, ui: &mut egui::Ui, ids: &[u64], part: Part) {
        let Some(chosen) = Chosen::of(&self.doc, ids) else {
            return;
        };
        let shapes = part == Part::Shapes;
        if shapes && chosen.all(|o| o.opo_type == WALL_TYPE) {
            self.wall_length_row(ui, &chosen.ids);
        }
        if shapes && chosen.all(|o| o.opo_type == WALL_TYPE || o.opo_type == SLAB_TYPE) {
            self.wall_level(ui, &chosen);
        }
        let settings = chosen.parameters();
        let library = library_groups(&chosen, &settings);
        let grouped = |name: &str| {
            let mut rows = library.iter().flat_map(|(_, rows)| rows);
            rows.any(|(p, _)| p.name == name)
        };
        if shapes {
            self.library_groups(ui, &chosen, &library, false);
        }
        let mut group = String::new();
        for (parameter, defaults) in &settings {
            if grouped(&parameter.name) || describes(&parameter.group) == shapes {
                continue;
            }
            let levels = &self.doc.state().levels;
            if chosen.any(|o| set_by_level(levels, o, &parameter.name)) {
                continue;
            }
            if parameter.group != group {
                group.clone_from(&parameter.group);
                ui_kit::field_group(ui, &group);
            }
            if chosen.any(|o| beyond_the_panels(o, parameter)) {
                continue;
            }
            self.opo_setting(ui, &chosen, parameter, defaults);
        }
        if shapes {
            self.library_groups(ui, &chosen, &library, true);
        }
        if shapes && chosen.all(member_profile::is_member) {
            self.member_rows(ui, &chosen.ids, &chosen.objects);
        }
        if shapes
            && let [id] = chosen.ids.as_slice()
            && chosen.all(|o| o.opo_type == WALL_TYPE)
            && let Some(m3) = member_rows::wall_net_m3(&self.doc, *id)
        {
            let shown = member_rows::volume_text(&self.doc, m3);
            let line = self
                .text
                .render(&Message::with("ui.properties.volume", vec![shown]));
            ui.label(line);
        }
        if shapes && chosen.all(|o| is_opening(&o.opo_type) && o.host.is_some()) {
            let of = if chosen.all(|o| o.opo_type == WINDOW_TYPE) {
                "ui.opo.window_sides"
            } else {
                "ui.opo.door_sides"
            };
            let say = self.text.render(&Message::new(of));
            ui_kit::field_group(ui, &say);
            self.door_sides(ui, &chosen);
        }
        if shapes {
            let say = self.text.render(&Message::new("ui.properties.appearance"));
            ui_kit::field_group(ui, &say);
        }
    }

    /// The library groups of doors or windows, `folded` ones or the open one. A folded one shows
    /// only its name and how many rows it holds until it is clicked.
    fn library_groups(
        &mut self,
        ui: &mut egui::Ui,
        chosen: &Chosen,
        groups: &[(Group, Vec<&(Parameter, Defaults)>)],
        folded: bool,
    ) {
        for (group, rows) in groups.iter().filter(|(g, _)| g.folded() == folded) {
            let title = group_title(*group);
            if folded {
                // Kept for the type, so it stays open from one door to the next.
                let key = egui::Id::unique(("library-group", &chosen.objects[0].opo_type, title));
                let open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
                let words = self.text.render(&if open {
                    Message::new("ui.style.less")
                } else {
                    Message::with("ui.style.more", vec![rows.len().to_string()])
                });
                if ui_kit::field_group_with_more(ui, title, &words) {
                    ui.data_mut(|d| d.insert_temp(key, !open));
                }
                if !open {
                    continue;
                }
            } else {
                ui_kit::field_group(ui, title);
            }
            for (parameter, defaults) in rows {
                self.opo_setting(ui, chosen, parameter, defaults);
            }
        }
    }

    /// The level walls or slabs are on, and whether walls reach the one above; nothing in a model
    /// with no levels.
    fn wall_level(&mut self, ui: &mut egui::Ui, walls: &Chosen) {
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
        let was = walls.same(|wall| wall.level.map(|l| l.id));
        let mut chosen = was;
        let shown = match was {
            None => self.varies(),
            Some(level) => names
                .iter()
                .find(|(id, _)| Some(*id) == level)
                .map_or_else(|| none.clone(), |(_, name)| name.clone()),
        };
        let label = self.text.render(&Message::new("ui.levels.level"));
        ui_kit::field_row(ui, &label, |ui| {
            ui_kit::dropdown(ui, "opo level", shown, |ui| {
                ui_kit::pick(ui, &mut chosen, Some(None), &none);
                for (level, name) in &names {
                    ui_kit::pick(ui, &mut chosen, Some(Some(*level)), name);
                }
            });
        });
        if chosen != was {
            let level = chosen.flatten();
            self.as_one_step(|doc| {
                for id in &walls.ids {
                    doc.put_on_level(*id, level);
                }
            });
        } else if walls.all(|o| o.opo_type == WALL_TYPE && o.level.is_some()) {
            let reaches = walls.same(|o| o.level.is_some_and(|l| l.reaches_above));
            if let Some(reaches) = self.shared_switch(ui, "ui.levels.reaches_above", reaches) {
                self.edit_each(&walls.ids, |wall| {
                    if let Some(level) = &mut wall.level {
                        level.reaches_above = reaches;
                    }
                });
            }
        }
    }

    /// A straight wall's length, in metres: one row for one wall or several (shown as Varies when
    /// they differ). Typing sets it for each: the end at the far side moves along the wall and the
    /// start stays, and joined walls follow. Locked and hidden walls are left as they are and
    /// counted in a note under the row.
    fn wall_length_row(&mut self, ui: &mut egui::Ui, ids: &[u64]) {
        let lengths: Vec<f64> = ids
            .iter()
            .filter_map(|id| wall_metres(&self.doc, *id))
            .collect();
        let shared = lengths
            .first()
            .copied()
            .filter(|first| lengths.iter().all(|length| (length - first).abs() < 1e-9));
        let measure = curva_document::Measure::of("length", self.doc.state().unit);
        let key = ui.scope_id().with(("opo wall length", ids));
        let varies = self.varies();
        let label = self.text.render(&Message::new("ui.properties.length"));
        let typed = ui_kit::field_row(ui, &label, |ui| {
            measure.edit(ui, key, shared, varies, &(0.0..=1e6), 0.01)
        });
        // A bent wall (more than two ends) has no single length to set: it is left as it is.
        let movable: Vec<u64> = self
            .doc
            .movable_of(ids)
            .into_iter()
            .filter(|id| crate::wall_edit::corners(&self.doc, *id).len() == 2)
            .collect();
        let left = ids.len() - movable.len();
        if left > 0 {
            let note = self.text.render(&Message::with(
                "ui.properties.left_alone",
                vec![left.to_string()],
            ));
            ui.weak(note);
        }
        if let Some(metres) = typed
            && shared != Some(metres)
        {
            self.as_one_step(|doc| {
                for id in &movable {
                    crate::size_dimensions::set_wall_length(doc, *id, metres * 1000.0, 0);
                }
            });
        }
    }

    /// The same change to each of `ids`, as one undo step. A user's edit: a locked or hidden
    /// object is left as it is, as it is for every other edit from Properties (before, the
    /// change reached locked and hidden objects too).
    fn edit_each(&mut self, ids: &[u64], edit: impl Fn(&mut OpoObject)) {
        self.as_one_step(|doc| {
            doc.edit_opos_by_user(ids, &edit);
        });
    }

    /// A row that is on or off for all of them, or varies; clicking one that varies turns it on
    /// for all. Returns what it was turned to.
    fn shared_switch(
        &self,
        ui: &mut egui::Ui,
        key: &'static str,
        on: Option<bool>,
    ) -> Option<bool> {
        let name = self.text.render(&Message::new(key));
        self.switch_of(ui, &name, on)
    }

    pub(crate) fn switch_of(
        &self,
        ui: &mut egui::Ui,
        name: &str,
        on: Option<bool>,
    ) -> Option<bool> {
        let Some(mut on) = on else {
            let clicked = ui_kit::asking_row(ui, name, &self.varies()).clicked();
            return clicked.then_some(true);
        };
        self.switch_row(ui, name, &mut on).then_some(on)
    }

    /// One setting: its name and the control for its kind. Kinds the panel cannot edit yet
    /// (property sets, materials, colours, components) show as a dash.
    fn opo_setting(
        &mut self,
        ui: &mut egui::Ui,
        chosen: &Chosen,
        parameter: &Parameter,
        defaults: &Defaults,
    ) {
        if parameter.name == "profile_kind" && chosen.all(member_profile::is_member) {
            self.member_profile_row(ui, &chosen.ids, &chosen.objects, parameter);
            return;
        }
        let current = chosen.same(|opo| {
            let own = opo.values.get(&parameter.name);
            let value = own.or_else(|| defaults.get(&kind_of(opo)));
            value.cloned().unwrap_or(Value::Null)
        });
        let value = match parameter.kind.as_str() {
            "integer" | "length" | "number" | "angle" => {
                self.number_setting(ui, &chosen.ids, parameter, current.as_ref())
            }
            "boolean" => {
                let on = current.as_ref().map(|v| v.as_bool().unwrap_or(false));
                self.switch_of(ui, &parameter.label, on).map(Value::Bool)
            }
            "choice" => self.choice_setting(ui, parameter, current.as_ref()),
            "text" => {
                let shown = current.as_ref().map_or_else(|| self.varies(), text_of);
                let key = ui
                    .scope_id()
                    .with(("opo text", &chosen.ids, &parameter.name));
                ui_kit::field_row(ui, &parameter.label, |ui| {
                    ui_kit::typed_value(ui, key, &shown)
                })
                .map(Value::String)
            }
            "layers" => match &current {
                Some(current) => self.layer_thicknesses(ui, &chosen.ids, &parameter.name, current),
                None => {
                    ui_kit::fact_row(ui, &parameter.label, &self.varies());
                    None
                }
            },
            _ => {
                ui_kit::fact_row(ui, &parameter.label, "—");
                None
            }
        };
        if let Some(value) = value.filter(|value| Some(value) != current.as_ref()) {
            let name = &parameter.name;
            // A library input changed on an object saved before versions moves it to the newest
            // version, keeping the meaning it was drawn with.
            self.edit_each(&chosen.ids, |object| {
                let library = library_inputs::of(&object.opo_type);
                if library.iter().any(|input| input.name == name) {
                    library_versions::switch_to_current(&object.opo_type, &mut object.values);
                }
                let own = declared(object).into_iter().find(|p| p.name == *name);
                let default = own.map_or(Value::Null, |p| p.default);
                store(&mut object.values, name, value.clone(), &default);
            });
        }
    }

    /// A number, a length in the model's unit.
    fn number_setting(
        &self,
        ui: &mut egui::Ui,
        ids: &[u64],
        parameter: &Parameter,
        current: Option<&Value>,
    ) -> Option<Value> {
        let key = ui.scope_id().with(("opo number", ids, &parameter.name));
        let kept = current.map(|value| value.as_f64().unwrap_or(0.0));
        let varies = self.varies();
        if parameter.kind == "integer" {
            let range = whole_range(&parameter.name);
            let number = ui_kit::field_row(ui, &parameter.label, |ui| {
                let start = kept.unwrap_or(f64::INFINITY);
                committed_drag(ui, key, start, |number| {
                    let field = ui_kit::number_or(number, kept.is_some(), varies).range(range);
                    if kept.is_some() {
                        field.speed(0.02).fixed_decimals(0)
                    } else {
                        field
                    }
                })
            })?;
            return Some(serde_json::json!(number.round() as i64));
        }
        let measure = Measure::of(&parameter.kind, self.doc.state().unit);
        let number = ui_kit::field_row(ui, &parameter.label, |ui| {
            measure.edit(ui, key, kept, varies, &(-1e9..=1e9), 0.01)
        })?;
        Some(serde_json::json!(number))
    }

    /// One of the setting's options.
    fn choice_setting(
        &self,
        ui: &mut egui::Ui,
        parameter: &Parameter,
        current: Option<&Value>,
    ) -> Option<Value> {
        let was = current.map(text_of);
        let mut chosen = was.clone();
        let shown = was.as_deref().map_or_else(|| self.varies(), plain);
        ui_kit::field_row(ui, &parameter.label, |ui| {
            ui_kit::dropdown(ui, ("opo choice", &parameter.name), shown, |ui| {
                for option in &parameter.options {
                    ui_kit::pick(ui, &mut chosen, Some(option.clone()), plain(option));
                }
            });
        });
        if chosen == was {
            return None;
        }
        chosen.map(Value::String)
    }

    /// A wall's layers, each with its thickness. Returns the whole list when one of the
    /// thicknesses is committed; the layers themselves are not added or removed here.
    fn layer_thicknesses(
        &self,
        ui: &mut egui::Ui,
        ids: &[u64],
        name: &str,
        current: &Value,
    ) -> Option<Value> {
        let mut layers = current.as_array().cloned().unwrap_or_default();
        let mut changed = false;
        let measure = Measure::length(self.doc.state().unit);
        for (index, layer) in layers.iter_mut().enumerate() {
            let material = layer.get("material").map(text_of).unwrap_or_default();
            let kept = layer.get("thickness").and_then(Value::as_f64);
            let kept = Some(kept.unwrap_or(0.0));
            let key = ui.scope_id().with(("opo layer", ids, name, index));
            let typed = ui
                .push_id(index, |ui| {
                    ui_kit::field_row(ui, &plain(&material), |ui| {
                        measure.edit(ui, key, kept, String::new(), &LAYER_THICKNESS, 0.001)
                    })
                })
                .inner;
            if let Some(thickness) = typed {
                layer["thickness"] = serde_json::json!(thickness);
                changed = true;
            }
        }
        changed.then_some(Value::Array(layers))
    }

    /// The hinge side and swing side of doors, as Curva keeps them until OPO does (spec
    /// decision 4).
    fn door_sides(&mut self, ui: &mut egui::Ui, doors: &Chosen) {
        let hinge = doors.same(|o| o.host.is_some_and(|h| h.hinge_flipped));
        let swing = doors.same(|o| o.host.is_some_and(|h| h.swing_flipped));
        let hinge = self.shared_switch(ui, "ui.opo.hinge_right", hinge);
        let swing = self.shared_switch(ui, "ui.opo.swing_flipped", swing);
        if hinge.is_some() || swing.is_some() {
            self.edit_each(&doors.ids, |object| {
                if let Some(host) = object.host.as_mut() {
                    host.hinge_flipped = hinge.unwrap_or(host.hinge_flipped);
                    host.swing_flipped = swing.unwrap_or(host.swing_flipped);
                }
            });
        }
    }
}

/// A setting that is words.
/// A straight wall's length in metres, from its two ends; None for a wall with no two ends.
fn wall_metres(doc: &Document, id: u64) -> Option<f64> {
    let ends = crate::wall_edit::corners(doc, id);
    let [a, b] = ends.as_slice() else {
        return None;
    };
    let model = (b[0] - a[0]).hypot(b[1] - a[1]);
    Some(model * doc.state().unit.millimetres() / 1000.0)
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// Sets a wall's base offset in millimetres, stored in metres as the command stores it. One step.
pub(crate) fn set_wall_base_offset(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() {
        return false;
    }
    doc.change_opo_by_user(id, |wall| {
        wall.values
            .insert("base_offset".to_owned(), json!(mm / 1000.0));
    });
    true
}

#[cfg(test)]
mod tests {
    use super::{Chosen, Group, Parameter, library_groups, plain, set_by_level};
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

    #[test]
    fn a_door_shows_each_library_group_once_with_every_setting_of_it() {
        let door = OpoObject::new(curva_architecture::doors::DOOR_TYPE);
        let chosen = Chosen {
            ids: vec![1],
            objects: vec![door],
        };
        let settings = chosen.parameters();
        let groups = library_groups(&chosen, &settings);
        let (_, frame) = groups.iter().find(|(g, _)| *g == Group::Frame).unwrap();
        assert!(frame.iter().any(|(p, _)| p.name == "frame_type"));
        let left_out = |p: &Parameter| !frame.iter().any(|(q, _)| q.name == p.name);
        assert!(
            !settings
                .iter()
                .any(|(p, _)| p.group == "Frame" && left_out(p))
        );
        // A wall has no library inputs, so its settings stay in one list.
        let wall = Chosen {
            ids: vec![2],
            objects: vec![OpoObject::new("IfcWall")],
        };
        assert!(library_groups(&wall, &wall.parameters()).is_empty());
    }

    #[test]
    fn opos_names_read_as_words() {
        assert_eq!(plain("concrete_block"), "Concrete block");
        assert_eq!(plain("STANDARD"), "STANDARD");
        assert_eq!(plain(""), "");
    }
}
