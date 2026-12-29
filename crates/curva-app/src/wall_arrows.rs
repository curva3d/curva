//! The arrows of a selected wall that VisualARQ gives it and Curva did not have: a side arrow at
//! each end, which makes the wall longer or shorter without turning it, and a down arrow at the
//! foot, which lifts or lowers the wall from its level (its `base_offset`).
//!
//! A side arrow drag changes the length through the same setter as the length in the size rows,
//! so the wall stays on its line. The down arrow sets the base offset in millimetres, and a base
//! pulled below its level goes negative. A drag moves an arrow by the pointer's movement along its
//! direction; a typed number sets the length or the base in millimetres while the arrow is held.
//! Release is one undo step, and Escape keeps the wall as it was.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_kernel::Point;
use serde_json::Value;

/// How far a side arrow stands beyond the wall end, in millimetres.
const ARROW_OFFSET_MM: f64 = 300.0;

/// The shortest a wall may be made by its side arrow, in millimetres.
pub(crate) const MIN_LENGTH_MM: f64 = 100.0;

/// The wall's height when it has none stored, in millimetres.
const DEFAULT_WALL_MM: f64 = 3000.0;

/// How close a shown point may be to an arrow before the arrow steps aside, and how far it steps.
use crate::ui_kit::ARROW_CLEAR;
use crate::ui_kit::ARROW_STEP;

/// Which arrow is being dragged: a side arrow at the start (`0`) or the end (`1`) of the wall, or
/// the down arrow at its foot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Arrow {
    Side(usize),
    Down,
}

/// An arrow being dragged: the wall, the arrow, the value it began at and the value now, the
/// pointer's movement so far and what is typed.
pub(crate) type ArrowDrag = crate::grip_drag::Drag<Arrow>;

/// The wall's geometry in millimetres: its two ends, the unit direction along it, its length, its
/// base offset and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    a: Point,
    b: Point,
    u: [f64; 2],
    /// The plan length, in the model's own units.
    length: f64,
    /// The base and the height, in millimetres.
    base: f64,
    height: f64,
    /// The model's unit in millimetres: a millimetre length is this many model units times one.
    unit_mm: f64,
}

/// Where an arrow is drawn: moved to the right in steps until it is clear of the shown points of its
/// object, so that it does not sit on top of a point it would be picked with. The drag itself is
/// measured from where the arrow is, so it still moves with the pointer.
pub(crate) fn step_aside(at: egui::Pos2, taken: &[egui::Pos2]) -> egui::Pos2 {
    let mut spot = at;
    for _ in 0..4 {
        if taken.iter().all(|p| p.distance(spot) > ARROW_CLEAR) {
            break;
        }
        spot.x += ARROW_STEP;
    }
    spot
}

/// A side length for a drag of `delta` mm from `start`, kept above `MIN_LENGTH_MM`.
pub(crate) fn length_after(start: f64, delta: f64) -> f64 {
    (start + delta).max(MIN_LENGTH_MM)
}

/// A base offset for a drag of `delta` mm from `start`. A base below its level is allowed.
pub(crate) fn base_after(start: f64, delta: f64) -> f64 {
    start + delta
}

/// Reads the wall's span from the document; None for anything but a wall with a length.
fn span_of(doc: &Document, id: u64) -> Option<Span> {
    let wall = doc.opo_object(id).filter(|o| o.opo_type == WALL_TYPE)?;
    let ends = crate::wall_edit::corners(doc, id);
    let [a, b] = ends.as_slice() else {
        return None;
    };
    let length = crate::wall_dimensions::plan_length(*a, *b);
    if length <= f64::EPSILON {
        return None;
    }
    let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
    let base = wall
        .values
        .get("base_offset")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        * 1000.0;
    let height = wall
        .values
        .get("unconnected_height")
        .and_then(Value::as_f64)
        .map_or(DEFAULT_WALL_MM, |m| m * 1000.0);
    Some(Span {
        a: *a,
        b: *b,
        u,
        length,
        base,
        height,
        unit_mm: doc.state().unit.millimetres(),
    })
}

/// Where an arrow stands in the plan and height, and the point 1000 mm along its direction: outward
/// for a side arrow, down for the down arrow.
fn arrow_places(arrow: Arrow, span: Span) -> (Point, Point) {
    match arrow {
        Arrow::Side(end) => {
            let (anchor, dir) = if end == 0 {
                (span.a, [-span.u[0], -span.u[1], 0.0])
            } else {
                (span.b, [span.u[0], span.u[1], 0.0])
            };
            // The offsets are millimetres; the points are in the model's own units.
            let per_mm = 1.0 / span.unit_mm;
            let z = (span.base + span.height / 2.0) * per_mm;
            let at = |mm: f64| -> Point {
                [
                    anchor[0] + dir[0] * mm * per_mm,
                    anchor[1] + dir[1] * mm * per_mm,
                    anchor[2] + z,
                ]
            };
            (at(ARROW_OFFSET_MM), at(ARROW_OFFSET_MM + 1000.0))
        }
        Arrow::Down => {
            let mid = [
                span.a[0] + span.u[0] * span.length / 2.0,
                span.a[1] + span.u[1] * span.length / 2.0,
                span.a[2] + span.base / span.unit_mm,
            ];
            (mid, [mid[0], mid[1], mid[2] - 1000.0 / span.unit_mm])
        }
    }
}

