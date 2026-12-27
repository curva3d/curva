//! The grips of the one selected ramp, on its path: a grip on each point (a corner or an end), on the middle of
//! each flight (dragged sideways, so the flight slides with its ends), and one on the right edge of the middle
//! flight (dragged, it sets the width from the right side). A drag shows the grip where the pointer has it. The
//! drop writes the change through the ramp's checks as one undo step. A change the checks refuse keeps the last
//! good path and says why. Esc ends a drag and leaves the ramp as it was.

use crate::ramp_edit::{self, Refusal};
use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_architecture::ramp_object;
use curva_kernel::Point;

/// What a ramp grip does when dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GripKind {
    /// A point of the path, moved in plan.
    Point,
    /// A flight of the path, slid sideways with its ends.
    Flight,
    /// The right edge of a flight, which sets the width from the right side.
    Width,
}

/// A drag of one ramp grip.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RampDrag {
    /// The ramp whose path it is.
    pub(crate) ramp: u64,
    /// The grip's place: a point's index, or the flight that starts at that index.
    pub(crate) index: usize,
    /// What the grip does.
    pub(crate) kind: GripKind,
    /// Where the grip was when the drag began, and where it is now.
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

/// The middle of the flight from `a` to `b`, in plan.
fn midpoint(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]]
}

