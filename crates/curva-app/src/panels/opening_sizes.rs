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
        let volume_label = say("ui.opening.volume").to_string();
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
        if let Some(thickness) = self.host_thickness(opo) {
            ui.horizontal(|ui| {
                ui.label(volume_label);
                ui.label(format!(
                    "{:.3} m\u{b3}",
                    opening_volume(width, height, thickness)
                ));
            });
        }
        // Position picks the place again: the opening is selected, and Move puts it on the wall
        // or slab its new place is in, at the distance along it that place gives.
        if ui.button(position).clicked() {
            self.doc.select(&[id]);
            self.run_from_button("Move");
        }
        if let Some(i) = chosen.filter(|i| Some(*i) != matched) {
            let picked = list[i].clone();
            self.set_opening_size(id, picked.width, picked.height);
        }
        // A side must be above zero for the size to be kept; the panel says so while it is not.
        if matched.is_none() && !(width > 0.0 && height > 0.0) {
            ui.label(say("ui.opening.size.refused").to_string());
        }
        if matched.is_none() && ui.button(save).clicked() {
            let named = NamedSize::new(kind, width, height);
            let mut added = false;
            self.undoable(|doc| {
                added = doc.add_named_size(named);
            });
            if !added {
                ui.label(say("ui.opening.size.refused").to_string());
            }
        }
    }

    /// The thickness of the wall an opening is in, in metres, as the wall keeps it; `None` for an
    /// opening that stands free, or a wall that keeps none.
    /// The area of an opening made in a wall or slab, from its width and height. The opening keeps
    /// no named sizes, so only its area is shown.
    pub(crate) fn opening_area_row(&mut self, ui: &mut egui::Ui, opo: &OpoObject) {
        // A niche keeps its width and height in metres under their own names, not the nominal ones.
        let metres = |key: &str| opo.values.get(key).and_then(Value::as_f64);
        let (Some(width), Some(height)) = (metres("width"), metres("height")) else {
            return;
        };
        let area_label = self
            .text
            .render(&Message::new("ui.opening.area"))
            .to_string();
        ui.horizontal(|ui| {
            ui.label(area_label);
            ui.label(format!("{:.2} m\u{b2}", width * height));
        });
    }

    fn host_thickness(&self, opo: &OpoObject) -> Option<f64> {
        let wall = opo.host.as_ref()?.wall;
        self.doc
            .opo_object(wall)?
            .values
            .get("total_thickness")?
            .as_f64()
            .filter(|t| *t > 0.0)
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

/// The volume of an opening in its wall, in cubic metres: its width, its height and the wall's
/// thickness. The area and volume will move to `curva-document/src/quantities.rs` with the
/// schedules work.
#[must_use]
pub(crate) fn opening_volume(width: f64, height: f64, thickness: f64) -> f64 {
    width * height * thickness
}

#[cfg(test)]
mod volume_tests {
    use super::opening_volume;

    #[test]
    fn a_door_in_a_wall_has_its_width_height_and_thickness_as_volume() {
        assert!((opening_volume(0.9, 2.1, 0.2) - 0.378).abs() < 1e-12);
    }
}
