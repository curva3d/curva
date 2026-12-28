//! The height grip of a curtain wall: a square at the top of its middle, dragged up or down to set
//! its height, typed in millimetres while it is held. It works as the height grip of a wall does,
//! and is not drawn for a curtain wall whose top a level sets. Dragging snaps to steps of 100 mm;
//! one undo step; Escape leaves the height as it was. Not drawn in a view from above, where the
//! height has no direction on screen.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::curtain_walls::{CURTAIN_TYPE, DEFAULT_HEIGHT, HEIGHT};
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;
use serde_json::json;

/// The step a dragged or typed height is rounded to, in millimetres.
const STEP_MM: f64 = 100.0;

/// The curtain wall a height grip sets: the middle of its base, the height of its base, and the
/// height it stores in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CurtainTop {
    pub(crate) id: u64,
    pub(crate) mid: Point,
    pub(crate) base_z: f64,
    pub(crate) stored_mm: f64,
}

/// The height grip's curtain wall, when it has a path with two different ends and no level sets its
/// top.
pub(crate) fn curtain_top(doc: &Document, id: u64) -> Option<CurtainTop> {
    let object = doc.opo_object(id)?;
    if !object.opo_type.starts_with(CURTAIN_TYPE) || object.level.is_some() {
        return None;
    }
    let path = object.inputs.get(PATH)?;
    let (a, b) = (*path.first()?, *path.last()?);
    if (a[0] - b[0]).hypot(a[1] - b[1]) <= f64::EPSILON {
        return None;
    }
    let stored_mm = object
        .values
        .get(HEIGHT)
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(DEFAULT_HEIGHT);
    Some(CurtainTop {
        id,
        mid: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]],
        base_z: a[2],
        stored_mm,
    })
}

/// The point at the top of the curtain wall when its height is `mm`. `unit_mm` is the millimetres
/// in one model unit.
pub(crate) fn top_at(top: &CurtainTop, mm: f64, unit_mm: f64) -> Point {
    [top.mid[0], top.mid[1], top.base_z + mm / unit_mm]
}

/// A typed or dragged height, rounded to steps of 100 mm and never below one step.
pub(crate) fn clamp_height(mm: f64) -> f64 {
    ((mm / STEP_MM).round() * STEP_MM).max(STEP_MM)
}

/// Sets a curtain wall's height in millimetres, as one undo step.
pub(crate) fn set_height(doc: &mut Document, id: u64, mm: f64) {
    doc.edit_opo(id, |wall| {
        wall.values.insert(HEIGHT.to_owned(), json!(mm));
    });
}

impl Curva {
    /// Draws the height grip of the one selected curtain wall, and runs its drag.
    pub(crate) fn paint_curtain_height(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let top = match selected.as_slice() {
            [only] => curtain_top(&self.doc, *only),
            _ => None,
        };
        let Some(top) = top else {
            self.frames.curtain_height_drag = None;
            return;
        };
        let unit_mm = self.doc.state().unit.millimetres();
        let drag = self
            .frames
            .curtain_height_drag
            .clone()
            .filter(|d| d.is(pane, top.id, ()));
        let shown_mm = drag.as_ref().map_or(top.stored_mm, |d| d.now);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let centre_at = top_at(&top, shown_mm, unit_mm);
        let above = [centre_at[0], centre_at[1], centre_at[2] + 1000.0 / unit_mm];
        let (Some(centre), Some(up)) = (screen(centre_at), screen(above)) else {
            return;
        };
        let per_metre = up - centre;
        if per_metre.length() < 2.0 {
            // Seen from above, the height has no length on screen: nothing to drag.
            self.frames.curtain_height_drag = None;
            return;
        }
        let painter = grips::handle_painter(ui, rect);
        let spot = GripSpot {
            name: "curtain height grip",
            pane,
            object: top.id,
            key: (),
            drawn: centre,
            per_metre,
            colour: grips::dimension_colour(ui),
            signed: false,
            handle: true,
            label: true,
            unit: self.doc.state().unit,
        };
        let clamp = |mm: f64| clamp_height(mm);
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.curtain_height_drag,
            &spot,
            top.stored_mm,
            &clamp,
            None,
        ) {
            set_height(&mut self.doc, top.id, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn the_top_is_over_the_middle_of_the_base_at_the_height_in_millimetres() {
        let top = CurtainTop {
            id: 1,
            mid: [2000.0, 0.0, 0.0],
            base_z: 0.0,
            stored_mm: 2700.0,
        };
        // A millimetre model: the top is at 2700 units.
        assert!(close(top_at(&top, 2700.0, 1.0)[2], 2700.0));
        // A metre model: the same wall stands 2.7 units high.
        let metres = top_at(&top, 2700.0, 1000.0);
        assert!(close(metres[2], 2.7), "{metres:?}");
        assert!(close(metres[0], 2000.0), "the middle stays where it is");
    }

    #[test]
    fn a_height_is_rounded_to_steps_of_100_mm_and_never_below_one_step() {
        assert!(close(clamp_height(2750.0), 2800.0));
        assert!(close(clamp_height(2740.0), 2700.0));
        assert!(close(clamp_height(40.0), 100.0));
        assert!(close(clamp_height(-5.0), 100.0));
    }

    #[test]
    fn a_curtain_wall_on_a_path_has_its_top_grip_and_a_wall_does_not() {
        let mut doc = Document::default();
        let curtain = doc.add_opo(
            OpoObject::new(CURTAIN_TYPE)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        let found = curtain_top(&doc, curtain).expect("a curtain wall has a grip");
        assert!(close(found.mid[0], 2000.0) && close(found.base_z, 0.0));
        assert!(
            close(found.stored_mm, DEFAULT_HEIGHT),
            "no height stored: the default"
        );
        let wall = doc.add_opo(
            OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        assert_eq!(curtain_top(&doc, wall), None);
    }

    #[test]
    fn a_curtain_wall_with_no_length_has_no_grip() {
        let mut doc = Document::default();
        let curtain = doc.add_opo(
            OpoObject::new(CURTAIN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 0.0]]),
        );
        assert_eq!(curtain_top(&doc, curtain), None);
    }
}
