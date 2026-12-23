//! The grips of a curtain wall's mullions and rows. The mullion grip sits on the wall's middle, three
//! quarters up; dragged along the wall it sets the spacing of the mullions. The row grip sits a
//! quarter up; dragged up it sets the height of a row. Both write what the Properties rows write:
//! the mullion module as `columns_mode` "module" with `module` in metres, the row size as
//! `rows_mode` "size" with `row_size` in metres. A value is shown in millimetres and takes a typed
//! number. A wall with corners takes its grips on its longest segment; the lean has a note where its corners cannot be solved.

use crate::grip_drag::{self, Drag, GripSpot};
use crate::*;
use curva_architecture::curtain_walls::{CURTAIN_TYPE, DEFAULT_ACROSS, DEFAULT_UP, HEIGHT};
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;
use serde_json::{Value, json};

/// Which grip of a curtain wall: its mullions' spacing, or its rows' height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum CurtainGrip {
    Mullion,
    Row,
}

/// A curtain grip being dragged.
pub(crate) type CurtainDrag = Drag<CurtainGrip>;

/// The least and the most a mullion spacing or a row may be, in millimetres.
const MIN_MM: f64 = 300.0;
const MAX_MM: f64 = 6000.0;

/// The value a grip is kept between, in millimetres.
pub(crate) fn clamp_mm(mm: f64) -> f64 {
    mm.clamp(MIN_MM, MAX_MM)
}

/// Millimetres as the object stores a length: metres.
pub(crate) fn to_metres(mm: f64) -> f64 {
    mm / 1000.0
}

/// Millimetres as model units. `unit` is how many millimetres one model unit is, as the document's
/// unit gives it: 1 in a millimetre model, 1000 in a metre model.
pub(crate) fn model_mm(mm: f64, unit: f64) -> f64 {
    mm / unit
}

/// The two ends of a curtain wall's base line, and its height in millimetres. None for anything
/// else, and for a wall with corners, which has no grips yet.
fn wall_frame(doc: &Document, id: u64) -> Option<(Point, Point, f64)> {
    let object = doc.opo_object(id).filter(|o| o.opo_type == CURTAIN_TYPE)?;
    let path = object.inputs.get(PATH)?;
    let height = object.values.get(HEIGHT).and_then(Value::as_f64)?;
    // The longest straight segment stands for the whole wall: the values are the wall's own, so
    // every segment follows them through the object.
    path.windows(2)
        .map(|s| (s[0], s[1]))
        .max_by(|x, y| segment_length(*x).total_cmp(&segment_length(*y)))
        .map(|(a, b)| (a, b, height))
}

fn segment_length((a, b): (Point, Point)) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The mullion spacing of a curtain wall in millimetres, when it is set by module; the row size
/// in millimetres, when rows are set by size. A default is shown until they are set.
fn shown_values(doc: &Document, id: u64) -> (f64, f64) {
    let Some(object) = doc.opo_object(id) else {
        return (1000.0, 1000.0);
    };
    let read = |key: &str| {
        object
            .values
            .get(key)
            .and_then(Value::as_f64)
            .map_or(1000.0, |m| m * 1000.0)
    };
    (read("module"), read("row_size"))
}

/// Sets the mullion spacing of a curtain wall, as one undo step: the spacing is by module.
pub(crate) fn commit_spacing(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !is_curtain(doc, id) {
        return false;
    }
    doc.edit_opo(id, |o| {
        o.values.insert("columns_mode".to_owned(), json!("module"));
        o.values.insert("module".to_owned(), json!(to_metres(mm)));
    });
    true
}

/// Sets the row size of a curtain wall, as one undo step: the rows are set by size.
pub(crate) fn commit_row(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !is_curtain(doc, id) {
        return false;
    }
    doc.edit_opo(id, |o| {
        o.values.insert("rows_mode".to_owned(), json!("size"));
        o.values.insert("row_size".to_owned(), json!(to_metres(mm)));
    });
    true
}

fn is_curtain(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|o| o.opo_type == CURTAIN_TYPE)
}

/// A label at a point, drawn above and to the right of it in the panel's text colour.
fn label(painter: &egui::Painter, ui: &egui::Ui, at: egui::Pos2, text: &str) {
    painter.text(
        at,
        egui::Align2::LEFT_BOTTOM,
        text,
        egui::FontId::proportional(13.0),
        ui.visuals().text_color(),
    );
}

impl Curva {
    /// Draws the mullion and row grips of the one selected curtain wall, and runs their drags. A
    /// wall with corners gets a note instead.
    pub(crate) fn paint_curtain_grips(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let Some(id) = selected.into_iter().find(|&id| is_curtain(&self.doc, id)) else {
            return;
        };
        let Some((a, b, height)) = wall_frame(&self.doc, id) else {
            return;
        };
        if ui.input(|i| i.key_pressed(egui::Key::Escape))
            && self
                .frames
                .curtain_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
        {
            self.frames.curtain_drag = None;
        }
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length <= f64::EPSILON {
            return;
        }
        let along = [dx / length, dy / length, 0.0];
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
        let up = [0.0, 0.0, 1.0];
        let unit = self.doc.state().unit.millimetres();
        let at = |z: f64| [mid[0], mid[1], mid[2] + model_mm(z * height, unit)];
        let (mullion_mm, row_mm) = shown_values(&self.doc, id);
        self.curtain_grip(
            ui,
            pane,
            (id, rect, size),
            CurtainGrip::Mullion,
            (at(0.75), along, mullion_mm),
        );
        self.curtain_grip(
            ui,
            pane,
            (id, rect, size),
            CurtainGrip::Row,
            (at(0.25), up, row_mm),
        );
        if crate::curtain_lean::lean_refused(&self.doc, id) {
            self.paint_corner_note(ui, pane, rect, size, id);
        }
    }

