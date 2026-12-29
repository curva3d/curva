//! The menu on a layer's row, for it and the others picked with it.

use super::row::Listed;
use crate::*;

impl Curva {
    /// New layers beside and under it, its copies and its name, what to do with the selected
    /// objects and its own, showing it alone, its sublayers, its place in the tree, and Delete.
    pub(super) fn layer_menu(
        &mut self,
        ui: &mut egui::Ui,
        listed: &Listed<'_>,
        state: &curva_document::State,
    ) {
        self.layer_making_items(ui, listed);
        ui_kit::menu_line(ui);
        self.layer_object_items(ui, listed);
        self.match_items(ui, listed.layer.id, state);
        ui_kit::menu_line(ui);
        self.layer_tree_items(ui, listed, state);
        ui_kit::menu_line(ui);
        let delete = self.text.render(&Message::new("ui.layer.delete"));
        if ui_kit::menu_danger(ui, &delete).clicked() {
            let ids = self.picked_with(listed.layer.id);
            self.undoable(|doc| {
                for id in ids {
                    doc.delete_layer(id);
                }
            });
            ui.close();
        }
    }

    /// One item of the menu; whether it was clicked, which closes the menu.
    fn layer_item(&self, ui: &mut egui::Ui, key: &'static str) -> bool {
        let words = self.text.render(&Message::new(key));
        let clicked = ui_kit::menu_item(ui, true, &words, None).clicked();
        if clicked {
            ui.close();
        }
        clicked
    }

    fn layer_making_items(&mut self, ui: &mut egui::Ui, listed: &Listed<'_>) {
        let layer = listed.layer;
        if self.layer_item(ui, "ui.layer.new") {
            self.new_layer();
        }
        if self.layer_item(ui, "ui.layer.new_sublayer") {
            self.new_sublayer(layer.id);
        }
        for (key, with_objects) in [
            ("ui.layer.duplicate", false),
            ("ui.layer.duplicate_with_objects", true),
        ] {
            if self.layer_item(ui, key) {
                let ids = self.picked_with(layer.id);
                self.undoable(|doc| {
                    for id in ids {
                        doc.duplicate_layer(id, with_objects);
                    }
                });
            }
        }
        if self.layer_item(ui, "ui.layer.rename") {
            self.frames.layers_ui.renaming = Some((layer.id, layer.name.clone()));
        }
    }

    fn layer_object_items(&mut self, ui: &mut egui::Ui, listed: &Listed<'_>) {
        let id = listed.layer.id;
        let selection = self.doc.selection();
        if !selection.is_empty() {
            if self.layer_item(ui, "ui.layer.change_object_layer") {
                self.undoable(|doc| doc.move_to_layer(&selection, id));
            }
            if self.layer_item(ui, "ui.layer.copy_to_layer") {
                let mut copies = Vec::new();
                self.undoable(|doc| copies = doc.copy_to_layer(&selection, id));
                self.doc.select(&copies);
            }
        }
        if self.layer_item(ui, "ui.layer.select_objects") {
            self.select_on_layers(id, false);
        }
        if listed.has_sublayers && self.layer_item(ui, "ui.layer.select_sublayer_objects") {
            self.select_on_layers(id, true);
        }
        if self.layer_item(ui, "ui.layer.one_on") {
            self.one_layer_on(id);
        }
    }

    /// Selects what is on layer `id` and the others picked with it.
    fn select_on_layers(&mut self, id: u64, sublayers: bool) {
        let layers = self.picked_with(id).into_iter();
        let objects: Vec<u64> = layers
            .flat_map(|layer| self.doc.objects_on_layer(layer, sublayers))
            .collect();
        self.doc.select(&objects);
    }

    /// The other layers, one to take the look of: its colours, lines and section style.
    fn match_items(&mut self, ui: &mut egui::Ui, id: u64, state: &curva_document::State) {
        let words = self.text.render(&Message::new("ui.layer.match"));
        let mut from = None;
        ui_kit::submenu(ui, words, |ui| {
            ui_kit::scroll_list(ui, ui_kit::STYLE_LIST_HEIGHT, |ui| {
                for layer in state.layers.iter().filter(|layer| layer.id != id) {
                    let path = state.layer_path(layer.id);
                    if ui_kit::menu_item(ui, true, &path, None).clicked() {
                        from = Some(layer.id);
                    }
                }
            });
        });
        if let Some(from) = from {
            self.change_layers(id, |doc, id| doc.match_layer(id, from));
            ui.close();
        }
    }

    fn layer_tree_items(
        &mut self,
        ui: &mut egui::Ui,
        listed: &Listed<'_>,
        state: &curva_document::State,
    ) {
        let layer = listed.layer;
        if let Some(parent) = layer.parent
            && self.layer_item(ui, "ui.layer.up_one_parent")
        {
            let above = state.layer(parent).and_then(|p| p.parent);
            let ids = self.picked_with(layer.id);
            self.undoable(|doc| {
                for id in ids {
                    doc.set_layer_parent(id, above);
                }
            });
        }
        for (key, folded) in [("ui.layer.expand", false), ("ui.layer.collapse", true)] {
            if self.layer_item(ui, key) {
                for id in self.doc.state().layer_tree(layer.id) {
                    self.doc.set_layer_collapsed(id, folded);
                }
            }
        }
    }
}
