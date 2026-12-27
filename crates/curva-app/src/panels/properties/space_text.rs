//! A text's Properties when the text is a space: its area, its room notes, then its words.

use crate::*;

impl Curva {
    /// A text's Properties: a space's area and room notes, then its text.
    pub(super) fn text_object_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        text: &curva_document::annotation::Text,
    ) {
        let open = self.doc.state().objects.iter().any(|o| {
            o.id == id
                && o.user_text
                    .contains_key(curva_document::room_spaces::ROOM_OPEN_KEY)
        });
        if open {
            let note = self.text.render(&Message::new("ui.space.open"));
            ui.weak(note);
        }
        let is_space = self.doc.state().objects.iter().any(|o| {
            o.id == id
                && o.user_text
                    .contains_key(curva_document::spaces::OUTLINE_KEY)
        });
        if is_space {
            let built = self.doc.area_is_built(id);
            let key = if built {
                "ui.space.area.built"
            } else {
                "ui.space.area.usable"
            };
            let note = self.text.render(&Message::new(key));
            ui.weak(note);
            let toggle = if built {
                "ui.space.area.to_usable"
            } else {
                "ui.space.area.to_built"
            };
            let button = self.text.render(&Message::new(toggle));
            if ui.button(button).clicked() {
                self.doc.set_area_type(id, !built);
            }
        }
        if is_space {
            self.minimum_row(ui, id, curva_document::spaces::MIN_AREA_KEY, true);
            self.minimum_row(ui, id, curva_document::spaces::MIN_HEIGHT_KEY, false);
        }
        if self.doc.room_is_manual(id) {
            let note = self.text.render(&Message::new("ui.space.manual"));
            ui.weak(note);
            let follow = self.text.render(&Message::new("ui.space.follow"));
            if ui.button(follow).clicked() {
                self.doc.follow_room_walls(id);
            }
        }
        self.text_properties(ui, id, text);
    }
}

impl Curva {
    /// A minimum of a space, area or height: a tick to set it, and its value in the model's unit
    /// (the area squared) when it is set. A space under its minimum shows a note under its label.
    fn minimum_row(&mut self, ui: &mut egui::Ui, id: u64, key: &str, area: bool) {
        let per_unit = self.doc.state().unit.millimetres();
        let current = self
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.user_text.get(key))
            .and_then(|text| text.parse::<f64>().ok());
        // 6 m² and 2.5 m, in the model's unit, when a minimum is first set.
        let (default, label) = if area {
            (6.0 * 1.0e6 / (per_unit * per_unit), "ui.space.minimum.area")
        } else {
            (2500.0 / per_unit, "ui.space.minimum.height")
        };
        let label = self.text.render(&Message::new(label));
        let mut on = current.is_some();
        ui.horizontal(|ui| {
            if ui.checkbox(&mut on, label).changed() {
                let value = if on { default.to_string() } else { String::new() };
                self.undoable(|doc| {
                    doc.set_user_text(&[id], key, &value);
                    doc.refresh_history();
                });
            }
            if let Some(shown) = current {
                let speed = if area { 0.01 } else { 0.001 };
                let key_id = egui::Id::new(("space-minimum", id, key));
                if let Some(value) = crate::panels::opo_properties::committed_number(
                    ui,
                    key_id,
                    shown,
                    0.0..=f64::MAX,
                    speed,
                ) {
                    self.undoable(|doc| {
                        doc.set_user_text(&[id], key, &value.to_string());
                        doc.refresh_history();
                    });
                }
            }
        });
    }
}