/// The unit normal on the right of the flight that starts at `leg`, in plan: the side a right-hand grip is on.
fn right_normal(path: &[Point], leg: usize) -> Option<[f64; 2]> {
    let (a, b) = (path.get(leg)?, path.get(leg + 1)?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    (length > 0.0).then(|| [dy / length, -dx / length])
}

/// The flight that a width grip sits on: the middle one of the path.
fn middle_leg(path: &[Point]) -> Option<usize> {
    (path.len() >= 2).then(|| (path.len() - 1) / 2)
}

impl Curva {
    /// The selected ramp and its path, when exactly one ramp is selected.
    fn selected_ramp_path(&self) -> Option<(u64, Vec<Point>)> {
        let selected = self.doc.selection();
        let [ramp] = selected.as_slice() else {
            return None;
        };
        Some((*ramp, ramp_edit::ramp_path(&self.doc, *ramp)?))
    }

    /// The grips of the selected ramp, in model units, each with its kind and place. A grip being dragged is at
    /// the pointer's place.
    fn ramp_grips_at(&self) -> Vec<(GripKind, usize, Point)> {
        let Some((ramp, path)) = self.selected_ramp_path() else {
            return Vec::new();
        };
        let held = self.ramp_drag.filter(|d| d.ramp == ramp);
        let mut grips: Vec<(GripKind, usize, Point)> = path
            .iter()
            .enumerate()
            .map(|(index, at)| (GripKind::Point, index, *at))
            .collect();
        for leg in 0..path.len().saturating_sub(1) {
            grips.push((GripKind::Flight, leg, midpoint(path[leg], path[leg + 1])));
        }
        if let Some(leg) = middle_leg(&path) {
            let unit = self.doc.state().unit.millimetres();
            let width = self.width_model(ramp, unit);
            let mid = midpoint(path[leg], path[leg + 1]);
            if let Some(n) = right_normal(&path, leg) {
                let at = [
                    mid[0] + n[0] * width / 2.0,
                    mid[1] + n[1] * width / 2.0,
                    mid[2],
                ];
                grips.push((GripKind::Width, leg, at));
            }
        }
        grips
            .into_iter()
            .map(|(kind, index, at)| match held {
                Some(h) if h.kind == kind && h.index == index => (kind, index, h.drag.to),
                _ => (kind, index, at),
            })
            .collect()
    }

    /// The ramp's width in model units, from its values (stored in millimetres).
    fn width_model(&self, ramp: u64, unit: f64) -> f64 {
        self.doc
            .opo_object(ramp)
            .and_then(|o| ramp_object::number(&o.values, "width"))
            .unwrap_or(0.0)
            / unit
    }

    /// Paints the grips of the selected ramp: points and the width grip with the wall corners, the flights with
    /// the arrows.
    pub(crate) fn paint_ramp_grips(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let camera = self.panes[pane].camera;
        let (mut corners, mut arrows) = (Vec::new(), Vec::new());
        for (kind, _, at) in self.ramp_grips_at() {
            let Some(s) = camera.project(at, size) else {
                continue;
            };
            match kind {
                GripKind::Flight => arrows.push(s),
                GripKind::Point | GripKind::Width => corners.push(s),
            }
        }
        Curva::paint_wall_marks(ui, rect, &corners, &arrows);
    }

    /// The grip under a screen point, within reach: a point first, then a flight, then the width grip.
    fn ramp_grip_at(&self, pane: usize, size: [f64; 2], at: [f64; 2]) -> Option<RampDrag> {
        let camera = self.panes[pane].camera;
        let (ramp, path) = self.selected_ramp_path()?;
        let items = self
            .ramp_grips_at()
            .into_iter()
            .filter_map(|(kind, index, p)| camera.project(p, size).map(|s| ((kind, index, p), s)));
        let (kind, index, _) = nearest(items, at)?;
        let start = match kind {
            GripKind::Point => path[index],
            GripKind::Flight => midpoint(path[index], path[index + 1]),
            GripKind::Width => {
                let mid = midpoint(path[index], path[index + 1]);
                let unit = self.doc.state().unit.millimetres();
                let n = right_normal(&path, index)?;
                let w = self.width_model(ramp, unit) / 2.0;
                [mid[0] + n[0] * w, mid[1] + n[1] * w, mid[2]]
            }
        };
        Some(RampDrag {
            ramp,
            index,
            kind,
            drag: CornerDrag::start(start),
        })
    }

    /// Writes the end of a drag through the ramp's checks, and says why a refused change is refused.
    fn finish_ramp_drag(&mut self, held: RampDrag) {
        let path = ramp_edit::ramp_path(&self.doc, held.ramp);
        let delta = [
            held.drag.to[0] - held.drag.from[0],
            held.drag.to[1] - held.drag.from[1],
        ];
        let result = match (held.kind, path) {
            (GripKind::Point, _) => {
                ramp_edit::move_point(&mut self.doc, held.ramp, held.index, held.drag.to)
            }
            (GripKind::Flight, Some(path)) => {
                let along =
                    right_normal(&path, held.index).map(|n| delta[0] * n[0] + delta[1] * n[1]);
                match (right_normal(&path, held.index), along) {
                    (Some(n), Some(d)) => ramp_edit::slide_flight(
                        &mut self.doc,
                        held.ramp,
                        held.index,
                        [n[0] * d, n[1] * d, 0.0],
                    ),
                    _ => Err(Refusal::NoSuchPoint),
                }
            }
            (GripKind::Width, Some(path)) => {
                let unit = self.doc.state().unit.millimetres();
                match right_normal(&path, held.index) {
                    Some(n) => {
                        let grown = 2.0 * (delta[0] * n[0] + delta[1] * n[1]) * unit;
                        let now = self
                            .doc
                            .opo_object(held.ramp)
                            .and_then(|o| ramp_object::number(&o.values, "width"));
                        ramp_edit::set_width_from_right(
                            &mut self.doc,
                            held.ramp,
                            now.unwrap_or(0.0) + grown,
                        )
                    }
                    None => Err(Refusal::NoSuchPoint),
                }
            }
            _ => Err(Refusal::NotARamp),
        };
        if let Some(message) = result.err().and_then(refusal_message) {
            let said = self.text.render(&message);
            self.processor.note(said);
        }
    }

    /// A press on a ramp grip starts its drag, and the drop writes it through the ramp's checks. Returns true
    /// when it took the event.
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
                self.finish_ramp_drag(held);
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
            && let Some(held) = press.and_then(|p| self.ramp_grip_at(pane, size, local(p)))
        {
            self.ramp_drag = Some(held);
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

    #[test]
    fn the_right_side_of_a_flight_going_along_x_is_minus_y() {
        let path = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        assert_eq!(right_normal(&path, 0), Some([0.0, -1.0]));
        assert_eq!(middle_leg(&path), Some(0));
    }
}
