//! One layer's row: the arrow for its sublayers, the circle that makes it current and its name,
//! which stay in place, then its other cells.

use super::Table;
use crate::*;

/// A layer as the table lists it: how deep it is under other layers, and whether it has
/// sublayers.
pub(super) struct Listed<'a> {
    pub(super) layer: &'a curva_document::Layer,
    pub(super) depth: usize,
    pub(super) has_sublayers: bool,
}

impl Listed<'_> {
    fn indent(&self) -> f32 {
        ui_kit::LAYER_INDENT * self.depth as f32
    }
}

impl Curva {
    /// The layers a change to layer `id` goes to: all those picked when it is one of them, else
    /// it alone.
    pub(in crate::panels) fn picked_with(&self, id: u64) -> Vec<u64> {
        let picked = &self.frames.layers_ui.picked;
        if picked.contains(&id) {
            picked.iter().copied().collect()
        } else {
            vec![id]
        }
    }

    /// Picks layer `id`: alone, with Ctrl as well as the others, with Shift every one from the
    /// last picked to it, in the order `listed`.
    pub(crate) fn pick_layer(&mut self, id: u64, listed: &[u64], keys: egui::Modifiers) {
        let layers = &mut self.frames.layers_ui;
        let from = layers
            .selected
            .and_then(|s| listed.iter().position(|l| *l == s));
        let to = listed.iter().position(|l| *l == id);
        match (from, to) {
            (Some(from), Some(to)) if keys.shift => {
                let run = &listed[from.min(to)..=from.max(to)];
                layers.picked = run.iter().copied().collect();
                layers.selected = Some(id);
                return;
            }
            _ if keys.command => {
                if !layers.picked.remove(&id) {
                    layers.picked.insert(id);
                }
            }
            _ => layers.picked = [id].into(),
        }
        layers.selected = Some(id);
    }

    /// One layer's row. A layer dropped on it becomes its sublayer. A click picks it.
    pub(super) fn layer_row(
        &mut self,
        ui: &mut egui::Ui,
        table: &mut Table,
        listed: &Listed<'_>,
        state: &curva_document::State,
    ) {
        let layer = listed.layer;
        let size = egui::vec2(table.width, table.row);
        let (place, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        // A layer that changes place glides there.
        let top = ui.min_rect().min.y;
        let id = table.id.with(("row", layer.id));
        let y = ui_kit::glide(ui.ctx(), id, place.min.y - top, ui_kit::SLIDE_TIME);
        let rect = place.translate(egui::vec2(0.0, y + top - place.min.y));
        let response = ui.interact(rect, id.with("click"), egui::Sense::click_and_drag());
        response.dnd_set_drag_payload(layer.id);
        if let Some(dragged) = response.dnd_release_payload::<u64>() {
            self.drop_layers(*dragged, layer.id);
        }
        ui_kit::drop_outline::<u64>(ui, &response, rect);
        let picked = self.frames.layers_ui.picked.contains(&layer.id);
        if picked {
            ui_kit::chosen_row(ui, rect);
        } else if response.hovered() {
            ui_kit::hover_row(ui, rect);
        } else if table.lit.contains(&layer.id) {
            // The layer of what is selected is softly lit, so it can be found in a long list.
            ui_kit::related_row(ui, rect);
        }
        if response.clicked() {
            let keys = ui.input(|input| input.modifiers);
            self.pick_layer(layer.id, &table.listed, keys);
        }
        if response.double_clicked() {
            self.frames.layers_ui.renaming = Some((layer.id, layer.name.clone()));
        }
        ui_checks::note_spot(ui.ctx(), ("layer", &layer.name), rect);
        self.layer_name_cell(ui, table, rect, listed, state);
        self.layer_property_cells(ui, table, rect, layer, state);
        response.context_menu(|ui| {
            if !self.frames.layers_ui.picked.contains(&layer.id) {
                self.pick_layer(layer.id, &[], egui::Modifiers::NONE);
            }
            self.layer_menu(ui, listed, state);
        });
    }

    /// Puts `dragged`, with the others picked, under the layer `under`.
    fn drop_layers(&mut self, dragged: u64, under: u64) {
        let moved = self.picked_with(dragged);
        self.undoable(|doc| {
            for id in moved {
                if id != under && doc.set_layer_parent(id, Some(under)) {
                    doc.set_layer_collapsed(under, false);
                }
            }
        });
    }

    /// The Name cell: the indent, the arrow, the circle that makes the layer current and its
    /// name, faint when the layer or its parent is off.
    fn layer_name_cell(
        &mut self,
        ui: &mut egui::Ui,
        table: &mut Table,
        rect: egui::Rect,
        listed: &Listed<'_>,
        state: &curva_document::State,
    ) {
        let layer = listed.layer;
        let cell = table.name_cell(rect);
        let place = egui::UiBuilder::new()
            .max_rect(cell)
            .id_salt(("layer name", layer.id))
            .layout(egui::Layout::left_to_right(egui::Align::Center));
        let mut child = ui.new_child(place);
        let ui = &mut child;
        ui.set_clip_rect(cell.intersect(ui.clip_rect()));
        let current = layer.id == table.current;
        ui_kit::parts_together(ui);
        ui.add_space(ui_kit::LAYER_PAD + listed.indent());
        self.sublayer_arrow(ui, listed, table.row);
        ui.add_space(ui_kit::LAYER_GAP);
        if ui_kit::current_ring(ui, current, &layer.name).clicked() {
            self.undoable(|doc| doc.set_current_layer(layer.id));
        }
        ui.add_space(ui_kit::LAYER_GAP);
        let before = ui.min_rect().width();
        let words = ui_kit::text_width(ui, &layer.name, &ui_kit::body_font(ui));
        let widest = table.widest.entry(layout::Column::Name).or_default();
        *widest = widest.max(before + words + ui_kit::ITEM_GAP);
        if self.renaming_field(ui, layer.id) {
            return;
        }
        ui_kit::row_name(ui, &layer.name, state.layer_shown(layer.id), current);
    }

    /// The field over the name of layer `id` while it is being renamed: Enter or a click elsewhere
    /// keeps the name, Escape leaves the old one. Returns whether it is.
    fn renaming_field(&mut self, ui: &mut egui::Ui, id: u64) -> bool {
        let Some((renamed, name)) = self.frames.layers_ui.renaming.as_mut() else {
            return false;
        };
        if *renamed != id {
            return false;
        }
        let width = ui.available_width();
        let field = ui_kit::plain_field(ui, name, width);
        let left = ui.input(|input| input.key_pressed(egui::Key::Escape));
        if !field.lost_focus() {
            ui_kit::keep_keys(&field);
            return true;
        }
        if let Some((_, name)) = self.frames.layers_ui.renaming.take()
            && !left
            && !name.trim().is_empty()
        {
            self.undoable(|doc| doc.rename_layer(id, name.trim().to_owned()));
        }
        true
    }

    /// Rhino's Expand and Collapse Sublayers. The room for it is kept on layers without sublayers
    /// too.
    fn sublayer_arrow(&mut self, ui: &mut egui::Ui, listed: &Listed<'_>, height: f32) {
        let layer = listed.layer;
        let clicked = ui_kit::tree_arrow(
            ui,
            ui_kit::LAYER_ARROW,
            height,
            layer.collapsed,
            listed.has_sublayers,
        );
        if clicked.clicked() && listed.has_sublayers {
            let (id, folded) = (layer.id, !layer.collapsed);
            self.doc.set_layer_collapsed(id, folded);
        }
    }
}
