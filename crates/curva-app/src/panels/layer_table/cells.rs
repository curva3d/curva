//! The cells after a layer's name, and the order each column sorts the layers in. A change in one
//! of several picked layers goes to all of them, as one undo step.

use super::Table;
use crate::layout::Column;
use crate::*;
use curva_document::clipping::SectionFill;
use curva_document::section::{SectionHatch, SectionStyle};
use curva_document::{Layer, PrintWidth, State};
use std::cmp::Ordering;

/// How `a` and `b` stand to each other when the layers are sorted by `column`.
pub(super) fn order(column: Column, a: &Layer, b: &Layer, state: &State) -> Ordering {
    let hue = |layer: &Layer| ui_kit::hue(layer.colour);
    // Layers that print in their own colour come first.
    let hue_of = |colour: Option<[f32; 3]>| colour.map_or(-3.0, ui_kit::hue);
    match column {
        Column::Name | Column::InDetail => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        Column::On => b.visible.cmp(&a.visible),
        Column::Lock => b.locked.cmp(&a.locked),
        Column::Colour => hue(a).total_cmp(&hue(b)),
        Column::Linetype => state
            .linetype_name(a.linetype)
            .cmp(&state.linetype_name(b.linetype)),
        Column::PrintColour => hue_of(a.print_colour).total_cmp(&hue_of(b.print_colour)),
        Column::InNewDetails => a.off_in_new_details.cmp(&b.off_in_new_details),
        Column::PrintWidth => a
            .print_width
            .unwrap_or(-1.0)
            .total_cmp(&b.print_width.unwrap_or(-1.0)),
        Column::SectionStyle => section_pattern(a).cmp(section_pattern(b)),
    }
}

/// The hatch a layer's section style draws, or nothing.
fn section_pattern(layer: &Layer) -> &str {
    let hatch = layer.section.as_ref().and_then(|s| s.hatch.as_ref());
    hatch.map_or("", |hatch| hatch.pattern.as_str())
}

impl Curva {
    /// The cells of one row. A mark the layer's parent rules is faint, as it cannot be turned on
    /// or unlocked on its own (Rhino's half-drawn icons).
    pub(super) fn layer_property_cells(
        &mut self,
        ui: &mut egui::Ui,
        table: &mut Table,
        rect: egui::Rect,
        layer: &Layer,
        state: &State,
    ) {
        for index in 0..table.columns.len() {
            let column = table.columns[index].0;
            let detail = table.in_detail.as_ref();
            let hidden_in = detail.map(|(frame, hidden)| (*frame, hidden.contains(&layer.id)));
            table.in_cell(ui, rect, index, |ui| match column {
                Column::Name => {}
                Column::InDetail => self.detail_cell(ui, layer.id, hidden_in),
                Column::On => self.on_cell(ui, layer, state),
                Column::Lock => self.lock_cell(ui, layer, state),
                Column::Colour => self.colour_cell(ui, layer),
                Column::Linetype => self.linetype_cell(ui, layer),
                Column::PrintColour => self.print_colour_cell(ui, layer),
                Column::InNewDetails => self.new_detail_cell(ui, layer),
                Column::PrintWidth => self.print_width_cell(ui, layer),
                Column::SectionStyle => self.section_cell(ui, layer),
            });
        }
    }

    /// The same change to layer `id` and the others picked with it, as one undo step.
    pub(super) fn change_layers(&mut self, id: u64, change: impl Fn(&mut Document, u64)) {
        let ids = self.picked_with(id);
        self.undoable(|doc| {
            for id in ids {
                change(doc, id);
            }
        });
    }

    fn on_cell(&mut self, ui: &mut egui::Ui, layer: &Layer, state: &State) {
        let parent_off = layer.parent.is_some_and(|p| !state.layer_shown(p));
        let visible = layer.visible && !parent_off;
        let icons = ["layer.off", "layer.on"];
        let name = self.text.render(&Message::new("ui.layer.on"));
        if ui_kit::icon_switch(ui, !parent_off, visible, icons, &name).clicked() {
            self.change_layers(layer.id, |doc, id| doc.set_layer_visible(id, !visible));
        }
    }

    fn lock_cell(&mut self, ui: &mut egui::Ui, layer: &Layer, state: &State) {
        let parent_locked = layer.parent.is_some_and(|p| state.layer_locked(p));
        let locked = layer.locked || parent_locked;
        let icons = ["layer.unlocked", "layer.locked"];
        let name = self.text.render(&Message::new("ui.layer.lock"));
        if ui_kit::icon_switch(ui, !parent_locked, locked, icons, &name).clicked() {
            self.change_layers(layer.id, |doc, id| doc.set_layer_locked(id, !locked));
        }
    }

    /// The colour. As it follows the pointer in its picker, a change is not an undo step.
    fn colour_cell(&mut self, ui: &mut egui::Ui, layer: &Layer) {
        let mut colour = layer.colour;
        if ui_kit::cell_colour(ui, &mut colour) {
            for id in self.picked_with(layer.id) {
                self.doc.set_layer_colour(id, colour);
            }
        }
    }

