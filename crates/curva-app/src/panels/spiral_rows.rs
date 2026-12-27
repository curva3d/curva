//! A spiral stair's own rows in the Properties panel: its outer and column diameters, its height,
//! its steps and its turn. The generic rows leave these out, as [`SPIRAL_ROWS`] names them. Each
//! change is one undo step, and the column is left to the object's default until it is typed.

use crate::Curva;
use curva_architecture::stairs::{self, PATH};
use curva_document::Document;
use curva_document::opo::OpoObject;
use eframe::egui;
use serde_json::{Value, json};

/// The OPO parameters the spiral's own rows show, so the generic rows do not repeat them.
pub(crate) const SPIRAL_ROWS: [&str; 6] = [
    "outer_diameter",
    "column_diameter",
    "direction",
    "rise_mode",
    "rise_value",
    "max_riser",
];

/// The rise a spiral starts with when its own is not set, in metres.
const DEFAULT_RISE: f64 = 3.0;
/// The riser a spiral starts with when its own is not set, in metres.
const DEFAULT_RISER: f64 = 0.2;

/// The steps of a spiral: its rise over its riser, rounded up, as OPO counts its risers.
fn steps_of(stair: &OpoObject) -> u32 {
    let rise = stair
        .values
        .get("rise_value")
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_RISE);
    let riser = stair
        .values
        .get("max_riser")
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_RISER);
    (rise / riser).ceil().max(1.0) as u32
}

/// Whether `id` is a spiral stair.
fn is_spiral(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|s| s.opo_type == stairs::SPIRAL)
}

/// Sets a spiral's outer or column diameter, in millimetres, kept in metres. False when it is not
/// a spiral, the key is neither diameter, or the length is not positive.
pub(crate) fn set_spiral_diameter(doc: &mut Document, id: u64, key: &str, mm: f64) -> bool {
    if !matches!(key, "outer_diameter" | "column_diameter")
        || !mm.is_finite()
        || mm <= 0.0
        || !is_spiral(doc, id)
    {
        return false;
    }
    doc.edit_opo(id, |stair| {
        stair.values.insert(key.to_owned(), json!(mm / 1000.0));
    });
    true
}

/// Sets a spiral's height, in millimetres: its rise is then the value given, not the level's.
/// False when it is not a spiral or the height is not positive.
pub(crate) fn set_spiral_height(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_spiral(doc, id) {
        return false;
    }
    doc.edit_opo(id, |stair| {
        stair.values.insert("rise_mode".to_owned(), json!("value"));
        stair
            .values
            .insert("rise_value".to_owned(), json!(mm / 1000.0));
    });
    true
}

/// Sets a spiral's steps: its riser becomes its rise over that number, as the Stair command
/// sets a stair's. False when it is not a spiral or there are fewer than two steps.
pub(crate) fn set_spiral_steps(doc: &mut Document, id: u64, steps: u32) -> bool {
    if steps < 2 || !is_spiral(doc, id) {
        return false;
    }
    doc.edit_opo(id, |stair| {
        let rise = stair
            .values
            .get("rise_value")
            .and_then(Value::as_f64)
            .unwrap_or(DEFAULT_RISE);
        // The limit is one hair above the riser, so OPO's rounding gives this number of steps.
        let riser = rise / f64::from(steps) * (1.0 + 1e-9);
        stair.values.insert("max_riser".to_owned(), json!(riser));
    });
    true
}

/// Sets a spiral's turn: counter-clockwise (Left) or clockwise (Right), as OPO's `ccw` or `cw`.
/// False when it is not a spiral.
pub(crate) fn set_spiral_turn(doc: &mut Document, id: u64, counter_clockwise: bool) -> bool {
    if !is_spiral(doc, id) {
        return false;
    }
    doc.edit_opo(id, |stair| {
        stair.values.insert(
            "direction".to_owned(),
            json!(if counter_clockwise { "ccw" } else { "cw" }),
        );
    });
    true
}

/// The Left and Right choices of a spiral's turn. Some(true) when Left is picked, Some(false) for
/// Right, and None when the turn stays as it is.
fn turn_row(ui: &mut egui::Ui, stair: &OpoObject) -> Option<bool> {
    let counter_clockwise = stair
        .values
        .get("direction")
        .and_then(Value::as_str)
        .is_none_or(|d| d == "ccw");
    let mut turn = None;
    ui.horizontal(|ui| {
        if ui.selectable_label(counter_clockwise, "Left").clicked() && !counter_clockwise {
            turn = Some(true);
        }
        if ui.selectable_label(!counter_clockwise, "Right").clicked() && counter_clockwise {
            turn = Some(false);
        }
    });
    turn
}

