//! A beam's rows in the Properties panel: its width, its depth and its length. The length is the
//! distance between the path's two ends, so changing it moves the second end along the beam. Each
//! change is one undo step.

use curva_architecture::members::BEAM_TYPE;
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};
use serde_json::json;

/// The size settings a beam shows in its rows, which the generic list leaves out.
pub(crate) const BEAM_ROW_PARAMETERS: [&str; 2] = ["width", "depth"];

/// A beam's sizes as its rows show them, in millimetres.
pub(crate) struct BeamSize {
    pub width_mm: f64,
    pub depth_mm: f64,
    pub length_mm: f64,
}

/// A beam's sizes, or `None` for an object that is not a beam with a path.
pub(crate) fn beam_size(doc: &Document, beam: &OpoObject) -> Option<BeamSize> {
    if beam.opo_type != BEAM_TYPE {
        return None;
    }
    let metres = |key: &str, default: f64| {
        beam.values
            .get(key)
            .and_then(|v| v.as_f64())
            .unwrap_or(default)
            * 1000.0
    };
    let path = beam.inputs.get(PATH)?;
    let (first, last) = (path.first()?, path.last()?);
    let unit = doc.state().unit.millimetres();
    let span = [last[0] - first[0], last[1] - first[1], last[2] - first[2]];
    let length = span.iter().map(|d| d * d).sum::<f64>().sqrt();
    Some(BeamSize {
        width_mm: metres("width", 0.3),
        depth_mm: metres("depth", 0.3),
        length_mm: length * unit,
    })
}

fn is_beam(doc: &Document, id: u64) -> bool {
    doc.opo_object(id).is_some_and(|b| b.opo_type == BEAM_TYPE)
}

/// Sets a beam's width or depth (the value key), in millimetres. False when it is not a beam or the
/// size is not positive.
pub(crate) fn set_beam_size(doc: &mut Document, id: u64, key: &str, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_beam(doc, id) {
        return false;
    }
    doc.edit_opo(id, |beam| {
        beam.values.insert(key.to_owned(), json!(mm / 1000.0));
    });
    true
}

/// Sets a beam's length, in millimetres, by moving its second end along the beam's direction. False
/// when the beam has no direction to move along, or the length is not positive.
pub(crate) fn set_beam_length(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_beam(doc, id) {
        return false;
    }
    let unit = doc.state().unit.millimetres();
    let Some(current) = doc
        .opo_object(id)
        .and_then(|b| b.inputs.get(PATH))
        .filter(|p| p.len() >= 2)
        .map(|p| (p[0], p[p.len() - 1]))
    else {
        return false;
    };
    let (first, last) = current;
    let span = [last[0] - first[0], last[1] - first[1], last[2] - first[2]];
    let old = span.iter().map(|d| d * d).sum::<f64>().sqrt();
    if old <= 0.0 {
        return false;
    }
    let scale = (mm / unit) / old;
    let moved = [
        first[0] + span[0] * scale,
        first[1] + span[1] * scale,
        first[2] + span[2] * scale,
    ];
    doc.edit_opo(id, |beam| {
        if let Some(path) = beam.inputs.get_mut(PATH)
            && let Some(end) = path.last_mut()
        {
            *end = moved;
        }
    });
    true
}

impl crate::Curva {
    /// A beam's width, depth and length rows. Each change is one undo step.
    pub(crate) fn beam_size_rows(&mut self, ui: &mut eframe::egui::Ui, id: u64, beam: &OpoObject) {
        use eframe::egui;
        let Some(size) = beam_size(&self.doc, beam) else {
            return;
        };
        let (mut width, mut depth, mut length) = (size.width_mm, size.depth_mm, size.length_mm);
        let (mut width_changed, mut depth_changed, mut length_changed) = (false, false, false);
        let salt = ui.make_persistent_id(("beam size rows", id));
        egui::Grid::new(salt).show(ui, |ui| {
            for (label, value, changed) in [
                ("Width", &mut width, &mut width_changed),
                ("Depth", &mut depth, &mut depth_changed),
                ("Length", &mut length, &mut length_changed),
            ] {
                ui.label(label);
                let drag = egui::DragValue::new(value)
                    .speed(10.0)
                    .range(1.0..=f64::MAX)
                    .suffix(" mm");
                *changed = ui.add(drag).changed();
                ui.end_row();
            }
        });
        if width_changed {
            set_beam_size(&mut self.doc, id, "width", width);
        }
        if depth_changed {
            set_beam_size(&mut self.doc, id, "depth", depth);
        }
        if length_changed {
            set_beam_length(&mut self.doc, id, length);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beam(doc: &mut Document) -> u64 {
        let mut beam =
            OpoObject::new(BEAM_TYPE).with_input(PATH, vec![[0.0, 0.0, 3.0], [4.0, 0.0, 3.0]]);
        beam.values.insert("width".to_owned(), json!(0.2));
        beam.values.insert("depth".to_owned(), json!(0.4));
        doc.add_opo(beam)
    }

    #[test]
    fn a_beam_shows_its_length_from_its_path_in_millimetres() {
        let mut doc = Document::default();
        let id = beam(&mut doc);
        let size = beam_size(&doc, doc.opo_object(id).expect("a beam")).expect("sized");
        let unit = doc.state().unit.millimetres();
        assert!((size.length_mm - 4.0 * unit).abs() < 1e-6);
        assert!((size.width_mm - 200.0).abs() < 1e-6);
        assert!((size.depth_mm - 400.0).abs() < 1e-6);
    }

    #[test]
    fn setting_the_length_moves_only_the_second_end_along_the_beam() {
        let mut doc = Document::default();
        let id = beam(&mut doc);
        let unit = doc.state().unit.millimetres();
        assert!(set_beam_length(&mut doc, id, 6.0 * unit));
        let path = doc.opo_object(id).expect("a beam").inputs[PATH].clone();
        assert_eq!(path[0], [0.0, 0.0, 3.0], "the start stays");
        assert!((path[1][0] - 6.0).abs() < 1e-9);
        assert!((path[1][2] - 3.0).abs() < 1e-9, "level stays level");
    }

    #[test]
    fn a_width_is_stored_in_metres_and_a_bad_size_changes_nothing() {
        let mut doc = Document::default();
        let id = beam(&mut doc);
        assert!(set_beam_size(&mut doc, id, "width", 250.0));
        assert_eq!(
            doc.opo_object(id).expect("a beam").values["width"].as_f64(),
            Some(0.25)
        );
        assert!(!set_beam_size(&mut doc, id, "depth", -1.0));
        assert!(!set_beam_length(&mut doc, id, 0.0));
    }
}
