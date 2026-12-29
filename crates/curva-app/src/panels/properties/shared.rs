//! What every object has: its layer, colour, print width and linetype, shared by the selected
//! ones or saying that they vary.

use crate::*;
use curva_document::Object;
use std::collections::HashSet;

/// What all of `selection` have for `of`, if it is the same. Each selected object is looked up by
/// its id, so this costs the selection, not the whole model.
fn same<T: PartialEq>(doc: &Document, selection: &[u64], of: impl Fn(&Object) -> T) -> Option<T> {
    let mut values = selection
        .iter()
        .filter_map(|&id| doc.state().object(id))
        .map(|object| of(object));
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

impl Curva {
    /// The layer, colour, print width and linetype of the objects in `selection`.
    pub(super) fn shared_properties(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        self.plan_property(ui, selection);
        self.layer_property(ui, selection);
        self.colour_property(ui, selection);
        self.width_property(ui, selection);
        self.linetype_property(ui, selection);
    }

    /// The selected objects' layer, or that it varies, to move them to another.
    fn layer_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let layers = self.doc.layers();
        let shared = same(&self.doc, selection, |object| object.layer);
        let shown = shared
            .and_then(|id| layers.iter().find(|layer| layer.id == id))
            .map_or_else(|| self.varies(), |layer| layer.name.clone());
        let mut chosen = None;
        let name = self.text.render(&Message::new("ui.properties.layer"));
        ui_kit::field_row(ui, &name, |ui| {
            ui_kit::dropdown(ui, "object layer", shown, |ui| {
                for layer in layers {
                    if ui_kit::choice(ui, shared == Some(layer.id), &layer.name).clicked() {
                        chosen = Some(layer.id);
                    }
                }
            });
        });
        if let Some(layer) = chosen {
            self.undoable(|doc| doc.move_to_layer(selection, layer));
        }
    }

    /// Colour: the layer's, or one of the objects' own (Rhino's display colour).
    fn colour_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let own = same(&self.doc, selection, |object| object.colour);
        let state = self.doc.state();
        let chosen: HashSet<u64> = selection.iter().copied().collect();
        let first = state.objects.iter().find(|o| chosen.contains(&o.id));
        let mut colour = first.map_or(curva_document::STANDARD_COLOUR, |o| state.object_colour(o));
        let by_layer = self.text.render(&Message::new("ui.width.by_layer"));
        let shown = match own {
            Some(None) => by_layer.clone(),
            Some(Some(_)) => self.text.render(&Message::new("ui.properties.own_colour")),
            None => self.varies(),
        };
        let name = self.text.render(&Message::new("ui.properties.colour"));
        let (mut to_layer, mut picked) = (false, false);
        ui_kit::field_row(ui, &name, |ui| {
            picked = ui_kit::row_colour(ui, &mut colour);
            ui_kit::dropdown(ui, "object colour", shown, |ui| {
                let layers = matches!(own, Some(None));
                to_layer = ui_kit::choice(ui, layers, by_layer).clicked() && !layers;
            });
        });
        if to_layer {
            self.undoable(|doc| doc.set_colour(selection, None));
        } else if picked {
            self.undoable(|doc| doc.set_colour(selection, Some(colour)));
        }
    }

    /// The selected objects' print width, if they share one, to change it.
    fn width_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let shown = same(&self.doc, selection, |object| object.print_width);
        let name = self.text.render(&Message::new("ui.properties.width"));
        let chosen = ui_kit::field_row(ui, &name, |ui| {
            let id = ui.scope_id().with("object width");
            self.width_choice(ui, id, shown, true, 0.0)
        });
        if let Some(width) = chosen {
            self.undoable(|doc| doc.set_print_width(selection, width));
        }
    }

    /// The selected objects' linetype, if they share one, to change it.
    fn linetype_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let shown = same(&self.doc, selection, |object| object.linetype);
        let name = self.text.render(&Message::new("ui.properties.linetype"));
        let chosen = ui_kit::field_row(ui, &name, |ui| {
            let id = ui.scope_id().with("object linetype");
            self.linetype_choice(ui, id, shown, true, 0.0)
        });
        if let Some(linetype) = chosen {
            self.undoable(|doc| doc.set_linetype(selection, linetype));
        }
    }
}