impl Curva {
    /// A spiral stair's own rows. Only a spiral shows them.
    pub(crate) fn spiral_rows(&mut self, ui: &mut egui::Ui, id: u64, stair: &OpoObject) {
        if stair.opo_type != stairs::SPIRAL {
            return;
        }
        let mm = |key: &str, default: f64| {
            stair
                .values
                .get(key)
                .and_then(Value::as_f64)
                .map_or(default, |m| m * 1000.0)
        };
        let salt = ui.make_persistent_id(("spiral rows", id));
        let mut diameters: Vec<(&str, f64)> = Vec::new();
        let mut height: Option<f64> = None;
        let mut steps: Option<u32> = None;
        let mut turn: Option<bool> = None;
        egui::Grid::new(salt).show(ui, |ui| {
            for (key, label) in [
                ("outer_diameter", "Outer diameter"),
                ("column_diameter", "Column diameter"),
            ] {
                ui.label(label);
                if stair.values.get(key).is_some() {
                    let mut value = mm(key, 0.0);
                    let drag = egui::DragValue::new(&mut value)
                        .speed(5.0)
                        .range(0.0..=f64::MAX)
                        .suffix(" mm");
                    if ui.add(drag).changed() && value > 0.0 {
                        diameters.push((key, value));
                    }
                } else {
                    ui.weak("Automatic");
                }
                ui.end_row();
            }
            ui.label("Height");
            let mut rise = mm("rise_value", DEFAULT_RISE * 1000.0);
            let drag = egui::DragValue::new(&mut rise)
                .speed(10.0)
                .range(0.0..=f64::MAX)
                .suffix(" mm");
            if ui.add(drag).changed() && rise > 0.0 {
                height = Some(rise);
            }
            ui.end_row();

            ui.label("Steps");
            let mut count = f64::from(steps_of(stair));
            let drag = egui::DragValue::new(&mut count)
                .speed(1.0)
                .range(2.0..=200.0);
            if ui.add(drag).changed() {
                steps = Some(count.round() as u32);
            }
            ui.end_row();

            ui.label("Turn");
            turn = turn_row(ui, stair);
            ui.end_row();
        });
        for (key, value) in diameters {
            set_spiral_diameter(&mut self.doc, id, key, value);
        }
        if let Some(value) = height {
            set_spiral_height(&mut self.doc, id, value);
        }
        if let Some(value) = steps {
            set_spiral_steps(&mut self.doc, id, value);
        }
        if let Some(left) = turn {
            set_spiral_turn(&mut self.doc, id, left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spiral(doc: &mut Document) -> u64 {
        let object = OpoObject::new(stairs::SPIRAL)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [900.0, 0.0, 0.0]]);
        doc.add_opo(object)
    }

    #[test]
    fn a_diameter_is_set_in_millimetres_and_kept_in_metres() {
        let mut doc = Document::default();
        let id = spiral(&mut doc);
        assert!(set_spiral_diameter(&mut doc, id, "outer_diameter", 1800.0));
        let stair = doc.opo_object(id).expect("the spiral");
        assert!((stair.values["outer_diameter"].as_f64().expect("a number") - 1.8).abs() < 1e-9);
    }

    #[test]
    fn steps_set_the_riser_and_count_back_to_the_same_steps() {
        let mut doc = Document::default();
        let id = spiral(&mut doc);
        set_spiral_height(&mut doc, id, 3000.0);
        assert!(set_spiral_steps(&mut doc, id, 16));
        let stair = doc.opo_object(id).expect("the spiral");
        assert_eq!(steps_of(stair), 16);
    }

    #[test]
    fn the_turn_is_right_or_left_and_height_is_set_in_metres() {
        let mut doc = Document::default();
        let id = spiral(&mut doc);
        assert!(set_spiral_turn(&mut doc, id, false));
        assert!(set_spiral_height(&mut doc, id, 3600.0));
        let stair = doc.opo_object(id).expect("the spiral");
        assert_eq!(stair.values["direction"], "cw");
        assert!((stair.values["rise_value"].as_f64().expect("a number") - 3.6).abs() < 1e-9);
    }

    #[test]
    fn only_a_spiral_takes_its_rows() {
        let mut doc = Document::default();
        let straight = doc.add_opo(
            OpoObject::new(stairs::STRAIGHT)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        assert!(!set_spiral_diameter(
            &mut doc,
            straight,
            "outer_diameter",
            1800.0
        ));
        assert!(!set_spiral_steps(&mut doc, straight, 10));
    }
}
