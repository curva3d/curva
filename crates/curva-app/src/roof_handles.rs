//! The slope handle of the one selected roof, in the view.
//!
//! A slope grip sits above the middle of the roof's outline. Dragging it, or typing over it with
//! digits while it is held, sets the slope in degrees as a wall's height is set: the value is
//! written as one undo step on release, and Escape leaves the roof as it was. The outline's
//! corners are handles too; they come from the slab outline handles, since a roof's outline is
//! an outline as a slab's is.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::roofs::{self, ROOF_TYPE};
use curva_document::opo::BOUNDARY;
use curva_kernel::Point;
use serde_json::Value;

/// How far above the outline's middle the slope grip sits, in millimetres.
const GRIP_RISE_MM: f64 = 300.0;
/// Three pixels a degree: a drag of a hundred pixels moves the slope by about thirty degrees.
const PIXELS_PER_DEGREE: f32 = 3.0;
/// The slope steps by half a degree as the drag goes.
const SLOPE_STEP: f64 = 0.5;

/// The middle of a roof's outline, raised a little, and its slope in degrees, or None for a
/// roof without an outline of three points.
fn roof_spot(doc: &Document, roof: u64) -> Option<(Point, f64)> {
    let object = doc.opo_object(roof).filter(|o| o.opo_type == ROOF_TYPE)?;
    let ring = object.inputs.get(BOUNDARY)?;
    if ring.len() < 3 {
        return None;
    }
    let count = ring.len() as f64;
    let sum = ring.iter().fold([0.0; 3], |acc, p| {
        [acc[0] + p[0], acc[1] + p[1], acc[2] + p[2]]
    });
    let slope = object
        .values
        .get("slope")
        .and_then(Value::as_f64)
        .unwrap_or(roofs::DEFAULT_SLOPE);
    Some(([sum[0] / count, sum[1] / count, sum[2] / count], slope))
}

impl Curva {
    /// Draws the slope grip of the one selected roof and runs its drag. Nothing is drawn for no
    /// selection, several objects or an object that is not a roof with an outline.
    pub(crate) fn paint_roof_slope(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [only] = selected.as_slice() else {
            self.frames.roof_slope_drag = None;
            return;
        };
        let roof = *only;
        let Some((middle, slope)) = roof_spot(&self.doc, roof) else {
            return;
        };
        // Escape ends a drag and leaves the roof as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.roof_slope_drag = None;
        }
        let unit_mm = self.doc.state().unit.millimetres();
        let drag = self.frames.roof_slope_drag.clone();
        let shown = drag
            .as_ref()
            .filter(|d| d.is(pane, roof, ()))
            .map_or(slope, |d| d.now);
        let raised = [middle[0], middle[1], middle[2] + GRIP_RISE_MM / unit_mm];
        let centre = {
            let camera = &self.panes[pane].camera;
            camera
                .project(raised, size)
                .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
        };
        let Some(centre) = centre else {
            return;
        };
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let grip = GripSpot {
            name: "roof slope grip",
            pane,
            object: roof,
            key: (),
            drawn: centre,
            // Up is a lower screen y: moving up raises the slope.
            per_metre: egui::vec2(0.0, -PIXELS_PER_DEGREE * 1000.0),
            colour,
            signed: false,
            handle: true,
            label: false,
        };
        let clamp = |degrees: f64| {
            ((degrees / SLOPE_STEP).round() * SLOPE_STEP).clamp(roofs::MIN_SLOPE, roofs::MAX_SLOPE)
        };
        let dragging = drag.is_some();
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.roof_slope_drag,
            &grip,
            slope,
            &clamp,
            None,
        ) {
            self.doc
                .edit_opo(roof, |r| roofs::set_slope(&mut r.values, now));
        }
        if dragging {
            grips::dimension_text(
                &painter,
                centre + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                &format!("Slope {shown:.1}°"),
                &grips::dimension_font(),
                colour,
            );
        }
    }
}
