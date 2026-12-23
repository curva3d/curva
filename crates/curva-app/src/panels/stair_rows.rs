//! A stair's rows in the Properties panel: its width and rise, which it is set by, and its risers,
//! riser and going, which OPO derives from them. Width and rise are edited; the derived rows show
//! what the stair comes to. Each change is one undo step.

use curva_architecture::stairs::{self, is_stair};
use curva_document::Document;
use curva_document::opo::OpoObject;
use serde_json::{Map, Value, json};

/// The settings a stair shows in its rows, which the generic list leaves out.
pub(crate) const STAIR_ROW_PARAMETERS: [&str; 2] = ["width", "rise_value"];

/// A stair's rows as they show them, in millimetres; the derived ones are `None` when OPO cannot
/// give them for this stair.
pub(crate) struct StairSize {
    pub width_mm: f64,
    pub rise_mm: f64,
    pub risers: Option<f64>,
    pub riser_mm: Option<f64>,
    pub going_mm: Option<f64>,
}

/// The number of a derived value, read from the stair as OPO evaluates it, without its railings:
/// they take most of the time to build and say nothing about the steps.
fn derived(doc: &Document, stair: &OpoObject, name: &str) -> Option<f64> {
    let path = stair.inputs.get(curva_document::opo::PATH)?;
    let values: Map<String, Value> = stairs::without_railings(&stair.values);
    let unit = doc.state().unit.millimetres();
    let value = stairs::value(&stair.opo_type, path, &values, unit, name).ok()?;
    value.as_f64()
}

/// A stair's sizes, or `None` for an object that is not a stair.
pub(crate) fn stair_size(doc: &Document, stair: &OpoObject) -> Option<StairSize> {
    if !is_stair(&stair.opo_type) {
        return None;
    }
    let metres = |key: &str| stair.values.get(key).and_then(Value::as_f64);
    let mm = |metres: Option<f64>| metres.map(|m| m * 1000.0);
    Some(StairSize {
        width_mm: mm(metres("width")).unwrap_or(0.0),
        rise_mm: mm(metres("rise_value")).unwrap_or(0.0),
        // OPO works in metres for these, as it does for the settings above.
        risers: derived(doc, stair, "risers"),
        riser_mm: derived(doc, stair, "riser").map(|m| m * 1000.0),
        going_mm: derived(doc, stair, "tread_going").map(|m| m * 1000.0),
    })
}

fn is_a_stair(doc: &Document, id: u64) -> bool {
    doc.opo_object(id).is_some_and(|s| is_stair(&s.opo_type))
}

/// Sets a stair's width, in millimetres. The two sides of a walkline take half each, as the stair's
/// own settings do. False when it is not a stair or the width is not positive.
pub(crate) fn set_stair_width(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_a_stair(doc, id) {
        return false;
    }
    doc.edit_opo(id, |stair| {
        stair.values.insert("width".to_owned(), json!(mm / 1000.0));
        stair
            .values
            .insert("left_width".to_owned(), json!(mm / 2000.0));
        stair
            .values
            .insert("right_width".to_owned(), json!(mm / 2000.0));
    });
    true
}