impl Curva {
    /// Draws the side arrows and the down arrow of the one selected wall, and runs their drags.
    pub(crate) fn paint_wall_arrows(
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
        let Some(span) = span_of(&self.doc, id) else {
            return;
        };
        // Escape ends a drag and keeps the wall as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape))
            && self
                .frames
                .arrow_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
        {
            self.frames.arrow_drag = None;
        }
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let painter = crate::ui_kit::clipped_painter(ui, rect);
        // The shown points of this wall, where its arrows must step aside from.
        let taken = crate::window_sill_head::taken_points(&self.doc, id, &screen);
        for arrow in [Arrow::Side(0), Arrow::Side(1), Arrow::Down] {
            let (here, beyond) = arrow_places(arrow, span);
            let (Some(at), Some(far)) = (screen(here), screen(beyond)) else {
                continue;
            };
            // A drag reads the pointer along this direction. The down arrow is read the other way
            // round, so pulling it down lowers the base as it always has.
            let per_metre = arrow_direction(arrow, at, far);
            let spot = GripSpot {
                name: "wall arrow",
                pane,
                object: id,
                key: arrow,
                drawn: step_aside(at, &taken),
                per_metre,
                colour: theme::HANDLE,
                signed: true,
                handle: false,
                label: true,
                unit: curva_document::Unit::Millimetres,
            };
            let start = start_value(arrow, span);
            let clamp = arrow_clamp(arrow);
            if let Some(now) = grip_drag::run_grip(
                ui,
                &painter,
                &mut self.frames.arrow_drag,
                &spot,
                start,
                &clamp,
                None,
            ) {
                match arrow {
                    Arrow::Side(end) => {
                        crate::size_dimensions::set_wall_length(&mut self.doc, id, now, end);
                    }
                    Arrow::Down => {
                        crate::panels::opo_properties::set_wall_base_offset(&mut self.doc, id, now);
                    }
                }
            }
        }
    }
}

/// The screen direction a drag of an arrow reads: `at` to `far` for a side arrow, the reverse for the
/// down arrow.
fn arrow_direction(arrow: Arrow, at: egui::Pos2, far: egui::Pos2) -> egui::Vec2 {
    match arrow {
        Arrow::Side(_) => far - at,
        Arrow::Down => at - far,
    }
}

/// The value an arrow may be dragged to: a side length stays above its minimum, a base may go
/// below its level.
fn arrow_clamp(arrow: Arrow) -> impl Fn(f64) -> f64 {
    move |mm: f64| match arrow {
        Arrow::Side(_) => length_after(mm, 0.0),
        Arrow::Down => base_after(mm, 0.0),
    }
}

/// The value an arrow starts from: the wall's length for a side arrow, its base offset for the
/// down arrow.
fn start_value(arrow: Arrow, span: Span) -> f64 {
    match arrow {
        // A side arrow drags a length in millimetres, as its setter takes it.
        Arrow::Side(_) => span.length * span.unit_mm,
        Arrow::Down => span.base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;

    #[test]
    fn a_side_arrow_keeps_the_wall_at_least_100_mm_long() {
        assert_eq!(length_after(6000.0, 500.0), 6500.0);
        assert_eq!(length_after(6000.0, -10_000.0), MIN_LENGTH_MM);
    }

    #[test]
    fn a_base_pulled_down_goes_below_its_level() {
        assert_eq!(base_after(0.0, -300.0), -300.0);
        assert_eq!(base_after(-300.0, 300.0), 0.0);
    }

    #[test]
    fn the_down_arrow_sets_the_base_offset_in_metres_and_a_base_below_the_level_is_kept() {
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new(WALL_TYPE));
        assert!(crate::panels::opo_properties::set_wall_base_offset(
            &mut doc, wall, -300.0
        ));
        let stored = doc
            .opo_object(wall)
            .and_then(|o| o.values.get("base_offset"))
            .and_then(Value::as_f64);
        assert_eq!(stored, Some(-0.3));
    }

    #[test]
    fn a_wall_with_no_length_has_no_span() {
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new(WALL_TYPE));
        assert_eq!(span_of(&doc, wall), None);
    }
}
