//! A selected guide's bottom and top elevation, edited in place. They are kept as text on the guide,
//! in document units (`curva_document::guides`), so the values show in the model's own unit.

use crate::panels::opo_properties::committed_number;
use crate::*;
use curva_document::guides::{BOTTOM_KEY, LABEL_KEY, TOP_KEY};

impl Curva {
    /// The bottom and top elevations of a guide: each is edited in place and written back in one
    /// undo step. Nothing shows for an object that is not a guide.
    pub(super) fn guide_properties(&mut self, ui: &mut egui::Ui, only: u64) {
        let Some(object) = self.doc.state().objects.iter().find(|o| o.id == only) else {
            return;
        };
        if !object.user_text.contains_key(LABEL_KEY) {
            return;
        }
        let elevation = |key: &str| {
            object
                .user_text
                .get(key)
                .and_then(|text| text.parse::<f64>().ok())
                .unwrap_or(0.0)
        };
        let shown = [
            (BOTTOM_KEY, "ui.properties.guide_bottom", elevation(BOTTOM_KEY)),
            (TOP_KEY, "ui.properties.guide_top", elevation(TOP_KEY)),
        ];
        let range = -1.0e9..=1.0e9;
        for (key, name, value) in shown {
            let title = self.text.render(&Message::new(name));
            let edited = ui
                .horizontal(|ui| {
                    ui.label(title);
                    committed_number(
                        ui,
                        egui::Id::new(("guide-elevation", only, key)),
                        value,
                        range.clone(),
                        0.1,
                    )
                })
                .inner;
            if let Some(number) = edited {
                self.as_one_step(|doc| doc.set_user_text(&[only], key, &number.to_string()));
            }
        }
    }
}
