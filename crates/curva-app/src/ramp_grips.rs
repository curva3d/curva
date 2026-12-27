//! The grips of the one selected ramp: a grip on each point of its path (a corner or an end), on the middle of
//! each flight (dragged sideways, so the flight slides with its ends), one on the right edge of the middle flight
//! (dragged, it sets the width from the right side), and one above the top end (dragged up or down, it sets the
//! rise). A drag shows its grip at the pointer. A rise stops at the steepest slope allowed, and says so. The drop
//! writes the change through the ramp's checks as one undo step. A change the checks refuse keeps the last good
//! path and says why. Esc ends a drag and leaves the ramp as it was.

use crate::ramp_edit::{self, Refusal};
use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_architecture::ramp_object::{self, MAX_PERCENT};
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
    /// The left edge of a flight, which sets the width from the left side.
    WidthLeft,
    /// Above the top end, which sets the rise.
    Rise,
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
    /// True when a rise drag has been stopped at the steepest slope allowed.
    pub(crate) stopped: bool,
}

/// The message that says why a path change is refused, if it has one to give.
fn refusal_message(refusal: Refusal) -> Option<Message> {
    match refusal {
        Refusal::TooSteep(percent) => Some(Message::with(
            "warn.ramp.too_steep",
            vec![format!("{percent:.1}"), format!("{MAX_PERCENT:.0}")],
        )),
        Refusal::TurnsBack => Some(Message::new("warn.ramp.turns_back")),
        Refusal::NotARamp | Refusal::NoSuchPoint | Refusal::NoRise => None,
    }
}

