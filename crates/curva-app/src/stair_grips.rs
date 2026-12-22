//! A stair's width grip: a grip on the right side of its path, dragged across the stair to set its
//! width. The width is shared evenly by the two sides, so the path stays where it is. A drag moves
//! the grip by the pointer's movement across the stair; a typed number sets the width in
//! millimetres while the grip is held. Release commits the width as one undo step, and Escape
//! keeps the stair as it was.
//!
//! Depends on the stairs of #1489 (`curva_architecture::stairs`), which main does not have yet.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::stairs::{self, PATH};
use curva_document::Document;
use curva_kernel::Point;
use serde_json::{Value, json};

/// The least a stair may be across, in millimetres.
const MIN_WIDTH_MM: f64 = 600.0;

/// Which grip of a stair: only its width for now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum StairGrip {
    Width,
}

/// A stair width grip being dragged.
pub(crate) type StairDrag = grip_drag::Drag<StairGrip>;

/// The middle of a stair's path and the unit normal on its right, in plan. None for a path with
/// no length.
fn right_side(path: &[Point]) -> Option<(Point, [f64; 2])> {
    let (a, b) = (*path.first()?, *path.last()?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if len <= f64::EPSILON {
        return None;
    }
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
    Some((mid, [dy / len, -dx / len]))
}

/// The grip's place for a width of `mm`: half the width out from the path's middle, on the right.
fn grip_at(mid: Point, normal: [f64; 2], mm: f64) -> Point {
    [
        mid[0] + normal[0] * mm / 2.0,
        mid[1] + normal[1] * mm / 2.0,
        mid[2],
    ]
}

/// Sets a stair's width, in millimetres, as one undo step, the two sides taking half each. False
/// when `id` is not a stair.
pub(crate) fn commit_width(doc: &mut Document, id: u64, mm: f64) -> bool {
    if !doc
        .opo_object(id)
        .is_some_and(|o| stairs::is_stair(&o.opo_type))
    {
        return false;
    }
    let metres = mm.max(MIN_WIDTH_MM) / 1000.0;
    doc.edit_opo(id, |stair| {
        stair.values.insert("width".to_owned(), json!(metres));
        stair
            .values
            .insert("left_width".to_owned(), json!(metres / 2.0));
        stair
            .values
            .insert("right_width".to_owned(), json!(metres / 2.0));
    });
    true
}

impl Curva {
    /// Draws the width grip of the one selected stair, and runs its drag.
    pub(crate) fn paint_stair_grips(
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
        let Some(stair) = self
            .doc
            .opo_object(id)
            .filter(|o| stairs::is_stair(&o.opo_type))
        else {
            return;
        };
        let Some((mid, normal)) = stair.inputs.get(PATH).and_then(|p| right_side(p)) else {
            return;
        };
        let stored_mm = stair
            .values
            .get("width")
            .and_then(Value::as_f64)
            .map_or(MIN_WIDTH_MM, |metres| metres * 1000.0);
        if ui.input(|i| i.key_pressed(egui::Key::Escape))
            && self
                .frames
                .stair_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
        {
            self.frames.stair_drag = None;
        }
        let shown = self
            .frames
            .stair_drag
            .as_ref()
            .filter(|d| d.is(pane, id, StairGrip::Width))
            .map_or(stored_mm, |d| d.now);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let (Some(at), Some(up)) = (
            screen(grip_at(mid, normal, shown)),
            screen(grip_at(mid, normal, shown + 1000.0)),
        ) else {
            return;
        };
        let spot = GripSpot {
            name: "stair width",
            pane,
            object: id,
            key: StairGrip::Width,
            drawn: at,
            per_metre: up - at,
            colour: theme::ACCENT,
            signed: false,
            handle: false,
            label: true,
        };
        let painter = ui.painter_at(rect);
        let clamp = |mm: f64| mm.max(MIN_WIDTH_MM);
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.stair_drag,
            &spot,
            stored_mm,
            &clamp,
            None,
        ) {
            commit_width(&mut self.doc, id, now);
        }
    }
}
