//! Moving a selected window's sill and head by two grips, one at each end of its opening.
//!
//! The sill grip sets the sill height and keeps the head where it is; the head grip sets the head
//! and keeps the sill. Both stay within the wall: the sill is never below the floor, the head never
//! above the wall, and the opening is never shorter than `MIN_MM`. A drag moves a grip by the
//! pointer's movement up or down the wall; a typed number sets its height in millimetres while the
//! grip is held. Release commits both values as one undo step, and Escape keeps the window as it
//! was. The values are the window's own `sill_height` and `height`, which the 3D window already
//! reads.

use crate::*;
use curva_architecture::doors::is_opening;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;
use curva_kernel::Point;
use serde_json::json;

/// The side of a sill or head grip, in pixels.
const GRIP: f32 = 9.0;

/// The least an opening may be, sill to head, in millimetres.
pub(crate) const MIN_MM: f64 = 50.0;

/// The wall's height when it has none stored, in millimetres.
const DEFAULT_WALL_MM: f64 = 3000.0;

/// Which end of the opening a grip is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grip {
    Sill,
    Head,
}

/// A grip being dragged: the window, which grip, the height it began at and the height now, the
/// pointer's movement so far and what is typed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SillDrag {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) grip: Grip,
    pub(crate) start: f64,
    pub(crate) now: f64,
    pub(crate) offset: egui::Vec2,
    pub(crate) typed: String,
}

/// The sill and head of a window in millimetres, with its wall's height.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    sill: f64,
    head: f64,
    wall: f64,
}

/// Where a sill goes when it is dragged to `mm`: at least the floor, and at most `MIN_MM` below
/// the head.
pub(crate) fn sill_at(mm: f64, head: f64) -> f64 {
    mm.max(0.0).min((head - MIN_MM).max(0.0))
}

/// Where a head goes when it is dragged to `mm`: at least `MIN_MM` above the sill, and at most the
/// wall's height.
pub(crate) fn head_at(mm: f64, sill: f64, wall: f64) -> f64 {
    let low = sill + MIN_MM;
    mm.max(low).min(wall.max(low))
}

/// The movement in millimetres a drag makes up the wall: the pointer's movement along `per_metre`,
/// the screen movement of 1000 mm up. None when the window has no height on screen.
pub(crate) fn dragged_mm(offset: egui::Vec2, per_metre: egui::Vec2) -> Option<f64> {
    let along = per_metre.length_sq();
    (along > f32::EPSILON).then(|| 1000.0 * f64::from(offset.dot(per_metre)) / f64::from(along))
}

/// A typed height in millimetres; None when it is not a number.
pub(crate) fn typed_mm(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|mm| mm.is_finite())
}

/// Sets a window's sill and head, in millimetres, as one undo step. False when `id` is not a
/// window in a wall, or the sill is not below the head.
pub(crate) fn commit_sill_head(doc: &mut Document, id: u64, sill: f64, head: f64) -> bool {
    if !doc
        .opo_object(id)
        .is_some_and(|o| o.opo_type == WINDOW_TYPE && o.host.is_some())
        || !(sill.is_finite() && head.is_finite() && head > sill)
    {
        return false;
    }
    doc.edit_opo(id, |o| {
        o.values
            .insert("sill_height".to_owned(), json!(sill / 1000.0));
        o.values
            .insert("height".to_owned(), json!((head - sill) / 1000.0));
    });
    true
}

/// The window's span, the centre of its opening along the wall and the wall's end, in plan and
/// height. None for anything else.
fn grip_frame(doc: &Document, id: u64) -> Option<(Point, [f64; 2], Span)> {
    let window = doc
        .opo_object(id)
        .filter(|o| o.opo_type == WINDOW_TYPE && is_opening(&o.opo_type))?;
    let host = window.host?;
    let width = crate::opening_dimensions::width_mm(doc, window)?;
    let sill = crate::opening_dimensions::sill_mm(window)?;
    let head = sill + crate::opening_dimensions::height_mm(doc, window)?;
    let ends = crate::wall_edit::corners(doc, host.wall);
    let [a, b] = ends.as_slice() else {
        return None;
    };
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length <= f64::EPSILON {
        return None;
    }
    let u = [dx / length, dy / length];
    let along = host.distance + width / 2.0;
    let base = [a[0] + u[0] * along, a[1] + u[1] * along, a[2]];
    let wall = doc
        .opo_object(host.wall)
        .and_then(|w| w.values.get("unconnected_height"))
        .and_then(serde_json::Value::as_f64)
        .map_or(DEFAULT_WALL_MM, |m| m * 1000.0);
    Some((base, u, Span { sill, head, wall }))
}

