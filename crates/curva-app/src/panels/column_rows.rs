//! A column's rows in the Properties panel: its width, its depth and its height. The height is the
//! path's length, since the column keeps no height value of its own. Each change is one undo step.

use curva_architecture::members::COLUMN_TYPE;
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};
use serde_json::json;

/// The size settings a column shows in its rows, which the generic list leaves out.
pub(crate) const COLUMN_ROW_PARAMETERS: [&str; 2] = ["width", "depth"];

/// The sizes of a column, in millimetres.
pub(crate) struct ColumnSize {
    pub width_mm: f64,
    pub depth_mm: f64,
    pub height_mm: f64,
}

/// A column's size as its rows show it.
pub(crate) fn column_size(doc: &Document, column: &OpoObject) -> Option<ColumnSize> {
    if column.opo_type != COLUMN_TYPE {
        return None;
    }
    let metres = |key: &str, default: f64| {
        column
            .values
            .get(key)
            .and_then(|v| v.as_f64())
            .unwrap_or(default)
            * 1000.0
    };
    let path = column.inputs.get(PATH)?;
    let (base, top) = (path.first()?, path.last()?);
    let unit = doc.state().unit.millimetres();
    Some(ColumnSize {
        width_mm: metres("width", 0.3),
        depth_mm: metres("depth", 0.3),
        height_mm: (top[2] - base[2]) * unit,
    })
}

/// Sets a column's width or depth, in millimetres. False when the value is not a size.
pub(crate) fn set_column_width(doc: &mut Document, id: u64, mm: f64) -> bool {
    set_column_key(doc, id, "width", mm)
}

/// Sets a column's depth, in millimetres. False when the value is not a size.
pub(crate) fn set_column_depth(doc: &mut Document, id: u64, mm: f64) -> bool {
    set_column_key(doc, id, "depth", mm)
}

fn set_column_key(doc: &mut Document, id: u64, key: &str, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_column(doc, id) {
        return false;
    }
    doc.edit_opo(id, |column| {
        column.values.insert(key.to_owned(), json!(mm / 1000.0));
    });
    true
}

/// Sets a column's height, in millimetres, by moving its top along the path. False when the
/// column has no path or the height is not positive.
pub(crate) fn set_column_height(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() || mm <= 0.0 || !is_column(doc, id) {
        return false;
    }
    let unit = doc.state().unit.millimetres();
    let has_path = doc
        .opo_object(id)
        .is_some_and(|c| c.inputs.get(PATH).is_some_and(|p| p.len() >= 2));
    if !has_path {
        return false;
    }
    doc.edit_opo(id, |column| {
        if let Some(path) = column.inputs.get_mut(PATH)
            && let (Some(base), Some(top)) = (path.first().copied(), path.last_mut())
        {
            top[2] = base[2] + mm / unit;
        }
    });
    true
}

fn is_column(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|c| c.opo_type == COLUMN_TYPE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(doc: &mut Document) -> u64 {
        let mut column =
            OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]]);
        column.values.insert("width".to_owned(), json!(0.3));
        column.values.insert("depth".to_owned(), json!(0.4));
        doc.add_opo(column)
    }

    #[test]
    fn a_column_shows_its_width_depth_and_path_height_in_millimetres() {
        let mut doc = Document::default();
        let id = column(&mut doc);
        let size = column_size(&doc, doc.opo_object(id).expect("a column")).expect("sized");
        assert!((size.width_mm - 300.0).abs() < 1e-6);
        assert!((size.depth_mm - 400.0).abs() < 1e-6);
        let unit = doc.state().unit.millimetres();
        assert!((size.height_mm - 3.0 * unit).abs() < 1e-6);
    }

    #[test]
    fn setting_the_height_moves_only_the_top() {
        let mut doc = Document::default();
        let id = column(&mut doc);
        assert!(set_column_height(&mut doc, id, 2500.0));
        let path = doc.opo_object(id).expect("a column").inputs[PATH].clone();
        let unit = doc.state().unit.millimetres();
        assert!((path[0][2] - 0.0).abs() < 1e-9, "the base stays");
        assert!((path[1][2] * unit - 2500.0).abs() < 1e-6);
    }

    #[test]
    fn a_width_is_stored_in_metres_and_is_one_step() {
        let mut doc = Document::default();
        let id = column(&mut doc);
        assert!(set_column_width(&mut doc, id, 450.0));
        assert_eq!(
            doc.opo_object(id).expect("a column").values["width"].as_f64(),
            Some(0.45)
        );
        doc.undo();
        assert_eq!(
            doc.opo_object(id).expect("a column").values["width"].as_f64(),
            Some(0.3)
        );
    }

    #[test]
    fn a_non_column_and_a_bad_size_change_nothing() {
        let mut doc = Document::default();
        let id = column(&mut doc);
        assert!(!set_column_depth(&mut doc, id, 0.0));
        assert!(!set_column_height(&mut doc, id, -5.0));
    }
}

impl crate::Curva {
    /// A column's width, depth and height rows. Each change is one undo step.
    pub(crate) fn column_size_rows(
        &mut self,
        ui: &mut eframe::egui::Ui,
        id: u64,
        column: &OpoObject,
    ) {
        use eframe::egui;
        let Some(size) = column_size(&self.doc, column) else {
            return;
        };
        let (mut width, mut depth, mut height) = (size.width_mm, size.depth_mm, size.height_mm);
        let (mut width_changed, mut depth_changed, mut height_changed) = (false, false, false);
        let salt = ui.make_persistent_id(("column size rows", id));
        egui::Grid::new(salt).show(ui, |ui| {
            ui.label("Width");
            let drag = egui::DragValue::new(&mut width)
                .speed(10.0)
                .range(1.0..=f64::MAX)
                .suffix(" mm");
            width_changed = ui.add(drag).changed();
            ui.end_row();

            ui.label("Depth");
            let drag = egui::DragValue::new(&mut depth)
                .speed(10.0)
                .range(1.0..=f64::MAX)
                .suffix(" mm");
            depth_changed = ui.add(drag).changed();
            ui.end_row();

            ui.label("Height");
            let drag = egui::DragValue::new(&mut height)
                .speed(10.0)
                .range(1.0..=f64::MAX)
                .suffix(" mm");
            height_changed = ui.add(drag).changed();
            ui.end_row();
        });
        if width_changed {
            set_column_width(&mut self.doc, id, width);
        }
        if depth_changed {
            set_column_depth(&mut self.doc, id, depth);
        }
        if height_changed {
            set_column_height(&mut self.doc, id, height);
        }
    }
}
