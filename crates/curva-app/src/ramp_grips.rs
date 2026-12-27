//! The grips of the one selected ramp: a grip on each point of its path. A drag moves that point in plan, and
//! the drop writes it through the ramp's checks as one undo step. A move the checks refuse keeps the last good
//! path and says why. Esc ends a drag and leaves the ramp as it was. The grips and the drag are a wall corner's,
//! so a ramp's path point is edited the way a wall's corner is.

use crate::ramp_edit::{self, Refusal};
use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_kernel::Point;

/// A drag of one point of a ramp's path.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RampDrag {
    /// The ramp whose path it is.
    pub(crate) ramp: u64,
    /// The point's place in the path.
    pub(crate) index: usize,
    /// Where the point was when the drag began, and where it is now.
    pub(crate) drag: CornerDrag,
}

/// The message that says why a path change is refused, if it has one to give.
fn refusal_message(refusal: Refusal) -> Option<Message> {
    match refusal {
        Refusal::TooSteep(percent) => Some(Message::with(
            "warn.ramp.too_steep",
            vec![format!("{percent:.1}")],
        )),
        Refusal::TurnsBack => Some(Message::new("warn.ramp.turns_back")),
        Refusal::NotARamp | Refusal::NoSuchPoint => None,
    }
}

impl Curva {
    /// The selected ramp's path points on screen, each with its ramp and place. A point being dragged is shown
    /// where the drag has it now.
    fn ramp_points(&self, pane: usize, size: [f64; 2]) -> Vec<(u64, usize, [f64; 2])> {
        let selected = self.doc.selection();
        let [ramp] = selected.as_slice() else {
            return Vec::new();
        };
        let Some(path) = ramp_edit::ramp_path(&self.doc, *ramp) else {
            return Vec::new();
        };
        let camera = self.panes[pane].camera;
        path.iter()
            .enumerate()
            .map(|(index, at)| match self.ramp_drag {
                Some(held) if held.ramp == *ramp && held.index == index => (index, held.drag.to),
                _ => (index, *at),
            })
            .filter_map(|(index, at)| camera.project(at, size).map(|s| (*ramp, index, s)))
            .collect()
    }

    /// Paints a grip on each point of the selected ramp's path.
    pub(crate) fn paint_ramp_grips(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let points: Vec<[f64; 2]> = self
            .ramp_points(pane, size)
            .into_iter()
            .map(|(_, _, s)| s)
            .collect();
        Curva::paint_wall_marks(ui, rect, &points, &[]);
    }

    /// A press on a ramp's path point starts its drag, and the drop writes the point through the ramp's checks.
    /// Returns true when it took the event.
    pub(crate) fn ramp_grip_gesture(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if let Some(mut held) = self.ramp_drag.take() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return true;
            }
            if let Some(at) = self.point_under(ui, response, pane, size, &held.drag) {
                held.drag.drag_to(at);
            }
            if response.drag_stopped() {
                let result =
                    ramp_edit::move_point(&mut self.doc, held.ramp, held.index, held.drag.to);
                if let Some(message) = result.err().and_then(refusal_message) {
                    let said = self.text.render(&message);
                    self.processor.note(said);
                }
            } else {
                self.ramp_drag = Some(held);
            }
            return true;
        }
        let press = ui.input(|i| i.pointer.press_origin());
        let local = |p: egui::Pos2| {
            let l = p - response.rect.min;
            [f64::from(l.x), f64::from(l.y)]
        };
        if response.drag_started()
            && let Some((ramp, index)) = press.and_then(|p| {
                let points = self
                    .ramp_points(pane, size)
                    .into_iter()
                    .map(|(ramp, index, s)| ((ramp, index), s));
                nearest(points, local(p))
            })
            && let Some(at) =
                ramp_edit::ramp_path(&self.doc, ramp).and_then(|path| path.get(index).copied())
        {
            self.ramp_drag = Some(RampDrag {
                ramp,
                index,
                drag: CornerDrag::start(at),
            });
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_steep_path_says_the_percent_and_a_turn_back_says_why() {
        assert!(refusal_message(Refusal::TooSteep(15.04)).is_some());
        assert!(refusal_message(Refusal::TurnsBack).is_some());
        assert!(refusal_message(Refusal::NoSuchPoint).is_none());
    }
}
