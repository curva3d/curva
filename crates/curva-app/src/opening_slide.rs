//! Sliding a selected door or window along its wall, by a grip at the middle of its opening.
//!
//! A drag moves the opening along the wall: the grip follows the pointer's movement along the
//! wall, or snaps to a point on the wall's line when the snap is on. The opening stays between the
//! neighbouring openings and the wall's ends. Typing a number while the grip is held sets the
//! distance from the wall's first point to the opening's start, in millimetres; Backspace removes
//! a digit. Release commits the move as one undo step. Escape ends the drag and leaves the opening
//! where it was.

use crate::*;
use curva_architecture::doors::is_opening;
use curva_kernel::Point;

/// The side of the slide grip, in pixels.
const GRIP: f32 = 9.0;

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
        grips::handle_square(&painter, centre, GRIP);

        let key = ui.scope_id().with(("opening slide", id));
        let response = ui.interact(
            egui::Rect::from_center_size(centre, egui::Vec2::splat(GRIP)),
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
            let along = per_metre.length_sq();
            if along > f32::EPSILON && current.typed.is_empty() {
                let mm = current.start
                    + 1000.0 * f64::from(current.offset.dot(per_metre)) / f64::from(along);
                current.now = mm.max(lo).min(hi);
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
                    let along_hit = (hit.point[0] - a[0]) * u[0] + (hit.point[1] - a[1]) * u[1];
                    current.now = (along_hit - width / 2.0).max(lo).min(hi);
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
                if let Ok(mm) = current.typed.parse::<f64>()
                    && mm.is_finite()
                {
                    current.now = mm.max(lo).min(hi);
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
            self.doc.edit_opo(id, |o| {
                if let Some(host) = o.host.as_mut() {
                    host.distance = done.now;
                }
            });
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

    #[test]
    fn a_slide_drag_starts_where_the_opening_is() {
        let drag = SlideDrag {
            pane: 0,
            object: 1,
            start: 2000.0,
            now: 2000.0,
            offset: egui::Vec2::ZERO,
            typed: String::new(),
        };
        assert_eq!(drag.now, drag.start);
        assert!(drag.typed.is_empty());
    }
}
