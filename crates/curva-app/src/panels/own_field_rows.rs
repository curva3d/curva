//! The own fields group in Properties (note 32): the fields the selected objects have, each shown
//! by its kind under its category. A value set here goes on every selected object as one undo
//! step. With one object, a style's value shows as inherited, with a button that takes the
//! object's own value away so the style's shows again. Several objects with different values show
//! "Mixed". Lengths show and take the document's unit.

use crate::*;
use curva_document::Shape;
use curva_document::own_fields::{FieldDef, GENERAL, Kind, key, style_of, value_text};
use curva_document::units::{format_area, format_length, parse_area, parse_length};
use serde_json::{Map, Value};

/// What one selected object holds for the fields: its own values and its style's.
struct Held {
    own: Map<String, Value>,
    style: Map<String, Value>,
}

/// The category a field is shown under.
fn category_of(def: &FieldDef) -> String {
    if def.category.is_empty() {
        GENERAL.to_owned()
    } else {
        def.category.clone()
    }
}

impl Curva {
    /// The own fields group for the selection, when every selected object is an OPO object that
    /// has some field. Edits go to every selected object.
    pub(crate) fn own_fields_group(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let mut held = Vec::new();
        let mut types = Vec::new();
        for &id in selection {
            let Some(Shape::Opo(opo)) = self
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .map(|o| &o.shape)
            else {
                return;
            };
            let style = style_of(&self.doc.state().object_styles, opo)
                .map(|s| s.values.clone())
                .unwrap_or_default();
            held.push(Held {
                own: opo.values.clone(),
                style,
            });
            types.push(opo.opo_type.clone());
        }
        let defs: Vec<FieldDef> = self
            .doc
            .own_fields()
            .into_iter()
            .filter(|d| types.iter().all(|t| d.applies_to(t)))
            .collect();
        if defs.is_empty() {
            return;
        }
        let mut categories: Vec<String> = Vec::new();
        for def in &defs {
            if !categories.contains(&category_of(def)) {
                categories.push(category_of(def));
            }
        }
        let heading = self.text.render(&Message::new("ui.own_field.group"));
        ui_kit::section(ui, heading);
        for category in categories {
            ui.label(category.clone());
            for def in defs.iter().filter(|d| category_of(d) == category) {
                if let Some(why) = self.own_field_row(ui, selection, &held, def) {
                    ui.label(why);
                }
            }
        }
    }

    /// One field's row. Returns why a change was refused, if it was.
    fn own_field_row(
        &mut self,
        ui: &mut egui::Ui,
        selection: &[u64],
        held: &[Held],
        def: &FieldDef,
    ) -> Option<String> {
        let k = key(def.id);
        let own: Vec<Option<String>> = held
            .iter()
            .map(|h| h.own.get(&k).and_then(value_text))
            .collect();
        let all_same = own.iter().all(|v| *v == own[0]);
        let shared = if all_same { own[0].clone() } else { None };
        let mixed = !all_same;
        let picked = ui
            .horizontal(|ui| {
                ui.label(def.name.clone());
                self.own_field_input(ui, def, shared.clone(), mixed)
            })
            .inner;
        let mut refused = None;
        if let Some(value) = picked
            && let Err(why) = self
                .doc
                .set_object_fields(selection, &def.name, value.as_deref())
        {
            refused = Some(why);
        }
        if let [only] = selection {
            refused = refused.or(self.inherited_line(ui, *only, held, def, shared.as_deref()));
        }
        refused
    }

    /// The input for a field's kind. Returns the new value (`None` for cleared) when the user
    /// changed it.
    fn own_field_input(
        &self,
        ui: &mut egui::Ui,
        def: &FieldDef,
        shared: Option<String>,
        mixed: bool,
    ) -> Option<Option<String>> {
        let mixed_word = self.text.render(&Message::new("ui.own_field.mixed"));
        match &def.kind {
            Kind::YesNo => {
                let mut on = shared.as_deref() == Some("yes");
                if ui_kit::toggle(ui, &mut on, "").changed() {
                    return Some(Some(if on { "yes" } else { "no" }.to_owned()));
                }
                None
            }
            Kind::Choice(options) => {
                let mut chosen = shared.clone().unwrap_or_default();
                let before = chosen.clone();
                let selected = if mixed { mixed_word } else { chosen.clone() };
                ui_kit::labelled_dropdown(ui, "", selected, |ui| {
                    for option in options {
                        ui_kit::pick(ui, &mut chosen, option.clone(), option.clone());
                    }
                });
                (chosen != before).then_some(Some(chosen))
            }
            Kind::Length => {
                let unit = self.doc.state().unit;
                let display = self.doc.state().length_display;
                let shown = shared
                    .as_deref()
                    .and_then(|t| t.parse::<f64>().ok())
                    .map(|v| format_length(v, unit, display))
                    .unwrap_or_default();
                let mut text = if mixed { String::new() } else { shown.clone() };
                let response = ui.add(egui::TextEdit::singleline(&mut text).hint_text(mixed_word));
                if response.lost_focus() && text != shown {
                    if text.trim().is_empty() {
                        return Some(None);
                    }
                    return parse_length(&text, unit).map(|v| Some(v.to_string()));
                }
                None
            }
            Kind::Area => {
                let unit = self.doc.state().unit;
                let shown = shared
                    .as_deref()
                    .and_then(|t| t.parse::<f64>().ok())
                    .map(|v| format_area(v, unit))
                    .unwrap_or_default();
                let mut text = if mixed { String::new() } else { shown.clone() };
                let response = ui.add(egui::TextEdit::singleline(&mut text).hint_text(mixed_word));
                if response.lost_focus() && text != shown {
                    if text.trim().is_empty() {
                        return Some(None);
                    }
                    return parse_area(&text, unit).map(|v| Some(v.to_string()));
                }
                None
            }
            Kind::Text | Kind::Number => {
                let before = if mixed {
                    String::new()
                } else {
                    shared.clone().unwrap_or_default()
                };
                let mut text = before.clone();
                let response = ui.add(egui::TextEdit::singleline(&mut text).hint_text(mixed_word));
                if response.lost_focus() && text != before {
                    return Some(if text.trim().is_empty() {
                        None
                    } else {
                        Some(text)
                    });
                }
                None
            }
        }
    }

    /// For one object: its style's value, shown as inherited, or a button to go back to it when the
    /// object has its own value. Returns why a change was refused, if it was.
    fn inherited_line(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        held: &[Held],
        def: &FieldDef,
        own: Option<&str>,
    ) -> Option<String> {
        let k = key(def.id);
        let style = held[0].style.get(&k).and_then(value_text)?;
        if own.is_some() {
            let label = self.text.render(&Message::new("ui.own_field.use_style"));
            if ui.small_button(label).clicked() {
                return self.doc.set_object_fields(&[id], &def.name, None).err();
            }
        } else {
            let line = self
                .text
                .render(&Message::with("ui.own_field.from_style", vec![style]));
            ui.label(line);
        }
        None
    }
}
