//! Sliding a selected door or window along its wall, by three grips on its base: left end, middle
//! and right end.
//!
//! A drag moves the opening along the wall: the grip follows the pointer's movement along the
//! wall, or snaps to a point on the wall's line when the snap is on. The opening stays between the
//! neighbouring openings and the wall's ends. Typing a number while the grip is held sets the
//! distance from the wall's first point to the opening's start, in millimetres; Backspace removes
//! a digit. Release commits the move as one undo step. Escape ends the drag and leaves the opening
//! where it was.

use crate::*;
use curva_architecture::doors::is_opening;
use curva_document::Document;
use curva_kernel::Point;

/// The side of the slide grip, in pixels.
const GRIP: f32 = 9.0;

/// `mm` kept between `lo` and `hi`, where `hi` is never below `lo`.
fn keep(mm: f64, lo: f64, hi: f64) -> f64 {
    mm.max(lo).min(hi.max(lo))
}

/// Where the grip goes while the pointer moves by `offset` on screen: the start, moved by the
/// movement along the wall, which is `per_metre` on screen for each 1000 mm. None for a wall with
/// no length on screen.
pub(crate) fn dragged_distance(
    start: f64,
    offset: egui::Vec2,
    per_metre: egui::Vec2,
    lo: f64,
    hi: f64,
) -> Option<f64> {
    let along = per_metre.length_sq();
    (along > f32::EPSILON).then(|| {
        keep(
            start + 1000.0 * f64::from(offset.dot(per_metre)) / f64::from(along),
            lo,
            hi,
        )
    })
}

/// Where the opening goes when its grip, `from_start` mm from the opening's left end, snaps to
/// `hit`: the grip takes the hit's place along the wall, measured from the wall's first point `a`
/// in the direction `u`.
pub(crate) fn snapped_distance(
    hit: Point,
    a: Point,
    u: [f64; 2],
    from_start: f64,
    lo: f64,
    hi: f64,
) -> f64 {
    let along = (hit[0] - a[0]) * u[0] + (hit[1] - a[1]) * u[1];
    keep(along - from_start, lo, hi)
}

/// The distance a typed number gives, kept on the wall; None when it is not a number.
pub(crate) fn typed_distance(text: &str, lo: f64, hi: f64) -> Option<f64> {
    text.parse::<f64>()
        .ok()
        .filter(|mm| mm.is_finite())
        .map(|mm| keep(mm, lo, hi))
}

/// Puts an opening at `distance` along its wall, as one undo step. False when the object is not
/// an opening in a wall.
pub(crate) fn commit_slide(doc: &mut Document, id: u64, distance: f64) -> bool {
    if !doc
        .opo_object(id)
        .is_some_and(|o| is_opening(&o.opo_type) && o.host.is_some())
    {
        return false;
    }
    doc.edit_opo(id, |o| {
        if let Some(host) = o.host.as_mut() {
            host.distance = distance;
        }
    });
    true
}

/// A slide being dragged: the opening, where it began, where it is now and what is typed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SlideDrag {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) start: f64,
    pub(crate) now: f64,
    pub(crate) offset: egui::Vec2,
    pub(crate) typed: String,
}

impl Curva {
    /// Draws the slide grip of the one selected door or window, and runs its drag. Nothing for no
    /// selection, several objects, or an object that is not an opening in a wall.
    pub(crate) fn paint_opening_slide(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            self.frames.slide_drag = None;
            return;
        };
        let id = *id;
        let Some(opening) = self.doc.opo_object(id).filter(|o| is_opening(&o.opo_type)) else {
            return;
        };
        let Some(host) = opening.host else {
            return;
        };
        let Some(width) = crate::opening_dimensions::width_mm(&self.doc, opening) else {
            return;
        };
        let ends = crate::wall_edit::corners(&self.doc, host.wall);
        let [a, b] = ends.as_slice() else {
            return;
        };
        let (a, b) = (*a, *b);
        let length = crate::wall_dimensions::plan_length(a, b);
        if length <= f64::EPSILON {
            return;
        }
        let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        let others = crate::opening_dimensions::others_in(&self.doc, host.wall, id);
        let (left, right) =
            crate::opening_dimensions::bounds(host.distance, width, &others, length);
        let (lo, hi) = (left, (right - width).max(left));