    /// The colour it prints in: faint while that is the colour it is drawn in, with a cross to go
    /// back to that once it has its own.
    fn print_colour_cell(&mut self, ui: &mut egui::Ui, layer: &Layer) {
        let mut colour = layer.print_colour.unwrap_or(layer.colour);
        let follows = layer.print_colour.is_none();
        if ui_kit::faint_if(ui, follows, |ui| ui_kit::cell_colour(ui, &mut colour)) {
            for id in self.picked_with(layer.id) {
                self.doc.set_layer_print_colour(id, Some(colour));
            }
        }
        let same = self
            .text
            .render(&Message::new("ui.layer.print_colour_same"));
        if !follows && ui_kit::clear_mark(ui, &same).clicked() {
            self.change_layers(layer.id, |doc, id| doc.set_layer_print_colour(id, None));
        }
    }

    /// Whether details made from now on show the layer.
    fn new_detail_cell(&mut self, ui: &mut egui::Ui, layer: &Layer) {
        let on = !layer.off_in_new_details;
        let icons = ["layer.off", "layer.on"];
        let name = self.text.render(&Message::new("ui.layer.new_detail_on"));
        if ui_kit::icon_switch(ui, true, on, icons, &name).clicked() {
            self.change_layers(layer.id, |doc, id| doc.set_layer_off_in_new_details(id, on));
        }
    }

    fn linetype_cell(&mut self, ui: &mut egui::Ui, layer: &Layer) {
        let id = ui.scope_id().with(("layer linetype", layer.id));
        let width = ui.available_width();
        let chosen = self.linetype_choice(ui, id, Some(layer.linetype), false, width);
        if let Some(linetype) = chosen {
            self.change_layers(layer.id, |doc, id| doc.set_layer_linetype(id, linetype));
        }
    }

    fn print_width_cell(&mut self, ui: &mut egui::Ui, layer: &Layer) {
        let own = layer.print_width;
        let shown = own.map_or(PrintWidth::Default, PrintWidth::Millimetres);
        let id = ui.scope_id().with(("layer width", layer.id));
        let width = ui.available_width();
        if let Some(chosen) = self.width_choice(ui, id, Some(shown), false, width) {
            let mm = match chosen {
                PrintWidth::Millimetres(mm) => Some(mm),
                _ => None,
            };
            self.change_layers(layer.id, |doc, id| doc.set_layer_print_width(id, mm));
        }
    }

    /// How cuts through the layer's objects are filled: as the clipping plane says, a colour, a
    /// hatch, or a hatch over a colour.
    fn section_cell(&mut self, ui: &mut egui::Ui, layer: &Layer) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let was = layer.section.clone();
        let mut style = was.clone();
        let hatch = was.as_ref().and_then(|s| s.hatch.as_ref());
        let filled = was.as_ref().is_some_and(|s| s.fill != SectionFill::None);
        let shown = match (hatch, filled) {
            (Some(hatch), _) => hatch.pattern.clone(),
            (None, true) => say("ui.clipping.solid_fill"),
            (None, false) => say("ui.layer.section_none"),
        };
        let patterns = self.doc.state().patterns();
        let width = ui.available_width();
        let id = ("layer section", layer.id);
        ui_kit::dropdown_quiet(ui, id, shown, width, |ui| {
            if ui_kit::choice(ui, was.is_none(), say("ui.layer.section_none")).clicked() {
                style = None;
            }
            let mut fill = filled;
            if ui_kit::toggle(ui, &mut fill, say("ui.clipping.solid_fill")).changed() {
                let own = style.get_or_insert_with(SectionStyle::default);
                own.fill = if fill {
                    SectionFill::Solid(layer.colour)
                } else {
                    SectionFill::None
                };
            }
            for pattern in &patterns {
                let chosen = hatch.is_some_and(|h| h.pattern == pattern.name);
                if ui_kit::choice(ui, chosen, &pattern.name).clicked() {
                    let own = style.get_or_insert_with(SectionStyle::default);
                    own.hatch = Some(SectionHatch::new(&pattern.name));
                }
            }
        });
        if style != was {
            self.change_layers(layer.id, |doc, id| {
                doc.set_layer_section_style(id, style.clone());
            });
        }
    }

    /// While a detail is entered, the mark that shows or hides layer `id` in that detail only.
    fn detail_cell(&mut self, ui: &mut egui::Ui, id: u64, hidden_in: Option<(u64, bool)>) {
        let Some((frame, hidden)) = hidden_in else {
            return;
        };
        let icons = ["layer.off", "layer.on"];
        let name = self.text.render(&Message::new("ui.layer.in_detail"));
        if !ui_kit::icon_switch(ui, true, !hidden, icons, &name).clicked() {
            return;
        }
        let ids = self.picked_with(id);
        self.undoable(|doc| {
            doc.change_detail(frame, |detail| {
                detail.hidden_layers.retain(|layer| !ids.contains(layer));
                if !hidden {
                    detail.hidden_layers.extend(&ids);
                }
            });
        });
    }
}