impl Curva {
    /// Draws the sill and head grips of the one selected window, and runs their drags.
    pub(crate) fn paint_sill_head(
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
        let Some((base, _u, span)) = grip_frame(&self.doc, id) else {
            return;
        };
        // Escape ends a drag and keeps the window as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape))
            && self
                .frames
                .sill_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
        {
            self.frames.sill_drag = None;
        }
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let at_height = |mm: f64| -> Point { [base[0], base[1], base[2] + mm] };
        // The shown points of this window, where its grips must step aside from.
        let taken: Vec<egui::Pos2> = self
            .doc
            .shown_grips()
            .into_iter()
            .filter(|((owner, _), _)| *owner == id)
            .filter_map(|(_, p)| screen(p))
            .collect();
        let painter = ui.painter_at(rect);
        let colour = theme::ACCENT;

        for grip in [Grip::Sill, Grip::Head] {
            let shown = self
                .frames
                .sill_drag
                .as_ref()
                .filter(|d| d.pane == pane && d.object == id && d.grip == grip)
                .map_or(
                    match grip {
                        Grip::Sill => span.sill,
                        Grip::Head => span.head,
                    },
                    |d| d.now,
                );
            let (Some(at), Some(up)) =
                (screen(at_height(shown)), screen(at_height(shown + 1000.0)))
            else {
                continue;
            };
            // A sill at the floor sits a little above its own place, so that it can be picked beside the
            // base grip; a sill raised from the floor stays exactly where it is.
            let at = if grip == Grip::Sill && span.sill < 50.0 {
                at + egui::vec2(0.0, -12.0)
            } else {
                at
            };
            let per_metre = up - at;
            let drawn = crate::wall_arrows::step_aside(at, &taken);
            let square = egui::Rect::from_center_size(drawn, egui::Vec2::splat(GRIP));
            painter.rect_filled(square, 0.0, colour);
            let key = ui
                .scope_id()
                .with(("window sill head", id, grip == Grip::Head));
            let response = ui.interact(square.expand(4.0), key, egui::Sense::drag());
            let start = match grip {
                Grip::Sill => span.sill,
                Grip::Head => span.head,
            };
            if response.drag_started() {
                self.frames.sill_drag = Some(SillDrag {
                    pane,
                    object: id,
                    grip,
                    start,
                    now: start,
                    offset: egui::Vec2::ZERO,
                    typed: String::new(),
                });
            }
            if response.dragged()
                && let Some(mut current) = self.frames.sill_drag.clone()
                && current.pane == pane
                && current.object == id
                && current.grip == grip
            {
                current.offset += response.drag_delta();
                if current.typed.is_empty()
                    && let Some(mm) = dragged_mm(current.offset, per_metre)
                {
                    current.now = clamp_for(grip, start + mm, span);
                }
                let typed = ui.input(|i| {
                    let mut text = current.typed.clone();
                    for event in &i.events {
                        match event {
                            egui::Event::Text(s) => {
                                text.extend(s.chars().filter(|c| c.is_ascii_digit() || *c == '.'));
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
                    if let Some(mm) = typed_mm(&current.typed) {
                        current.now = clamp_for(grip, mm, span);
                    }
                }
                self.frames.sill_drag = Some(current);
            }
            if response.drag_stopped()
                && self
                    .frames
                    .sill_drag
                    .as_ref()
                    .is_some_and(|d| d.pane == pane && d.object == id && d.grip == grip)
                && let Some(done) = self.frames.sill_drag.take()
                && (done.now - done.start).abs() > f64::EPSILON
            {
                let (sill, head) = match grip {
                    Grip::Sill => (done.now, span.head),
                    Grip::Head => (span.sill, done.now),
                };
                commit_sill_head(&mut self.doc, id, sill, head);
            }
            if let Some(drag) = self
                .frames
                .sill_drag
                .as_ref()
                .filter(|d| d.pane == pane && d.object == id && d.grip == grip)
            {
                painter.text(
                    drawn + egui::vec2(10.0, -10.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("{:.0} mm", drag.now),
                    egui::FontId::proportional(12.0),
                    colour,
                );
            }
        }
    }
}

/// The height a grip goes to, kept within the wall, given the other end stays where it is.
fn clamp_for(grip: Grip, mm: f64, span: Span) -> f64 {
    match grip {
        Grip::Sill => sill_at(mm, span.head),
        Grip::Head => head_at(mm, span.sill, span.wall),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::{Host, OpoObject};

    fn span() -> Span {
        Span {
            sill: 900.0,
            head: 2250.0,
            wall: 3000.0,
        }
    }

    #[test]
    fn the_sill_stays_above_the_floor_and_below_the_head() {
        assert_eq!(sill_at(-200.0, 2250.0), 0.0, "not below the floor");
        assert_eq!(sill_at(1200.0, 2250.0), 1200.0);
        assert_eq!(
            sill_at(2500.0, 2250.0),
            2200.0,
            "MIN_MM below the head at most"
        );
    }

    #[test]
    fn the_head_stays_above_the_sill_and_below_the_wall() {
        assert_eq!(
            head_at(100.0, 900.0, 3000.0),
            950.0,
            "MIN_MM above the sill at least"
        );
        assert_eq!(head_at(3500.0, 900.0, 3000.0), 3000.0, "not above the wall");
        assert_eq!(head_at(2400.0, 900.0, 3000.0), 2400.0);
    }

    #[test]
    fn a_drag_up_the_wall_moves_the_grip_by_the_pointers_movement() {
        // 50 px of 100 px per metre is half a metre.
        let mm = dragged_mm(egui::vec2(0.0, -50.0), egui::vec2(0.0, -100.0)).expect("a height");
        assert!((mm - 500.0).abs() < 1e-9);
        assert_eq!(dragged_mm(egui::vec2(0.0, 1.0), egui::Vec2::ZERO), None);
    }

    #[test]
    fn a_typed_height_is_in_millimetres_and_a_word_is_none() {
        assert_eq!(typed_mm("1200"), Some(1200.0));
        assert_eq!(typed_mm("1e400"), None, "infinite is not a height");
        assert_eq!(typed_mm("tall"), None);
    }

    #[test]
    fn the_sill_grip_keeps_the_head_and_the_head_grip_keeps_the_sill() {
        let mut doc = Document::default();
        let mut window = OpoObject::new(WINDOW_TYPE);
        window.values.insert("sill_height".to_owned(), json!(0.9));
        window.values.insert("height".to_owned(), json!(1.35));
        window.host = Some(Host {
            wall: 1,
            distance: 1000.0,
            hinge_flipped: false,
            swing_flipped: false,
            at: None,
        });
        let id = doc.add_opo(window);
        // The sill moves to 1200 mm: the head stays at 2250 mm.
        assert!(commit_sill_head(&mut doc, id, 1200.0, 2250.0));
        let o = doc.opo_object(id).expect("the window");
        assert!((o.values["sill_height"].as_f64().expect("sill") - 1.2).abs() < 1e-9);
        assert!((o.values["height"].as_f64().expect("height") - 1.05).abs() < 1e-9);
        assert!(doc.undo(), "both values are one undo step");
        let o = doc.opo_object(id).expect("the window");
        assert!((o.values["sill_height"].as_f64().expect("sill") - 0.9).abs() < 1e-9);
        assert!((o.values["height"].as_f64().expect("height") - 1.35).abs() < 1e-9);
    }

    #[test]
    fn clamping_follows_the_grip_and_the_other_end_stays() {
        assert_eq!(clamp_for(Grip::Sill, 2400.0, span()), 2200.0);
        assert_eq!(clamp_for(Grip::Head, 5000.0, span()), 3000.0);
        assert_eq!(clamp_for(Grip::Head, 1000.0, span()), 1000.0);
    }
}
