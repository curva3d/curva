//! A railing's rows in the Properties panel: its height above the path and the width of its posts.
//! The generic list leaves these two out. Each change is one undo step.

use crate::panels::opo_properties::committed_drag;
use curva_architecture::convert::MM;
use curva_architecture::railings::RAILING_TYPE;
use curva_document::Document;
use curva_document::opo::OpoObject;
use serde_json::{Value, json};

/// The settings a railing shows in its rows, which the generic list leaves out.
pub(crate) const RAILING_ROW_PARAMETERS: [&str; 2] = ["height", "post_size"];

/// The height a railing has when it keeps none of its own, in millimetres.
const DEFAULT_HEIGHT_MM: f64 = 1000.0;
/// The post width a railing has when it keeps none of its own, in millimetres.
const DEFAULT_POST_MM: f64 = 50.0;
/// The baluster distance shown when a railing keeps none of its own, in millimetres.
const DEFAULT_BALUSTER_MM: f64 = 120.0;

/// A railing's sizes as its rows show them, in millimetres.
pub(crate) struct RailingSize {
    pub height_mm: f64,
    pub post_mm: f64,
    /// The length of its path, in millimetres: the sum of its segments.
    pub length_mm: f64,
}

/// The length of a railing's path in millimetres. The path is kept in the model's unit, `unit`
/// millimetres to each.
pub(crate) fn path_length_mm(railing: &OpoObject, unit: f64) -> f64 {
    let path = railing
        .inputs
        .get(curva_document::opo::PATH)
        .map_or(&[][..], Vec::as_slice);
    path.windows(2)
        .map(|w| {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .sum::<f64>()
        * unit
}

/// A railing's sizes, or `None` for an object that is not a railing. `unit` is the model's unit
/// in millimetres.
pub(crate) fn railing_size(railing: &OpoObject, unit: f64) -> Option<RailingSize> {
    if railing.opo_type != RAILING_TYPE {
        return None;
    }
    // OPO keeps these in metres.
    let mm = |key: &str, default: f64| {
        railing
            .values
            .get(key)
            .and_then(Value::as_f64)
            .map_or(default, |m| m * 1000.0)
    };
    Some(RailingSize {
        height_mm: mm("height", DEFAULT_HEIGHT_MM),
        post_mm: mm("post_size", DEFAULT_POST_MM),
        length_mm: path_length_mm(railing, unit),
    })
}

fn is_a_railing(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|r| r.opo_type == RAILING_TYPE)
}

/// The key a balusters' distance is kept under: their centre-to-centre spacing, or their clear gap.
pub(crate) fn baluster_key(spacing: bool) -> &'static str {
    if spacing {
        "baluster_spacing"
    } else {
        "clear_gap"
    }
}

/// Sets how a railing's balusters are spaced: centre to centre (`spacing`) or from the clear gap.
/// False when it is not a railing.
pub(crate) fn set_baluster_mode(doc: &mut Document, id: u64, spacing: bool) -> bool {
    if !is_a_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        let mode = if spacing { "spacing" } else { "from_gap" };
        railing
            .values
            .insert("baluster_mode".to_owned(), json!(mode));
    });
    true
}

/// Sets a railing's yes or no setting, such as load-bearing. False when it is not a railing.
pub(crate) fn set_railing_flag(doc: &mut Document, id: u64, key: &str, on: bool) -> bool {
    if !is_a_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        railing.values.insert(key.to_owned(), json!(on));
    });
    true
}

/// Sets a railing's height or post width (the value key), in millimetres. False when it is not a
/// railing or the size is not positive.
pub(crate) fn set_railing_size(doc: &mut Document, id: u64, key: &str, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_a_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        railing.values.insert(key.to_owned(), json!(mm / 1000.0));
    });
    true
}

impl crate::Curva {
    /// A railing's height and post width rows. Each change is one undo step.
    pub(crate) fn railing_size_rows(
        &mut self,
        ui: &mut eframe::egui::Ui,
        id: u64,
        railing: &OpoObject,
    ) {
        use eframe::egui;
        let unit = self.doc.state().unit.millimetres();
        let Some(size) = railing_size(railing, unit) else {
            return;
        };
        let mut load_bearing = railing
            .values
            .get("load_bearing")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut load_changed = false;
        let mut new_height: Option<f64> = None;
        let mut new_post: Option<f64> = None;
        let salt = ui.make_persistent_id(("railing size rows", id));
        egui::Grid::new(salt).show(ui, |ui| {
            ui.label("Height");
            let key = ui.make_persistent_id(("railing height", id));
            new_height = committed_drag(ui, key, size.height_mm, |n| {
                egui::DragValue::new(n)
                    .speed(10.0)
                    .range(1.0..=f64::MAX)
                    .suffix(" mm")
            });
            ui.end_row();
            ui.label("Post width");
            let key = ui.make_persistent_id(("railing post width", id));
            new_post = committed_drag(ui, key, size.post_mm, |n| {
                egui::DragValue::new(n)
                    .speed(1.0)
                    .range(1.0..=f64::MAX)
                    .suffix(" mm")
            });
            ui.end_row();
            ui.label("Load bearing");
            load_changed = ui.checkbox(&mut load_bearing, "").changed();
            ui.end_row();
            ui.label("Length");
            ui.label(format!("{:.0} mm", size.length_mm));
            ui.end_row();
        });
        if let Some(mm) = new_height {
            set_railing_size(&mut self.doc, id, "height", mm);
        }
        if let Some(mm) = new_post {
            set_railing_size(&mut self.doc, id, "post_size", mm);
        }
        if load_changed {
            set_railing_flag(&mut self.doc, id, "load_bearing", load_bearing);
        }
        self.infill_rows(ui, id, railing);
    }
}