/// Sets a stair's rise, in millimetres, as a value OPO keeps rather than one it derives. False when
/// it is not a stair or the rise is not positive.
pub(crate) fn set_stair_rise(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_a_stair(doc, id) {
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

/// The comfort rule's limits, in millimetres: two risers and one tread together.
pub(crate) const COMFORT_LOW_MM: f64 = 540.0;
/// The upper limit of the comfort rule, in millimetres.
pub(crate) const COMFORT_HIGH_MM: f64 = 700.0;

/// The note a stair shows when its risers and going break the comfort rule: `None` when they keep it,
/// or when either is not known yet.
pub(crate) fn comfort_note(riser_mm: Option<f64>, going_mm: Option<f64>) -> Option<String> {
    let sum = 2.0 * riser_mm? + going_mm?;
    (!(COMFORT_LOW_MM..=COMFORT_HIGH_MM).contains(&sum)).then(|| {
        format!("Breaks the comfort rule: two risers and a tread make {sum:.0} mm, not {COMFORT_LOW_MM:.0} to {COMFORT_HIGH_MM:.0} mm.")
    })
}

impl crate::Curva {
    /// A stair's width and rise, which it is edited by, and its risers, riser and going, which it
    /// derives. Each change is one undo step.
    pub(crate) fn stair_size_rows(
        &mut self,
        ui: &mut eframe::egui::Ui,
        id: u64,
        stair: &OpoObject,
    ) {
        use eframe::egui;
        let Some(size) = stair_size(&self.doc, stair) else {
            return;
        };
        let (mut width, mut rise) = (size.width_mm, size.rise_mm);
        let (mut width_changed, mut rise_changed) = (false, false);
        let salt = ui.make_persistent_id(("stair size rows", id));
        egui::Grid::new(salt).show(ui, |ui| {
            ui.label("Width");
            let drag = egui::DragValue::new(&mut width)
                .speed(10.0)
                .range(1.0..=f64::MAX)
                .suffix(" mm");
            width_changed = ui.add(drag).changed();
            ui.end_row();
            ui.label("Rise");
            let drag = egui::DragValue::new(&mut rise)
                .speed(10.0)
                .range(1.0..=f64::MAX)
                .suffix(" mm");
            rise_changed = ui.add(drag).changed();
            ui.end_row();
            // The derived rows are read only: OPO works them out from the width and rise above.
            let shown = |value: Option<f64>, unit: &str| match value {
                Some(v) => format!("{v:.0}{unit}"),
                None => "—".to_owned(),
            };
            for (label, text) in [
                ("Risers", shown(size.risers, "")),
                ("Riser", shown(size.riser_mm, " mm")),
                ("Going", shown(size.going_mm, " mm")),
            ] {
                ui.label(label);
                ui.label(text);
                ui.end_row();
            }
            ui.label("Volume");
            let volume = self
                .object_volume_text(id)
                .unwrap_or_else(|| "—".to_owned());
            ui.label(volume);
            ui.end_row();
        });
        if let Some(note) = comfort_note(size.riser_mm, size.going_mm) {
            ui.weak(note);
        }
        if width_changed {
            set_stair_width(&mut self.doc, id, width);
        }
        if rise_changed {
            set_stair_rise(&mut self.doc, id, rise);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::stairs::STRAIGHT;
    use curva_document::opo::PATH;

    fn stair(doc: &mut Document) -> u64 {
        let mut stair =
            OpoObject::new(STRAIGHT).with_input(PATH, vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]);
        stair.values.insert("width".to_owned(), json!(1.0));
        stair.values.insert("rise_value".to_owned(), json!(2.7));
        doc.add_opo(stair)
    }

    #[test]
    fn a_stair_shows_its_width_and_rise_in_millimetres() {
        let mut doc = Document::default();
        let id = stair(&mut doc);
        let size = stair_size(&doc, doc.opo_object(id).expect("a stair")).expect("sized");
        assert!((size.width_mm - 1000.0).abs() < 1e-6);
        assert!((size.rise_mm - 2700.0).abs() < 1e-6);
    }

    #[test]
    fn the_derived_risers_are_at_most_the_largest_riser() {
        let mut doc = Document::default();
        let id = stair(&mut doc);
        let size = stair_size(&doc, doc.opo_object(id).expect("a stair")).expect("sized");
        let risers = size.risers.expect("OPO derives the risers");
        let riser = size.riser_mm.expect("and the riser");
        assert!(risers >= 2.0);
        assert!(riser <= stairs::MAX_RISER + 1e-6);
    }

    #[test]
    fn a_width_sets_both_sides_and_a_bad_width_changes_nothing() {
        let mut doc = Document::default();
        let id = stair(&mut doc);
        assert!(set_stair_width(&mut doc, id, 1200.0));
        let values = &doc.opo_object(id).expect("a stair").values;
        assert_eq!(values["width"].as_f64(), Some(1.2));
        assert_eq!(values["left_width"].as_f64(), Some(0.6));
        assert_eq!(values["right_width"].as_f64(), Some(0.6));
        assert!(!set_stair_width(&mut doc, id, 0.0));
    }

    #[test]
    fn a_rise_is_kept_as_a_value_and_only_a_stair_takes_it() {
        let mut doc = Document::default();
        let id = stair(&mut doc);
        assert!(set_stair_rise(&mut doc, id, 3000.0));
        let values = &doc.opo_object(id).expect("a stair").values;
        assert_eq!(values["rise_mode"].as_str(), Some("value"));
        assert_eq!(values["rise_value"].as_f64(), Some(3.0));
        assert!(!set_stair_rise(&mut doc, 999_999, 3000.0));
    }
}

/// The lengths a spiral stair shows in its own rows, in OPO's names. Each is set in millimetres
/// and kept in metres.
pub(crate) const SPIRAL_LENGTHS: [&str; 4] = [
    "outer_diameter",
    "column_diameter",
    "tread_thickness",
    "riser_thickness",
];

/// Whether `id` is a spiral stair.
fn is_spiral(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|s| s.opo_type == stairs::SPIRAL)
}

/// Whether `id` is a spiral or a curved stair, the two that show lengths in their own rows.
fn is_spiral_or_curved(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|s| s.opo_type == stairs::SPIRAL || s.opo_type == stairs::CURVED)
}

/// Sets one of a spiral stair's lengths, in millimetres. False when it is not a spiral, the key is
/// not one of its lengths, or the length is not positive.
pub(crate) fn set_spiral_length(doc: &mut Document, id: u64, key: &str, mm: f64) -> bool {
    if !SPIRAL_LENGTHS.contains(&key)
        || !mm.is_finite()
        || mm <= 0.0
        || !is_spiral_or_curved(doc, id)
    {
        return false;
    }
    doc.edit_opo(id, |stair| {
        stair.values.insert(key.to_owned(), json!(mm / 1000.0));
    });
    true
}

/// Sets a spiral stair's turn: counter-clockwise (Left) or clockwise (Right), as OPO's `ccw` or
/// `cw`. False when it is not a spiral.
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

impl crate::Curva {
    /// A spiral stair's own rows: its outer and column diameters, its turn and its tread and riser
    /// thicknesses. The column is left to the object's default until it is set. Each change is one
    /// undo step.
    pub(crate) fn spiral_rows(&mut self, ui: &mut eframe::egui::Ui, id: u64, stair: &OpoObject) {
        use eframe::egui;
        if stair.opo_type != stairs::SPIRAL && stair.opo_type != stairs::CURVED {
            return;
        }
        let spiral = stair.opo_type == stairs::SPIRAL;
        let mm = |key: &str| {
            stair
                .values
                .get(key)
                .and_then(Value::as_f64)
                .map(|m| m * 1000.0)
        };
        let salt = ui.make_persistent_id(("spiral rows", id));
        let mut edits: Vec<(&str, f64)> = Vec::new();
        let mut turn: Option<bool> = None;
        egui::Grid::new(salt).show(ui, |ui| {
            let lengths: &[(&str, &str)] = if spiral {
                &[
                    ("outer_diameter", "Outer diameter"),
                    ("column_diameter", "Column diameter"),
                    ("tread_thickness", "Tread thickness"),
                    ("riser_thickness", "Riser thickness"),
                ]
            } else {
                &[
                    ("tread_thickness", "Tread thickness"),
                    ("riser_thickness", "Riser thickness"),
                ]
            };
            for &(key, label) in lengths {
                ui.label(label);
                match mm(key) {
                    Some(mut value) => {
                        let drag = egui::DragValue::new(&mut value)
                            .speed(5.0)
                            .range(0.0..=f64::MAX)
                            .suffix(" mm");
                        if ui.add(drag).changed() && value > 0.0 {
                            edits.push((key, value));
                        }
                    }
                    None => {
                        ui.weak("Automatic");
                    }
                }
                ui.end_row();
            }
            if spiral {
                ui.label("Turn");
                let counter_clockwise = stair
                    .values
                    .get("direction")
                    .and_then(Value::as_str)
                    .is_none_or(|d| d == "ccw");
                ui.horizontal(|ui| {
                    if ui.selectable_label(counter_clockwise, "Left").clicked()
                        && !counter_clockwise
                    {
                        turn = Some(true);
                    }
                    if ui.selectable_label(!counter_clockwise, "Right").clicked()
                        && counter_clockwise
                    {
                        turn = Some(false);
                    }
                });
                ui.end_row();
            }
        });
        for (key, mm) in edits {
            set_spiral_length(&mut self.doc, id, key, mm);
        }
        if let Some(left) = turn {
            set_spiral_turn(&mut self.doc, id, left);
        }
    }
}

#[cfg(test)]
mod spiral_tests {
    use super::*;
    use curva_document::opo::PATH;

    fn spiral(doc: &mut Document) -> u64 {
        let stair =
            OpoObject::new(stairs::SPIRAL).with_input(PATH, vec![[0.0, 0.0, 0.0], [0.9, 0.0, 0.0]]);
        doc.add_opo(stair)
    }

    #[test]
    fn a_spiral_length_is_kept_in_metres_and_only_a_spiral_takes_it() {
        let mut doc = Document::default();
        let id = spiral(&mut doc);
        assert!(set_spiral_length(&mut doc, id, "outer_diameter", 1800.0));
        assert_eq!(
            doc.opo_object(id).expect("a spiral").values["outer_diameter"].as_f64(),
            Some(1.8)
        );
        assert!(!set_spiral_length(&mut doc, id, "outer_diameter", 0.0));
        assert!(!set_spiral_length(&mut doc, id, "landing_angle", 100.0));
        assert!(!set_spiral_length(
            &mut doc,
            999_999,
            "outer_diameter",
            1800.0
        ));
    }

    #[test]
    fn a_turn_is_ccw_for_left_and_cw_for_right() {
        let mut doc = Document::default();
        let id = spiral(&mut doc);
        assert!(set_spiral_turn(&mut doc, id, false));
        assert_eq!(
            doc.opo_object(id).expect("a spiral").values["direction"].as_str(),
            Some("cw")
        );
        assert!(set_spiral_turn(&mut doc, id, true));
        assert_eq!(
            doc.opo_object(id).expect("a spiral").values["direction"].as_str(),
            Some("ccw")
        );
    }
}

#[cfg(test)]
mod comfort_tests {
    use super::{COMFORT_HIGH_MM, COMFORT_LOW_MM, comfort_note};

    #[test]
    fn a_stair_inside_the_rule_has_no_note() {
        assert!(comfort_note(Some(175.0), Some(280.0)).is_none(), "630 mm");
        assert!(
            comfort_note(Some(250.0), Some(200.0)).is_none(),
            "the top limit counts as inside"
        );
    }

    #[test]
    fn a_stair_outside_the_rule_says_its_sum_and_the_limits() {
        let note = comfort_note(Some(260.0), Some(200.0)).expect("720 mm breaks the rule");
        assert!(note.contains("720 mm"), "{note}");
        assert!(note.contains("540 to 700"), "{note}");
        assert!(
            comfort_note(Some(100.0), Some(200.0)).is_some(),
            "below the lower limit"
        );
        assert_eq!(COMFORT_LOW_MM, 540.0);
        assert_eq!(COMFORT_HIGH_MM, 700.0);
    }

    #[test]
    fn a_stair_with_no_riser_or_going_yet_has_no_note() {
        assert!(comfort_note(None, Some(280.0)).is_none());
        assert!(comfort_note(Some(175.0), None).is_none());
    }
}