/// The width a side grip's drag gives, in millimetres: the drag's distance along the side's normal, so the
/// edge the grip sits on moves with the pointer. `sign` is 1 for the right side and -1 for the left, whose
/// normal points into the ramp.
fn grown_width(delta: [f64; 2], n: [f64; 2], unit: f64, sign: f64) -> f64 {
    sign * (delta[0] * n[0] + delta[1] * n[1]) * unit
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

    /// The ramp's width in model units, from its values (stored in millimetres).
    fn width_model(&self, ramp: u64, unit: f64) -> f64 {
        self.doc
            .opo_object(ramp)
            .and_then(|o| ramp_object::number(&o.values, "width"))
            .unwrap_or(0.0)
            / unit
    }

    /// The ramp's rise in model units, from its values (stored in millimetres).
    fn rise_model(&self, ramp: u64, unit: f64) -> f64 {
        self.doc
            .opo_object(ramp)
            .and_then(|o| ramp_object::number(&o.values, "rise"))
            .unwrap_or(0.0)
            / unit
    }

    /// The grip's place in model units, for a grip of the ramp's path.
    fn grip_place(&self, ramp: u64, path: &[Point], kind: GripKind, index: usize) -> Option<Point> {
        let unit = self.doc.state().unit.millimetres();
        match kind {
            GripKind::Point => path.get(index).copied(),
            GripKind::Flight => Some(midpoint(*path.get(index)?, *path.get(index + 1)?)),
            GripKind::Width => {
                let mid = midpoint(*path.get(index)?, *path.get(index + 1)?);
                let n = right_normal(path, index)?;
                let half = self.width_model(ramp, unit) / 2.0;
                Some([mid[0] + n[0] * half, mid[1] + n[1] * half, mid[2]])
            }
            GripKind::WidthLeft => {
                let mid = midpoint(*path.get(index)?, *path.get(index + 1)?);
                let n = right_normal(path, index)?;
                let half = self.width_model(ramp, unit) / 2.0;
                Some([mid[0] - n[0] * half, mid[1] - n[1] * half, mid[2]])
            }
            GripKind::Rise => {
                let end = path.last()?;
                let base = path.first()?[2];
                Some([end[0], end[1], base + self.rise_model(ramp, unit)])
            }
        }
    }

    /// The grips of the selected ramp, in model units, each with its kind and place. A grip being dragged is at
    /// the pointer's place.
    fn ramp_grips_at(&self) -> Vec<(GripKind, usize, Point)> {
        let Some((ramp, path)) = self.selected_ramp_path() else {
            return Vec::new();
        };
        let mut places: Vec<(GripKind, usize)> =
            (0..path.len()).map(|i| (GripKind::Point, i)).collect();
        places.extend((0..path.len().saturating_sub(1)).map(|leg| (GripKind::Flight, leg)));
        if let Some(leg) = middle_leg(&path) {
            places.push((GripKind::Width, leg));
            places.push((GripKind::WidthLeft, leg));
        }
        places.push((GripKind::Rise, path.len().saturating_sub(1)));
        let held = self.ramp_drag.filter(|d| d.ramp == ramp);
        places
            .into_iter()
            .filter_map(|(kind, index)| {
                let at = match held {
                    Some(h) if h.kind == kind && h.index == index => Some(h.drag.to),
                    _ => self.grip_place(ramp, &path, kind, index),
                }?;
                Some((kind, index, at))
            })
            .collect()
    }

    /// Paints the grips of the selected ramp: points, the width and the rise with the wall corners, the flights
    /// with the arrows.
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
                GripKind::Point | GripKind::Width | GripKind::WidthLeft | GripKind::Rise => {
                    corners.push(s)
                }
            }
        }
        Curva::paint_wall_marks(ui, rect, &corners, &arrows);
    }

    /// The grip under a screen point, within reach, with its drag started where the grip is.
    fn ramp_grip_at(&self, pane: usize, size: [f64; 2], at: [f64; 2]) -> Option<RampDrag> {
        let camera = self.panes[pane].camera;
        let (ramp, path) = self.selected_ramp_path()?;
        let items = self
            .ramp_grips_at()
            .into_iter()
            .filter_map(|(kind, index, p)| camera.project(p, size).map(|s| ((kind, index, p), s)));
        let (kind, index, _) = nearest(items, at)?;
        let start = self.grip_place(ramp, &path, kind, index)?;
        Some(RampDrag {
            ramp,
            index,
            kind,
            drag: CornerDrag::start(start),
            stopped: false,
        })
    }

    /// Where a ramp grip's drag has the pointer: in plan for a point, flight or width, and up the vertical from
    /// the drag's start for a rise.
    fn ramp_drag_point(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        pane: usize,
        size: [f64; 2],
        held: &RampDrag,
    ) -> Option<Point> {
        if held.kind != GripKind::Rise {
            return self.point_under(ui, response, pane, size, &held.drag);
        }
        let pos = ui.input(|i| i.pointer.interact_pos())?;
        let local = pos - response.rect.min;
        let cursor = [f64::from(local.x), f64::from(local.y)];
        self.panes[pane]
            .camera
            .line_point(cursor, size, held.drag.from, [0.0, 0.0, 1.0])
    }

    /// Holds a rise drag at the steepest slope allowed, and records that it was held.
    fn stop_at_slope(&self, held: &mut RampDrag, at: Point) -> Point {
        let base = self
            .selected_ramp_path()
            .and_then(|(_, path)| path.first().map(|p| p[2]))
            .unwrap_or(0.0);
        let Some(max) = ramp_edit::max_rise(&self.doc, held.ramp) else {
            return at;
        };
        held.stopped = at[2] - base > max;
        if held.stopped {
            [at[0], at[1], base + max]
        } else {
            at
        }
    }

    /// Writes the end of a drag through the ramp's checks, and says why a refused change is refused.
    fn finish_ramp_drag(&mut self, held: RampDrag) {
        let unit = self.doc.state().unit.millimetres();
        let path = ramp_edit::ramp_path(&self.doc, held.ramp).unwrap_or_default();
        let delta = [
            held.drag.to[0] - held.drag.from[0],
            held.drag.to[1] - held.drag.from[1],
        ];
        let result = match held.kind {
            GripKind::Point => {
                ramp_edit::move_point(&mut self.doc, held.ramp, held.index, held.drag.to)
            }
            GripKind::Flight => match right_normal(&path, held.index) {
                Some(n) => {
                    let along = delta[0] * n[0] + delta[1] * n[1];
                    ramp_edit::slide_flight(
                        &mut self.doc,
                        held.ramp,
                        held.index,
                        [n[0] * along, n[1] * along, 0.0],
                    )
                }
                None => Err(Refusal::NoSuchPoint),
            },
            GripKind::Width => match right_normal(&path, held.index) {
                Some(n) => {
                    let grown = grown_width(delta, n, unit, 1.0);
                    let now = self
                        .doc
                        .opo_object(held.ramp)
                        .and_then(|o| ramp_object::number(&o.values, "width"))
                        .unwrap_or(0.0);
                    ramp_edit::set_width_from_right(&mut self.doc, held.ramp, now + grown)
                }
                None => Err(Refusal::NoSuchPoint),
            },
            GripKind::WidthLeft => match right_normal(&path, held.index) {
                Some(n) => {
                    let grown = grown_width(delta, n, unit, -1.0);
                    let now = self
                        .doc
                        .opo_object(held.ramp)
                        .and_then(|o| ramp_object::number(&o.values, "width"))
                        .unwrap_or(0.0);
                    ramp_edit::set_width_from_left(&mut self.doc, held.ramp, now + grown)
                }
                None => Err(Refusal::NoSuchPoint),
            },
            GripKind::Rise => {
                let base = path.first().map_or(0.0, |p| p[2]);
                ramp_edit::set_rise(&mut self.doc, held.ramp, (held.drag.to[2] - base) * unit)
            }
        };
        if let Some(message) = result.err().and_then(refusal_message) {
            let said = self.text.render(&message);
            self.processor.note(said);
        } else if held.stopped && result.is_ok() {
            let message = Message::with(
                "warn.ramp.stopped_at_slope",
                vec![format!("{MAX_PERCENT:.0}")],
            );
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
            if let Some(at) = self.ramp_drag_point(ui, response, pane, size, &held) {
                let at = if held.kind == GripKind::Rise {
                    self.stop_at_slope(&mut held, at)
                } else {
                    at
                };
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

    /// A width grip moves its edge with the pointer: dragged 100 mm outward it widens the ramp by 100, not 200.
    #[test]
    fn a_width_grip_moves_its_edge_with_the_pointer() {
        assert!((grown_width([0.0, -100.0], [0.0, -1.0], 1.0, 1.0) - 100.0).abs() < 1e-9);
        assert!((grown_width([0.0, 100.0], [0.0, -1.0], 1.0, -1.0) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn a_refused_steep_path_says_the_percent_and_a_turn_back_says_why() {
        assert!(refusal_message(Refusal::TooSteep(15.04)).is_some());
        assert!(refusal_message(Refusal::TurnsBack).is_some());
        assert!(refusal_message(Refusal::NoSuchPoint).is_none());
        assert!(refusal_message(Refusal::NoRise).is_none());
    }

    #[test]
    fn the_right_side_of_a_flight_going_along_x_is_minus_y() {
        let path = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
        assert_eq!(right_normal(&path, 0), Some([0.0, -1.0]));
        assert_eq!(middle_leg(&path), Some(0));
    }
}