/// Sets a railing's glass fixing: clamped between posts, or in a base channel with no posts. False
/// when it is not a railing.
pub(crate) fn set_glass_fixing(doc: &mut Document, id: u64, base_channel: bool) -> bool {
    if !is_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        railing.values.insert(
            "glass_fixing".to_owned(),
            json!(if base_channel {
                "base_channel"
            } else {
                "posts"
            }),
        );
    });
    true
}

/// Sets a mesh railing's wire distance, in millimetres, within the object's limits of 10 to 200 mm.
/// False when it is not a railing or the distance is outside those limits.
pub(crate) fn set_mesh_pitch(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() || !(10.0..=200.0).contains(&mm) || !is_railing(doc, id) {
        return false;
    }
    doc.edit_opo(id, |railing| {
        railing
            .values
            .insert("mesh_pitch".to_owned(), json!(mm / MM));
    });
    true
}

fn is_railing(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|r| r.opo_type == RAILING_TYPE)
}

impl crate::Curva {
    /// The balusters' spacing choice and its distance. A railing that keeps none shows 120 mm.
    fn baluster_rows(&mut self, ui: &mut eframe::egui::Ui, id: u64, railing: &OpoObject) {
        use eframe::egui;
        let spacing =
            railing.values.get("baluster_mode").and_then(Value::as_str) == Some("spacing");
        let distance = railing
            .values
            .get(baluster_key(spacing))
            .and_then(Value::as_f64)
            .map_or(DEFAULT_BALUSTER_MM, |m| m * 1000.0);
        let mut chosen = spacing;
        ui.horizontal(|ui| {
            ui.label("Balusters");
            if ui.selectable_label(!chosen, "From the clear gap").clicked() {
                chosen = false;
            }
            if ui.selectable_label(chosen, "Centre to centre").clicked() {
                chosen = true;
            }
        });
        let key = ui.make_persistent_id(("railing baluster distance", id));
        let new_distance = committed_drag(ui, key, distance, |n| {
            egui::DragValue::new(n)
                .speed(1.0)
                .range(1.0..=f64::MAX)
                .suffix(" mm")
        });
        if chosen != spacing {
            set_baluster_mode(&mut self.doc, id, chosen);
        }
        if let Some(mm) = new_distance {
            set_railing_size(&mut self.doc, id, baluster_key(chosen), mm);
        }
    }

    /// A railing's infill rows: the balusters' spacing, the glass fixing for a glass infill, and
    /// the wire distance for a mesh. The wires themselves are worked out by the object, so they
    /// have no row.
    pub(crate) fn infill_rows(&mut self, ui: &mut eframe::egui::Ui, id: u64, railing: &OpoObject) {
        use eframe::egui;
        // A railing that keeps no infill of its own has the type's, which is balusters.
        let infill = railing
            .values
            .get("infill")
            .and_then(Value::as_str)
            .unwrap_or("balusters");
        if infill == "balusters" {
            self.baluster_rows(ui, id, railing);
        }
        if infill == "glass" {
            let base_channel = railing
                .values
                .get("glass_fixing")
                .and_then(Value::as_str)
                .is_some_and(|f| f == "base_channel");
            let mut chosen = base_channel;
            ui.horizontal(|ui| {
                ui.label("Glass fixing");
                if ui.selectable_label(!chosen, "Between posts").clicked() {
                    chosen = false;
                }
                if ui.selectable_label(chosen, "Base channel").clicked() {
                    chosen = true;
                }
            });
            if chosen != base_channel {
                set_glass_fixing(&mut self.doc, id, chosen);
            }
        }
        if infill == "mesh" {
            let pitch = railing
                .values
                .get("mesh_pitch")
                .and_then(Value::as_f64)
                .map_or(50.0, |m| m * MM);
            let salt = ui.make_persistent_id(("railing mesh pitch", id));
            let key = ui.make_persistent_id(("railing mesh pitch value", id));
            let mut new_pitch: Option<f64> = None;
            egui::Grid::new(salt).show(ui, |ui| {
                ui.label("Wire distance");
                new_pitch = committed_drag(ui, key, pitch, |n| {
                    egui::DragValue::new(n)
                        .speed(1.0)
                        .range(10.0..=200.0)
                        .suffix(" mm")
                });
                ui.end_row();
            });
            if let Some(mm) = new_pitch {
                set_mesh_pitch(&mut self.doc, id, mm);
            }
        }
    }
}

#[cfg(test)]
mod infill_tests {
    use super::*;
    use curva_architecture::railings::RAILING_TYPE;

