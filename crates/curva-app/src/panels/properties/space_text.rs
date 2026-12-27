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