        // Escape ends a slide and leaves the opening where it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape))
            && self
                .frames
                .slide_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
        {
            self.frames.slide_drag = None;
        }
        let drag = self
            .frames
            .slide_drag
            .clone()
            .filter(|d| d.pane == pane && d.object == id);
        let shown = drag.as_ref().map_or(host.distance, |d| d.now);

        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        // The wall's own ends on screen: a wall too small shows no grips.
        if let (Some(p), Some(q)) = (screen(a), screen(b))
            && !crate::dimension_layout::shows_handles(p.distance(q))
        {
            return;
        }
        let along_wall = |d: f64| -> Point { [a[0] + u[0] * d, a[1] + u[1] * d, a[2]] };
        let centre_mm = shown + width / 2.0;
        let (Some(centre), Some(one_metre)) = (
            screen(along_wall(centre_mm)),
            screen(along_wall(centre_mm + 1000.0)),
        ) else {
            return;
        };
        // Screen movement for 1000 mm along the wall, so the pointer's movement reads as distance.
        let per_metre = one_metre - centre;
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        // Three grips along the opening's base: its left end, its middle and its right end. Each
        // one slides the opening by the same drag, as VisualARQ's base points move it.
        for (index, from_start) in [0.0, width / 2.0, width].into_iter().enumerate() {
            let Some(at) = screen(along_wall(shown + from_start)) else {
                continue;
            };
            grips::handle_square(&painter, at, GRIP);

            let key = ui.scope_id().with(("opening slide", id, index));
            let response = ui.interact(
                egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP)),
                key,
                egui::Sense::drag(),
            );
            if response.drag_started() {
                self.frames.slide_drag = Some(SlideDrag {
                    pane,
                    object: id,
                    start: host.distance,
                    now: host.distance,
                    offset: egui::Vec2::ZERO,
                    typed: String::new(),
                });
            }
            if response.dragged()
                && let Some(mut current) = self.frames.slide_drag.clone()
                && current.pane == pane
                && current.object == id
            {
                current.offset += response.drag_delta();
                if current.typed.is_empty()
                    && let Some(mm) =
                        dragged_distance(current.start, current.offset, per_metre, lo, hi)
                {
                    current.now = mm;
                }
                // A pointer on a snap point takes that point's place along the wall, as the scene's own
                // snap does. Alt turns snapping off.
                let snapping = !ui.input(|i| i.modifiers.alt);
                if let Some(cursor) = ui.input(|i| i.pointer.interact_pos()).filter(|_| snapping)
                    && current.typed.is_empty()
                {
                    let local = [
                        f64::from(cursor.x - rect.min.x),
                        f64::from(cursor.y - rect.min.y),
                    ];
                    if let Some(hit) = self.outlines.snap(camera, local, size, &self.snaps, None) {
                        current.now = snapped_distance(hit.point, a, u, from_start, lo, hi);
                    }
                }
                // Digits typed while the grip is held set the distance, and Backspace takes one away.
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
                    if let Some(mm) = typed_distance(&current.typed, lo, hi) {
                        current.now = mm;
                    }
                }
                self.frames.slide_drag = Some(current);
            }
            if response.drag_stopped()
                && let Some(done) = self.frames.slide_drag.take()
                && done.pane == pane
                && done.object == id
                && (done.now - done.start).abs() > f64::EPSILON
            {
                commit_slide(&mut self.doc, id, done.now);
            }
        }
        if let Some(drag) = self
            .frames
            .slide_drag
            .as_ref()
            .filter(|d| d.pane == pane && d.object == id)
        {
            let label = format!("Distance {:.0} mm", drag.now);
            grips::dimension_text(
                &painter,
                centre + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                &label,
                &grips::dimension_font(),
                colour,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::windows::WINDOW_TYPE;
    use curva_document::opo::{Host, OpoObject};

    fn window_in_wall(doc: &mut Document, distance: f64) -> u64 {
        let mut window = OpoObject::new(WINDOW_TYPE);
        window.host = Some(Host {
            wall: 1,
            distance,
            hinge_flipped: false,
            swing_flipped: false,
            at: None,
        });
        doc.add_opo(window)
    }

    #[test]
    fn a_drag_stops_at_a_neighbour_and_at_the_wall_end() {
        let right = dragged_distance(
            2000.0,
            egui::vec2(10_000.0, 0.0),
            egui::vec2(100.0, 0.0),
            1000.0,
            3000.0,
        );
        assert_eq!(right, Some(3000.0), "stops at the neighbour's gap");
        let left = dragged_distance(
            2000.0,
            egui::vec2(-10_000.0, 0.0),
            egui::vec2(100.0, 0.0),
            0.0,
            3000.0,
        );
        assert_eq!(left, Some(0.0), "stops at the wall's start");
    }

    #[test]
    fn a_drag_moves_by_the_pointer_along_the_wall_and_a_wall_with_no_length_does_not() {
        let moved = dragged_distance(
            2000.0,
            egui::vec2(50.0, 0.0),
            egui::vec2(100.0, 0.0),
            0.0,
            9000.0,
        );
        assert_eq!(
            moved,
            Some(3000.0),
            "50 px of 100 px per metre is half a metre"
        );
        assert_eq!(
            dragged_distance(2000.0, egui::vec2(50.0, 0.0), egui::Vec2::ZERO, 0.0, 9000.0),
            None
        );
    }

    #[test]
    fn a_snap_puts_the_grip_on_the_snap_point_whichever_grip_it_is() {
        let a = [0.0, 0.0, 0.0];
        let middle = snapped_distance([3500.0, 0.0, 0.0], a, [1.0, 0.0], 500.0, 0.0, 9000.0);
        assert!(
            (middle - 3000.0).abs() < 1e-9,
            "the middle grip: half a width back"
        );
        let left = snapped_distance([3500.0, 0.0, 0.0], a, [1.0, 0.0], 0.0, 0.0, 9000.0);
        assert!(
            (left - 3500.0).abs() < 1e-9,
            "the left grip is at the snap point"
        );
        let right = snapped_distance([3500.0, 0.0, 0.0], a, [1.0, 0.0], 1000.0, 0.0, 9000.0);
        assert!(
            (right - 2500.0).abs() < 1e-9,
            "the right grip: a width back"
        );
    }

    #[test]
    fn a_wall_drawn_the_other_way_is_read_from_its_own_first_point() {
        let a = [6000.0, 0.0, 0.0];
        let u = [-1.0, 0.0];
        let snapped = snapped_distance([2500.0, 0.0, 0.0], a, u, 500.0, 0.0, 9000.0);
        assert!(
            (snapped - 3000.0).abs() < 1e-9,
            "3500 from the first point, less half the width"
        );
    }

    #[test]
    fn a_typed_distance_is_a_number_kept_on_the_wall() {
        assert_eq!(typed_distance("2400", 0.0, 9000.0), Some(2400.0));
        assert_eq!(typed_distance("99999", 0.0, 9000.0), Some(9000.0));
        assert_eq!(typed_distance("", 0.0, 9000.0), None);
        assert_eq!(typed_distance("inf", 0.0, 9000.0), None);
    }

    #[test]
    fn a_committed_slide_is_one_undo_step_back_to_where_it_began() {
        let mut doc = Document::default();
        let id = window_in_wall(&mut doc, 2000.0);
        assert!(commit_slide(&mut doc, id, 3500.0));
        assert_eq!(
            doc.opo_object(id).and_then(|o| o.host).map(|h| h.distance),
            Some(3500.0)
        );
        assert!(doc.undo());
        assert_eq!(
            doc.opo_object(id).and_then(|o| o.host).map(|h| h.distance),
            Some(2000.0)
        );
    }

    #[test]
    fn only_an_opening_in_a_wall_is_slid() {
        let mut doc = Document::default();
        let plain = doc.add_opo(OpoObject::new(WINDOW_TYPE));
        assert!(!commit_slide(&mut doc, plain, 3000.0));
    }
}