    fn railing(doc: &mut Document) -> u64 {
        doc.add_opo(OpoObject::new(RAILING_TYPE))
    }

    #[test]
    fn a_glass_fixing_is_one_of_the_two_options() {
        let mut doc = Document::default();
        let id = railing(&mut doc);
        assert!(set_glass_fixing(&mut doc, id, true));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["glass_fixing"].as_str(),
            Some("base_channel")
        );
        assert!(set_glass_fixing(&mut doc, id, false));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["glass_fixing"].as_str(),
            Some("posts")
        );
    }

    #[test]
    fn a_mesh_pitch_is_kept_in_metres_within_its_limits() {
        let mut doc = Document::default();
        let id = railing(&mut doc);
        assert!(set_mesh_pitch(&mut doc, id, 60.0));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["mesh_pitch"].as_f64(),
            Some(0.06)
        );
        assert!(!set_mesh_pitch(&mut doc, id, 5.0));
        assert!(!set_mesh_pitch(&mut doc, id, 250.0));
    }
}

#[cfg(test)]
mod length_tests {
    use super::*;

    #[test]
    fn a_path_length_is_the_sum_of_its_segments_in_millimetres() {
        let railing = OpoObject::new(RAILING_TYPE).with_input(
            curva_document::opo::PATH,
            vec![[0.0, 0.0, 1.0], [3.0, 0.0, 1.0], [3.0, 4.0, 1.0]],
        );
        // The path is in metres here: 3 + 4 = 7 m.
        assert!(
            (path_length_mm(&railing, 1000.0) - 7000.0).abs() < 1e-6,
            "{}",
            path_length_mm(&railing, 1000.0)
        );
        // In millimetres the same numbers are 7 mm.
        assert!((path_length_mm(&railing, 1.0) - 7.0).abs() < 1e-6);
    }

    #[test]
    fn a_railing_with_no_path_has_no_length() {
        let railing = OpoObject::new(RAILING_TYPE);
        assert_eq!(path_length_mm(&railing, 1.0), 0.0);
    }
}

#[cfg(test)]
mod load_bearing_tests {
    use super::*;

    #[test]
    fn load_bearing_is_stored_as_a_yes_or_no_on_the_railing() {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new(RAILING_TYPE).with_input(
            curva_document::opo::PATH,
            vec![[0.0, 0.0, 1.0], [3.0, 0.0, 1.0]],
        ));
        assert!(set_railing_flag(&mut doc, id, "load_bearing", true));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["load_bearing"],
            true
        );
        assert!(!set_railing_flag(&mut doc, id + 99, "load_bearing", true));
    }
}

#[cfg(test)]
mod baluster_tests {
    use super::*;

    #[test]
    fn balusters_are_spaced_centre_to_centre_or_from_the_clear_gap_and_each_keeps_its_own_distance()
    {
        assert_eq!(baluster_key(true), "baluster_spacing");
        assert_eq!(baluster_key(false), "clear_gap");
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new(RAILING_TYPE).with_input(
            curva_document::opo::PATH,
            vec![[0.0, 0.0, 1.0], [3.0, 0.0, 1.0]],
        ));
        assert!(set_baluster_mode(&mut doc, id, true));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["baluster_mode"],
            "spacing"
        );
        assert!(set_railing_size(&mut doc, id, baluster_key(true), 150.0));
        assert!(set_railing_size(&mut doc, id, baluster_key(false), 40.0));
        let values = &doc.opo_object(id).expect("a railing").values;
        assert_eq!(values["baluster_spacing"].as_f64(), Some(0.15));
        assert_eq!(values["clear_gap"].as_f64(), Some(0.04));
        assert!(set_baluster_mode(&mut doc, id, false));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["baluster_mode"],
            "from_gap"
        );
        assert!(!set_baluster_mode(&mut doc, id + 9, true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn railing(doc: &mut Document) -> u64 {
        let railing = OpoObject::new(RAILING_TYPE).with_input(
            curva_document::opo::PATH,
            vec![[0.0, 0.0, 1.0], [3.0, 0.0, 1.0]],
        );
        doc.add_opo(railing)
    }

    #[test]
    fn a_railing_shows_its_type_sizes_until_it_keeps_its_own() {
        let mut doc = Document::default();
        let id = railing(&mut doc);
        let size = railing_size(doc.opo_object(id).expect("a railing"), 1.0).expect("sized");
        assert!((size.height_mm - DEFAULT_HEIGHT_MM).abs() < 1e-6);
        assert!((size.post_mm - DEFAULT_POST_MM).abs() < 1e-6);
    }

    #[test]
    fn a_height_is_stored_in_metres_and_a_bad_size_changes_nothing() {
        let mut doc = Document::default();
        let id = railing(&mut doc);
        assert!(set_railing_size(&mut doc, id, "height", 1100.0));
        assert_eq!(
            doc.opo_object(id).expect("a railing").values["height"].as_f64(),
            Some(1.1)
        );
        assert!(!set_railing_size(&mut doc, id, "post_size", 0.0));
        assert!(!set_railing_size(&mut doc, 999_999, "height", 900.0));
    }
}
