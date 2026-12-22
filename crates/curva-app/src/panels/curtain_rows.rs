//! A curtain wall's rows in the Properties panel: its height, the module its bays divide into across
//! and the height of its rows up. The generic list leaves these three out. Each change is one undo
//! step.

use curva_architecture::curtain_walls::{
    CURTAIN_TYPE, DEFAULT_ACROSS, DEFAULT_HEIGHT, DEFAULT_UP, HEIGHT,
};
use curva_document::Document;
use curva_document::opo::OpoObject;
use serde_json::{Value, json};

/// The settings a curtain wall shows in its rows, which the generic list leaves out.
pub(crate) const CURTAIN_ROW_PARAMETERS: [&str; 3] = [HEIGHT, "module", "row_size"];

/// A curtain wall's sizes as its rows show them, in millimetres.
pub(crate) struct CurtainSize {
    pub height_mm: f64,
    pub across_mm: f64,
    pub up_mm: f64,
}

/// A curtain wall's sizes, or `None` for an object that is not a curtain wall.
pub(crate) fn curtain_size(curtain: &OpoObject) -> Option<CurtainSize> {
    if curtain.opo_type != CURTAIN_TYPE {
        return None;
    }
    // The height is kept in millimetres; the module and the row height in metres, as OPO has them.
    let mm = |key: &str| curtain.values.get(key).and_then(Value::as_f64);
    Some(CurtainSize {
        height_mm: mm(HEIGHT).unwrap_or(DEFAULT_HEIGHT),
        across_mm: mm("module").map_or(DEFAULT_ACROSS, |m| m * 1000.0),
        up_mm: mm("row_size").map_or(DEFAULT_UP, |m| m * 1000.0),
    })
}

fn is_a_curtain(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|c| c.opo_type == CURTAIN_TYPE)
}

/// Sets a curtain wall's height, across module or row height, in millimetres. False when it is not
/// a curtain wall or the size is not positive.
pub(crate) fn set_curtain_size(doc: &mut Document, id: u64, key: &str, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_a_curtain(doc, id) {
        return false;
    }
    doc.edit_opo(id, |curtain| {
        // The height is kept as it is; the bays and rows in metres.
        let stored = if key == HEIGHT {
            json!(mm)
        } else {
            json!(mm / 1000.0)
        };
        curtain.values.insert(key.to_owned(), stored);
    });
    true
}

impl crate::Curva {
    /// A curtain wall's height, module and row height rows. Each change is one undo step.
    pub(crate) fn curtain_size_rows(
        &mut self,
        ui: &mut eframe::egui::Ui,
        id: u64,
        curtain: &OpoObject,
    ) {
        use eframe::egui;
        let Some(size) = curtain_size(curtain) else {
            return;
        };
        let (mut height, mut across, mut up) = (size.height_mm, size.across_mm, size.up_mm);
        let (mut height_changed, mut across_changed, mut up_changed) = (false, false, false);
        let salt = ui.make_persistent_id(("curtain size rows", id));
        egui::Grid::new(salt).show(ui, |ui| {
            for (label, value, changed) in [
                ("Height", &mut height, &mut height_changed),
                ("Module", &mut across, &mut across_changed),
                ("Row height", &mut up, &mut up_changed),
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
        if height_changed {
            set_curtain_size(&mut self.doc, id, HEIGHT, height);
        }
        if across_changed {
            set_curtain_size(&mut self.doc, id, "module", across);
        }
        if up_changed {
            set_curtain_size(&mut self.doc, id, "row_size", up);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curtain(doc: &mut Document) -> u64 {
        let curtain = OpoObject::new(CURTAIN_TYPE);
        doc.add_opo(curtain)
    }

    #[test]
    fn a_curtain_wall_shows_its_defaults_until_it_keeps_its_own() {
        let mut doc = Document::default();
        let id = curtain(&mut doc);
        let size = curtain_size(doc.opo_object(id).expect("a curtain wall")).expect("sized");
        assert!((size.height_mm - DEFAULT_HEIGHT).abs() < 1e-6);
        assert!((size.across_mm - DEFAULT_ACROSS).abs() < 1e-6);
        assert!((size.up_mm - DEFAULT_UP).abs() < 1e-6);
    }

    #[test]
    fn the_module_and_row_height_are_stored_in_metres_and_the_height_in_millimetres() {
        let mut doc = Document::default();
        let id = curtain(&mut doc);
        assert!(set_curtain_size(&mut doc, id, "module", 1200.0));
        assert!(set_curtain_size(&mut doc, id, "row_size", 900.0));
        assert!(set_curtain_size(&mut doc, id, HEIGHT, 3000.0));
        let values = &doc.opo_object(id).expect("a curtain wall").values;
        assert_eq!(values["module"].as_f64(), Some(1.2));
        assert_eq!(values["row_size"].as_f64(), Some(0.9));
        assert_eq!(values[HEIGHT].as_f64(), Some(3000.0));
    }

    #[test]
    fn a_bad_size_changes_nothing() {
        let mut doc = Document::default();
        let id = curtain(&mut doc);
        assert!(!set_curtain_size(&mut doc, id, "module", 0.0));
        assert!(!set_curtain_size(&mut doc, 999_999, HEIGHT, 2700.0));
    }
}
