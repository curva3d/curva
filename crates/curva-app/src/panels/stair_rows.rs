//! A stair's rows in the Properties panel: its width and rise, which it is set by, and its risers,
//! riser and going, which OPO derives from them. Width and rise are edited; the derived rows show
//! what the stair comes to. Each change is one undo step.

use crate::Message;
use curva_architecture::convert::MM;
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
    let mm = |metres: Option<f64>| metres.map(|m| m * MM);
    Some(StairSize {
        width_mm: mm(metres("width")).unwrap_or(0.0),
        rise_mm: mm(metres("rise_value")).unwrap_or(0.0),
        // OPO works in metres for these, as it does for the settings above.
        risers: derived(doc, stair, "risers"),
        riser_mm: derived(doc, stair, "riser").map(|m| m * MM),
        going_mm: derived(doc, stair, "tread_going").map(|m| m * MM),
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
        stair.values.insert("width".to_owned(), json!(mm / MM));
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
        stair.values.insert("rise_value".to_owned(), json!(mm / MM));
    });
    true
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
        let label = |key: &str| self.text.render(&Message::new(key));
        let (mut width_changed, mut rise_changed) = (false, false);
        let salt = ui.make_persistent_id(("stair size rows", id));
        egui::Grid::new(salt).show(ui, |ui| {
            ui.label(label("ui.opo.stair_width"));
            let drag = egui::DragValue::new(&mut width)
                .speed(10.0)
                .range(1.0..=f64::MAX)
                .suffix(" mm");
            width_changed = ui.add(drag).changed();
            ui.end_row();
            ui.label(label("ui.opo.stair_rise"));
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
            for (name, text) in [
                (label("ui.opo.stair_risers"), shown(size.risers, "")),
                (label("ui.opo.stair_riser"), shown(size.riser_mm, " mm")),
                (label("ui.opo.stair_going"), shown(size.going_mm, " mm")),
            ] {
                ui.label(name);
                ui.label(text);
                ui.end_row();
            }
        });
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
