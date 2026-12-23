//! A door's or window's named size in the Properties panel: a list of the named sizes of its kind,
//! with Other for a size typed on the rows below, and a button that keeps the size it has as one
//! of the list. A pick sets the nominal width and height; each pick is one undo step.

use crate::*;
use curva_architecture::doors::DoorSize;
use curva_architecture::library_versions;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::named_sizes::{NamedSize, SizeKind};
use curva_document::opo::OpoObject;
use serde_json::Value;

/// The library's nominal width and height, in metres.
const WIDTH: &str = "nominal_width";
const HEIGHT: &str = "nominal_height";

impl Curva {
    /// The named size row of a door or window: its list, and a button to keep its size as one.
    pub(crate) fn opening_size_row(&mut self, ui: &mut egui::Ui, id: u64, opo: &OpoObject) {
        let kind = if opo.opo_type == WINDOW_TYPE {
            SizeKind::Window
        } else {
            SizeKind::Door
        };
        let size = DoorSize::of(&opo.opo_type, &opo.values);
        let (Some(width), Some(height)) = (size.width, size.height) else {
            return;
        };
        let list: Vec<NamedSize> = self.doc.named_sizes(kind).into_iter().cloned().collect();
        let matched = list
            .iter()
            .position(|s| (s.width - width).abs() < 1e-6 && (s.height - height).abs() < 1e-6);
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let label = say("ui.opening.size").to_string();
        let other = say("ui.opening.size.other").to_string();
        let save = say("ui.opening.size.save").to_string();
        let position = say("ui.opening.position").to_string();
        let area_label = say("ui.opening.area").to_string();
        let shown = matched.map_or_else(|| other.clone(), |i| list[i].name.clone());
        let mut chosen = matched;
        ui.horizontal(|ui| {
            ui.label(label);
            ui_kit::dropdown(ui, ("opening size", id), shown, |ui| {
                for (i, named) in list.iter().enumerate() {
                    ui_kit::pick(ui, &mut chosen, Some(i), named.name.as_str());
                }
                ui_kit::pick(ui, &mut chosen, None, other.as_str());
            });
        });
        ui.horizontal(|ui| {
            ui.label(area_label);
            ui.label(format!("{:.2} m\u{b2}", width * height));
        });
        if let Some(i) = chosen.filter(|i| Some(*i) != matched) {
            let picked = list[i].clone();
            self.set_opening_size(id, picked.width, picked.height);
        }
        if matched.is_none() && ui.button(save).clicked() {
            let named = NamedSize::new(kind, width, height);
            self.undoable(|doc| {
                doc.add_named_size(named);
            });
        }
        // Position is Move with this opening picked: a point on its wall or another one puts it there.
        if ui.button(position).clicked() {
            self.run_from_button("Move");
        }
    }

    /// Sets an opening's nominal width and height, in metres, as one undo step.
    fn set_opening_size(&mut self, id: u64, width: f64, height: f64) {
        self.undoable(|doc| {
            doc.edit_opo(id, |object| {
                library_versions::switch_to_current(&object.opo_type, &mut object.values);
                object.values.insert(WIDTH.to_owned(), Value::from(width));
                object.values.insert(HEIGHT.to_owned(), Value::from(height));
            });
        });
    }
}