    /// One curtain grip: its square at `at`, moved by `along` for 1000 mm, with its value shown and
    /// written on release.
    fn curtain_grip(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        (id, rect, size): (u64, egui::Rect, [f64; 2]),
        grip: CurtainGrip,
        (at, along, value): (Point, Point, f64),
    ) {
        let unit = self.doc.state().unit.millimetres();
        let step = model_mm(1000.0, unit);
        let camera = &self.panes[pane].camera;
        let screen = |p: Point| {
            camera
                .project(p, size)
                .map(|q| rect.min + egui::vec2(q[0] as f32, q[1] as f32))
        };
        let (Some(centre), Some(far)) = (
            screen(at),
            screen([
                at[0] + along[0] * step,
                at[1] + along[1] * step,
                at[2] + along[2] * step,
            ]),
        ) else {
            return;
        };
        let painter = ui.painter_at(rect);
        let shown = self
            .frames
            .curtain_drag
            .as_ref()
            .filter(|d| d.is(pane, id, grip))
            .map_or(value, |d| d.now);
        let (text, words) = match grip {
            CurtainGrip::Mullion => ("spacing", "mm"),
            CurtainGrip::Row => ("row", "mm"),
        };
        label(
            &painter,
            ui,
            centre + egui::vec2(10.0, -10.0),
            &format!("{text} {shown:.0} {words}"),
        );
        let spot = GripSpot {
            name: "curtain grip",
            pane,
            object: id,
            key: grip,
            drawn: centre,
            per_metre: far - centre,
            colour: theme::ACCENT,
            signed: false,
            handle: true,
            label: false,
        };
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.curtain_drag,
            &spot,
            value,
            &clamp_mm,
            None,
        ) {
            match grip {
                CurtainGrip::Mullion => commit_spacing(&mut self.doc, id, now),
                CurtainGrip::Row => commit_row(&mut self.doc, id, now),
            };
        }
    }

    /// The note for a selected curtain wall with corners, which has no mullion or row grips yet.
    fn paint_corner_note(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        id: u64,
    ) {
        let Some(object) = self.doc.opo_object(id) else {
            return;
        };
        let Some(path) = object.inputs.get(PATH).filter(|p| p.len() > 2) else {
            return;
        };
        let first = path[0];
        let camera = &self.panes[pane].camera;
        let Some(q) = camera.project(first, size) else {
            return;
        };
        let at = rect.min + egui::vec2(q[0] as f32, q[1] as f32);
        let painter = ui.painter_at(rect);
        label(
            &painter,
            ui,
            at + egui::vec2(10.0, -10.0),
            "The lean cannot be solved at these corners",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;

    #[test]
    fn a_spacing_or_a_row_is_kept_between_300_mm_and_6000_mm() {
        assert_eq!(clamp_mm(10.0), MIN_MM);
        assert_eq!(clamp_mm(1500.0), 1500.0);
        assert_eq!(clamp_mm(99_000.0), MAX_MM);
    }

    #[test]
    fn a_metre_model_puts_the_grip_on_the_wall_at_its_height() {
        // A 3000 mm wall in a metre model: its top is at 3 model units, not 3000.
        assert!((model_mm(3000.0, 1000.0) - 3.0).abs() < 1e-9);
        // A millimetre model keeps the millimetre values.
        assert!((model_mm(3000.0, 1.0) - 3000.0).abs() < 1e-9);
    }

    #[test]
    fn a_half_metre_drag_stores_half_a_metre_in_a_metre_model() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        let mut wall = OpoObject::new(CURTAIN_TYPE);
        wall.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]]);
        wall.values.insert(HEIGHT.to_owned(), json!(3000.0));
        let id = doc.add_opo(wall);
        assert!(commit_row(&mut doc, id, 500.0));
        let stored = doc
            .opo_object(id)
            .and_then(|o| o.values.get("row_size"))
            .and_then(Value::as_f64);
        assert_eq!(stored, Some(0.5));
    }

    #[test]
    fn a_length_is_written_in_metres_as_the_rows_write_it() {
        assert!((to_metres(1500.0) - 1.5).abs() < 1e-9);
    }

    #[test]
    fn a_wall_with_corners_takes_its_grips_on_its_longest_segment() {
        let mut doc = Document::default();
        let mut wall = OpoObject::new(CURTAIN_TYPE);
        wall.inputs.insert(
            PATH.to_owned(),
            vec![[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 6000.0, 0.0]],
        );
        wall.values.insert(HEIGHT.to_owned(), json!(3000.0));
        let id = doc.add_opo(wall);
        let (a, b, height) = wall_frame(&doc, id).expect("a curtain wall with a height");
        assert_eq!((a, b), ([2000.0, 0.0, 0.0], [2000.0, 6000.0, 0.0]));
        assert_eq!(height, 3000.0);
    }
}
