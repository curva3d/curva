//! A roof's slope and height, by two grips. The slope grip sits at the eaves, the middle of the
//! outline's first edge: dragged up it steepens the roof, a degree for every 4 pixels, and a typed
//! number sets the slope in degrees. The height grip, shown when the roof is given by height,
//! sits above the outline's middle at the ridge height: dragged up it raises the ridge, a
//! millimetre for every pixel, and a typed number sets it in millimetres. Release commits one undo
//! step, and Escape keeps the roof as it was.
//!
//! Only what the library's pitched roof has: one slope for the whole roof. Slope per side and an
//! overhang are not in that object, so they are not here.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::roofs::{DEFAULT_SLOPE, MAX_SLOPE, MIN_SLOPE, ROOF_TYPE, set_slope};
use curva_document::opo::BOUNDARY;
use curva_kernel::Point;
use serde_json::{Value, json};

/// The ridge height a roof shows when none is stored: the roof library's own default, 1.732 m.
const RIDGE_DEFAULT_MM: f64 = 1732.0;

/// Which control of a roof: its slope, or its ridge height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum RoofGrip {
    Slope,
    Height,
}

/// A roof grip being dragged.
pub(crate) type RoofDrag = grip_drag::Drag<RoofGrip>;

/// Screen movement for 1000 units of the slope grip: up 4000 pixels-worth, so 4 pixels make a
/// degree.
const SLOPE_PER_1000: egui::Vec2 = egui::Vec2::new(0.0, -4000.0);

/// Screen movement for 1000 units of the height grip: up 1000 pixels, so a pixel makes a millimetre.
const HEIGHT_PER_1000: egui::Vec2 = egui::Vec2::new(0.0, -1000.0);

/// The eaves: the middle of the outline's first edge, at its height. None for an outline with
/// fewer than two corners.
fn eave(outline: &[Point]) -> Option<Point> {
    let (a, b) = (*outline.first()?, *outline.get(1)?);
    Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]])
}

/// The middle of the outline's corners, in plan, at the height of its first corner.
fn middle(outline: &[Point]) -> Option<Point> {
    let first = *outline.first()?;
    let n = outline.len() as f64;
    let (x, y) = outline
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p[0], y + p[1]));
    Some([x / n, y / n, first[2]])
}

/// Sets a roof's slope in degrees, as one undo step; the library's roof is then given by slope.
pub(crate) fn commit_slope(doc: &mut curva_document::Document, id: u64, degrees: f64) -> bool {
    if !is_roof(doc, id) {
        return false;
    }
    doc.edit_opo(id, |o| set_slope(&mut o.values, degrees));
    true
}

/// Sets a roof's ridge height in millimetres, as one undo step; the roof is then given by height.
pub(crate) fn commit_height(doc: &mut curva_document::Document, id: u64, mm: f64) -> bool {
    if !is_roof(doc, id) {
        return false;
    }
    doc.edit_opo(id, |o| {
        o.values.insert("slope_mode".to_owned(), json!("height"));
        o.values
            .insert("ridge_height".to_owned(), json!(mm / 1000.0));
    });
    true
}

