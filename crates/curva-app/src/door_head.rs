//! The head grip of a selected door: a square at the top of its opening, dragged up or down to set
//! its height, typed in millimetres while it is held. It works as a window's head grip does, but a
//! door has no sill, so there is only the head. The height stays between `MIN_MM` and the wall's
//! height. Dragging moves the grip by steps of 10 mm; one undo step; Escape leaves the door as it was.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::doors::DOOR_TYPE;
use curva_document::Document;
use curva_kernel::Point;
use serde_json::json;

/// The least a door may be, in millimetres.
const MIN_MM: f64 = 200.0;

/// The step a dragged or typed height is rounded to, in millimetres.
const STEP_MM: f64 = 10.0;

/// The wall's height when it has none stored, in millimetres.
const DEFAULT_WALL_MM: f64 = 3000.0;

/// A door's head grip: the base of the opening's middle, its height now, and the wall's height, all
/// in millimetres where they are lengths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DoorHead {
    pub(crate) id: u64,
    pub(crate) base: Point,
    pub(crate) stored_mm: f64,
    pub(crate) wall_mm: f64,
}

/// The head grip of a door on a wall, or None for anything else.
pub(crate) fn door_head(doc: &Document, id: u64) -> Option<DoorHead> {
    let door = doc.opo_object(id).filter(|o| o.opo_type == DOOR_TYPE)?;
    let host = door.host?;
    let unit_mm = doc.state().unit.millimetres();
    let width = crate::opening_dimensions::width_mm(door)?;
    let stored_mm = crate::opening_dimensions::height_mm(door)?;
    let ends = crate::wall_edit::corners(doc, host.wall);
    let [a, b] = ends.as_slice() else {
        return None;
    };
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length <= f64::EPSILON {
        return None;
    }
    // The opening's middle, `host.distance` from the wall's start to its left edge, in model units.
    let along = host.distance + width / (2.0 * unit_mm);
    let base = [a[0] + dx / length * along, a[1] + dy / length * along, a[2]];
    let wall_mm = doc
        .opo_object(host.wall)
        .and_then(|w| w.values.get("unconnected_height"))
        .and_then(serde_json::Value::as_f64)
        .map_or(DEFAULT_WALL_MM, |metres| metres * 1000.0);
    Some(DoorHead {
        id,
        base,
        stored_mm,
        wall_mm,
    })
}

/// A typed or dragged door height in millimetres: rounded to steps of 10 mm, kept between `MIN_MM`
/// and the wall's height.
pub(crate) fn clamp_door_mm(mm: f64, wall_mm: f64) -> f64 {
    let rounded = (mm / STEP_MM).round() * STEP_MM;
    rounded.clamp(MIN_MM, wall_mm.max(MIN_MM))
}

/// Sets a door's height, stored in metres as the door keeps it, as one undo step.
pub(crate) fn commit_door_height(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !mm.is_finite() || !doc.opo_object(id).is_some_and(|o| o.opo_type == DOOR_TYPE) {
        return false;
    }
    doc.edit_opo(id, |door| {
        door.values
            .insert("nominal_height".to_owned(), json!(mm / 1000.0));
    });
    true
}

impl Curva {
    /// Draws the head grip of the one selected door, and runs its drag.
    pub(crate) fn paint_door_head(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let head = match selected.as_slice() {
            [only] => door_head(&self.doc, *only),
            _ => None,
        };
        let Some(head) = head else {
            self.frames.door_head_drag = None;
            return;
        };
        let unit_mm = self.doc.state().unit.millimetres();
        let shown = self
            .frames
            .door_head_drag
            .as_ref()
            .filter(|d| d.is(pane, head.id, ()))
            .map_or(head.stored_mm, |d| d.now);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let at_height =
            |mm: f64| -> Point { [head.base[0], head.base[1], head.base[2] + mm / unit_mm] };
        let (Some(at), Some(up)) = (screen(at_height(shown)), screen(at_height(shown + 1000.0)))
        else {
            return;
        };
        let per_metre = up - at;
        if per_metre.length() < 2.0 {
            // Seen from above, the height has no length on screen: nothing to drag.
            self.frames.door_head_drag = None;
            return;
        }
        let painter = crate::ui_kit::clipped_painter(ui, rect);
        let spot = GripSpot {
            name: "door head",
            pane,
            object: head.id,
            key: (),
            drawn: at,
            per_metre,
            colour: theme::HANDLE,
            signed: false,
            handle: true,
            label: true,
            unit: self.doc.state().unit,
        };
        let clamp = |mm: f64| clamp_door_mm(mm, head.wall_mm);
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.door_head_drag,
            &spot,
            head.stored_mm,
            &clamp,
            None,
        ) {
            commit_door_height(&mut self.doc, head.id, now);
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
    fn a_door_height_is_rounded_to_10_mm_and_kept_between_the_least_and_the_wall() {
        assert!(close(clamp_door_mm(2105.0, 3000.0), 2110.0));
        assert!(
            close(clamp_door_mm(100.0, 3000.0), MIN_MM),
            "never below 200"
        );
        assert!(
            close(clamp_door_mm(3500.0, 3000.0), 3000.0),
            "never above the wall"
        );
    }

    #[test]
    fn a_door_height_is_stored_in_metres_and_one_undo_takes_it_back() {
        let mut doc = Document::default();
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE));
        assert!(commit_door_height(&mut doc, door, 2400.0));
        let stored = doc
            .opo_object(door)
            .and_then(|o| o.values.get("nominal_height"))
            .and_then(serde_json::Value::as_f64);
        assert_eq!(stored, Some(2.4));
        assert!(doc.undo(), "one undo takes the height back");
        let after = doc
            .opo_object(door)
            .and_then(|o| o.values.get("nominal_height"))
            .and_then(serde_json::Value::as_f64);
        assert_eq!(
            after, None,
            "the door has its own height again: none stored"
        );
    }

    #[test]
    fn only_a_door_has_a_head_grip() {
        let mut doc = Document::default();
        let window = doc.add_opo(OpoObject::new(curva_architecture::windows::WINDOW_TYPE));
        assert_eq!(door_head(&doc, window), None, "a window has its own grips");
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE));
        assert_eq!(door_head(&doc, door), None, "a door not on a wall has none");
    }
}
