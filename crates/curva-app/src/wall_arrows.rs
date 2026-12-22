//! The arrows of a selected wall that VisualARQ gives it and Curva did not have: a side arrow at
//! each end, which makes the wall longer or shorter without turning it, and a down arrow at the
//! foot, which lifts or lowers the wall from its level (its `base_offset`).
//!
//! A side arrow drag changes the length through the same setter as the length in the size rows,
//! so the wall stays on its line. The down arrow sets the base offset in millimetres, and a base
//! pulled below its level goes negative. A drag moves an arrow by the pointer's movement along its
//! direction; a typed number sets the length or the base in millimetres while the arrow is held.
//! Release is one undo step, and Escape keeps the wall as it was.

use crate::*;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_kernel::Point;
use serde_json::Value;

/// The side of an arrow's square, in pixels.
const ARROW: f32 = 9.0;
/// How close a shown point may be to an arrow before the arrow steps aside, and how far it steps.
const ARROW_CLEAR: f32 = 10.0;
const ARROW_STEP: f32 = 14.0;

/// How far a side arrow stands beyond the wall end, in millimetres.
const ARROW_OFFSET_MM: f64 = 300.0;

/// The shortest a wall may be made by its side arrow, in millimetres.
pub(crate) const MIN_LENGTH_MM: f64 = 100.0;

/// The wall's height when it has none stored, in millimetres.
const DEFAULT_WALL_MM: f64 = 3000.0;

/// Which arrow is being dragged: a side arrow at the start (`0`) or the end (`1`) of the wall, or
/// the down arrow at its foot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrow {
    Side(usize),
    Down,
}

/// An arrow being dragged: the wall, the arrow, the value it began at and the value now, the
/// pointer's movement so far and what is typed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ArrowDrag {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) arrow: Arrow,
    pub(crate) start: f64,
    pub(crate) now: f64,
    pub(crate) offset: egui::Vec2,
    pub(crate) typed: String,
}

/// The wall's geometry in millimetres: its two ends, the unit direction along it, its length, its
/// base offset and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    a: Point,
    b: Point,
    u: [f64; 2],
    length: f64,
    base: f64,
    height: f64,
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
    })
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
        let painter = ui.painter_at(rect);
        // The shown points of this wall, where its arrows must step aside from.
        let taken: Vec<egui::Pos2> = self
            .doc
            .shown_grips()
            .into_iter()
            .filter(|((owner, _), _)| *owner == id)
            .filter_map(|(_, p)| screen(p))
            .collect();
        for arrow in [Arrow::Side(0), Arrow::Side(1), Arrow::Down] {
            // Where the arrow stands in the plan and height, and how far 1000 mm of its movement
            // is on screen: outward for a side arrow, down for the down arrow.
            let (here, dir): (Point, Point) = match arrow {
                Arrow::Side(end) => {
                    let (anchor, dir) = if end == 0 {
                        (span.a, [-span.u[0], -span.u[1], 0.0])
                    } else {
                        (span.b, [span.u[0], span.u[1], 0.0])
                    };
                    let z = span.base + span.height / 2.0;
                    let at = |d: f64| -> Point {
                        [
                            anchor[0] + dir[0] * d,
                            anchor[1] + dir[1] * d,
                            anchor[2] + z,
                        ]
                    };
                    (at(ARROW_OFFSET_MM), at(ARROW_OFFSET_MM + 1000.0))
                }
                Arrow::Down => {
                    let mid = [
                        span.a[0] + span.u[0] * span.length / 2.0,
                        span.a[1] + span.u[1] * span.length / 2.0,
                        span.a[2] + span.base,
                    ];
                    (mid, [mid[0], mid[1], mid[2] - 1000.0])
                }
            };
            let start = start_value(arrow, span);
            let (Some(at), Some(beyond)) = (screen(here), screen(dir)) else {
                continue;
            };
            let per_metre = beyond - at;
            let drawn = step_aside(at, &taken);
            let square = egui::Rect::from_center_size(drawn, egui::Vec2::splat(ARROW));
            painter.rect_filled(square, 0.0, theme::ACCENT);
            let key = ui.scope_id().with(("wall arrow", id, format!("{arrow:?}")));
            let response = ui.interact(square.expand(4.0), key, egui::Sense::drag());
            if response.drag_started() {
                self.frames.arrow_drag = Some(ArrowDrag {
                    pane,
                    object: id,
                    arrow,
                    start,
                    now: start,
                    offset: egui::Vec2::ZERO,
                    typed: String::new(),
                });
            }
            if response.dragged()
                && let Some(mut current) = self.frames.arrow_drag.clone()
                && current.pane == pane
                && current.object == id
                && current.arrow == arrow
            {
                current.offset += response.drag_delta();
                if current.typed.is_empty()
                    && let Some(mm) = crate::window_sill_head::dragged_mm(current.offset, per_metre)
                {
                    current.now = match arrow {
                        // Outward is the way the arrow points, so pulling it out lengthens.
                        Arrow::Side(_) => length_after(start, mm),
                        // Down is the way the arrow points, so pulling it down lowers the base.
                        Arrow::Down => base_after(start, -mm),
                    };
                }
                let typed = ui.input(|i| {
                    let mut text = current.typed.clone();
                    for event in &i.events {
                        match event {
                            egui::Event::Text(s) => {
                                text.extend(
                                    s.chars()
                                        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-'),
                                );
                            }
                            egui::Event::Key {
                                key: egui::Key::Backspace,
                                pressed: true,
                                ..
                            } => {
                                text.pop();
                            }
                            _ => {}
                        }
                    }
                    text
                });
                if typed != current.typed {
                    current.typed = typed;
                    if let Ok(mm) = current.typed.parse::<f64>()
                        && mm.is_finite()
                    {
                        current.now = match arrow {
                            Arrow::Side(_) => length_after(mm, 0.0),
                            Arrow::Down => base_after(mm, 0.0),
                        };
                    }
                }
                self.frames.arrow_drag = Some(current);
            }
            if response.drag_stopped()
                && self
                    .frames
                    .arrow_drag
                    .as_ref()
                    .is_some_and(|d| d.pane == pane && d.object == id && d.arrow == arrow)
                && let Some(done) = self.frames.arrow_drag.take()
                && (done.now - done.start).abs() > f64::EPSILON
            {
                match arrow {
                    Arrow::Side(end) => {
                        crate::size_dimensions::set_wall_length(&mut self.doc, id, done.now, end);
                    }
                    Arrow::Down => {
                        crate::panels::opo_properties::set_wall_base_offset(
                            &mut self.doc,
                            id,
                            done.now,
                        );
                    }
                }
            }
            if let Some(drag) = self
                .frames
                .arrow_drag
                .as_ref()
                .filter(|d| d.pane == pane && d.object == id && d.arrow == arrow)
            {
                painter.text(
                    drawn + egui::vec2(10.0, -10.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("{:.0} mm", drag.now),
                    egui::FontId::proportional(12.0),
                    theme::ACCENT,
                );
            }
        }
    }
}

/// The value an arrow starts from: the wall's length for a side arrow, its base offset for the
/// down arrow.
fn start_value(arrow: Arrow, span: Span) -> f64 {
    match arrow {
        Arrow::Side(_) => span.length,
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