fn is_roof(doc: &curva_document::Document, id: u64) -> bool {
    doc.opo_object(id).is_some_and(|o| o.opo_type == ROOF_TYPE)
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
    /// Draws the slope grip at the eaves and, when the roof is given by height, the height grip,
    /// and runs their drags.
    pub(crate) fn paint_roof_grips(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            return;
        };
        let id = *id;
        let Some(roof) = self.doc.opo_object(id).filter(|o| o.opo_type == ROOF_TYPE) else {
            return;
        };
        let Some(outline) = roof.inputs.get(BOUNDARY).cloned() else {
            return;
        };
        let slope = roof.values.get("slope").and_then(Value::as_f64);
        let by_height = roof.values.get("slope_mode").and_then(Value::as_str) == Some("height");
        let ridge_mm = roof
            .values
            .get("ridge_height")
            .and_then(Value::as_f64)
            .map_or(RIDGE_DEFAULT_MM, |metres| metres * 1000.0);
        if ui.input(|i| i.key_pressed(egui::Key::Escape))
            && self
                .frames
                .roof_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
        {
            self.frames.roof_drag = None;
        }
        let (Some(eaves), Some(centre)) = (eave(&outline), middle(&outline)) else {
            return;
        };
        let slope = slope.unwrap_or(DEFAULT_SLOPE);
        let view = (pane, id, rect, size);
        let painter = ui.painter_at(rect);
        // The ridge height is in millimetres, the model in the document's unit.
        let unit = self.doc.state().unit.millimetres();
        let top = [centre[0], centre[1], centre[2] + ridge_mm / unit];
        let (eave_at, top_at) = {
            let camera = &self.panes[pane].camera;
            let screen = |at: Point| {
                camera
                    .project(at, size)
                    .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
            };
            (screen(eaves), screen(top))
        };
        if let Some(at) = eave_at {
            let shown = self
                .frames
                .roof_drag
                .as_ref()
                .filter(|d| d.is(pane, id, RoofGrip::Slope))
                .map_or(slope, |d| d.now);
            label(
                &painter,
                ui,
                at + egui::vec2(10.0, -10.0),
                &format!("slope {shown:.1}°"),
            );
            self.roof_grip(ui, &painter, view, RoofGrip::Slope, (eaves, slope));
        }
        if let (true, Some(at)) = (by_height, top_at) {
            label(
                &painter,
                ui,
                at + egui::vec2(10.0, -10.0),
                &format!("height {ridge_mm:.0} mm"),
            );
            self.roof_grip(ui, &painter, view, RoofGrip::Height, (top, ridge_mm));
        }
    }

    /// One roof grip at `at`: its value is the slope in degrees or the height in millimetres, its
    /// drag and typing from the shared grip, and release commits it.
    fn roof_grip(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        (pane, id, rect, size): (usize, u64, egui::Rect, [f64; 2]),
        grip: RoofGrip,
        (at, value): (Point, f64),
    ) {
        let camera = &self.panes[pane].camera;
        let screen = |p: Point| {
            camera
                .project(p, size)
                .map(|q| rect.min + egui::vec2(q[0] as f32, q[1] as f32))
        };
        let Some(centre) = screen(at) else {
            return;
        };
        let per_metre = match grip {
            RoofGrip::Slope => SLOPE_PER_1000,
            RoofGrip::Height => HEIGHT_PER_1000,
        };
        let spot = GripSpot {
            name: "roof grip",
            pane,
            object: id,
            key: grip,
            drawn: centre,
            per_metre,
            colour: theme::ACCENT,
            signed: false,
            handle: false,
            label: false,
        };
        let clamp = |v: f64| match grip {
            RoofGrip::Slope => v.clamp(MIN_SLOPE, MAX_SLOPE),
            RoofGrip::Height => v.max(0.0),
        };
        if let Some(now) = grip_drag::run_grip(
            ui,
            painter,
            &mut self.frames.roof_drag,
            &spot,
            value,
            &clamp,
            None,
        ) {
            match grip {
                RoofGrip::Slope => commit_slope(&mut self.doc, id, now),
                RoofGrip::Height => commit_height(&mut self.doc, id, now),
            };
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use curva_document::opo::OpoObject;
    use curva_document::{Document, Unit};

    #[test]
    fn a_half_metre_ridge_drag_stores_half_a_metre_in_a_metre_model() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let id = doc.add_opo(OpoObject::new(ROOF_TYPE));
        assert!(commit_height(&mut doc, id, 500.0));
        let stored = doc
            .opo_object(id)
            .and_then(|o| o.values.get("ridge_height"))
            .and_then(Value::as_f64);
        assert_eq!(stored, Some(0.5));
    }
}
