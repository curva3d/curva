//! The grips of the one selected ramp: a grip on each point of its path (a corner or an end), on the middle of
//! each flight (dragged sideways, so the flight slides with its ends), one on the right edge of the middle flight
//! (dragged, it sets the width from the right side), and one above the top end (dragged up or down, it sets the
//! rise). A drag shows its grip at the pointer. A rise stops at the steepest slope allowed, and says so. The drop
//! writes the change through the ramp's checks as one undo step. A change the checks refuse keeps the last good
//! path and says why. Esc ends a drag and leaves the ramp as it was.

use crate::ramp_edit::{self, Refusal, Side};
use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_architecture::ramp_object::{self, MAX_PERCENT, Ramp};
use curva_architecture::ramp_path;
use curva_kernel::Point;

/// What a ramp grip does when dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GripKind {
    /// A point of the path, moved in plan.
    Point,
    /// A flight of the path, slid sideways with its ends.
    Flight,
    /// One edge of a flight, which sets the width from that side.
    Width(Side),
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

/// The message that says why a change is refused, if it has one to give.
pub(crate) fn refusal_message(refusal: Refusal) -> Option<Message> {
    let Refusal::Ramp(refusal) = refusal else {
        return None;
    };
    Some(match refusal {
        ramp_object::Refusal::TooSteep(percent) => Message::with(
            "warn.ramp.too_steep",
            vec![format!("{percent:.1}"), format!("{MAX_PERCENT:.0}")],
        ),
        ramp_object::Refusal::NoRoomForCorner => Message::new("warn.ramp.no_room"),
        ramp_object::Refusal::NoSize => Message::new("warn.ramp.no_size"),
    })
}

/// The middle of the flight from `a` to `b`, in plan.
fn midpoint(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]]
}

/// The unit normal on the left of the flight that starts at `leg`, in plan.
fn left_normal(path: &[Point], leg: usize) -> Option<[f64; 2]> {
    let (a, b) = (path.get(leg)?, path.get(leg + 1)?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    (length > 0.0).then(|| [-dy / length, dx / length])
}

/// The flight that a width grip sits on: the middle one of the path.
fn middle_leg(path: &[Point]) -> Option<usize> {
    (path.len() >= 2).then(|| (path.len() - 1) / 2)
}

/// Where a grip of a ramp is, in the model: on the ramp's top, the rise's grip at its upper end.
fn grip_place(ramp: &Ramp, path: &[Point], kind: GripKind, index: usize) -> Option<Point> {
    let to_point = |index: usize| ramp_path::drawn_length(&path[..=index]);
    let on_top = |p: Point, along: f64| {
        let up = ramp.base_offset + ramp.climbed(path, along);
        [p[0], p[1], p[2] + up]
    };
    let point = *path.get(index)?;
    if matches!(kind, GripKind::Point | GripKind::Rise) {
        return Some(on_top(point, to_point(index)));
    }
    let middle = midpoint(point, *path.get(index + 1)?);
    let along = (to_point(index) + to_point(index + 1)) / 2.0;
    let across = match kind {
        GripKind::Width(side) => side.sign() * ramp.width / 2.0,
        GripKind::Point | GripKind::Flight | GripKind::Rise => 0.0,
    };
    let n = left_normal(path, index)?;
    let at = [
        middle[0] + n[0] * across,
        middle[1] + n[1] * across,
        middle[2],
    ];
    Some(on_top(at, along))
}

impl Curva {
    /// The selected ramp, its settings and its path, when exactly one ramp is selected.
    fn selected_ramp(&self) -> Option<(u64, Ramp, Vec<Point>)> {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            return None;
        };
        let (ramp, path) = ramp_edit::ramp_of(&self.doc, *id)?;
        Some((*id, ramp, path))
    }

    /// The grips of the selected ramp, in model units, each with its kind and place. A grip being dragged is at
    /// the pointer's place.
    fn ramp_grips_at(&self) -> Vec<(GripKind, usize, Point)> {
        let Some((id, ramp, path)) = self.selected_ramp() else {
            return Vec::new();
        };
        let mut places: Vec<(GripKind, usize)> =
            (0..path.len()).map(|i| (GripKind::Point, i)).collect();
        places.extend((0..path.len().saturating_sub(1)).map(|leg| (GripKind::Flight, leg)));
        if let Some(leg) = middle_leg(&path) {
            places.push((GripKind::Width(Side::Right), leg));
            places.push((GripKind::Width(Side::Left), leg));
        }
        places.push((GripKind::Rise, path.len().saturating_sub(1)));
        let held = self.mouse.ramp_drag.filter(|d| d.ramp == id);
        places
            .into_iter()
            .filter_map(|(kind, index)| {
                let at = match held {
                    Some(h) if h.kind == kind && h.index == index => Some(h.drag.to),
                    _ => grip_place(&ramp, &path, kind, index),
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
                GripKind::Point | GripKind::Width(_) | GripKind::Rise => corners.push(s),
            }
        }
        Curva::paint_wall_marks(ui, rect, &corners, &arrows);
    }

    /// The grip under a screen point, within reach, with its drag started where the grip is.
    fn ramp_grip_at(&self, pane: usize, size: [f64; 2], at: [f64; 2]) -> Option<RampDrag> {
        let camera = self.panes[pane].camera;
        let (id, ramp, path) = self.selected_ramp()?;
        let items = self
            .ramp_grips_at()
            .into_iter()
            .filter_map(|(kind, index, p)| camera.project(p, size).map(|s| ((kind, index, p), s)));
        let (kind, index, _) = nearest(items, at)?;
        let start = grip_place(&ramp, &path, kind, index)?;
        Some(RampDrag {
            ramp: id,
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
        let Some((ramp, path)) = ramp_edit::ramp_of(&self.doc, held.ramp) else {
            return at;
        };
        let top = path.first().map_or(0.0, |p| p[2])
            + ramp.base_offset
            + ramp.rise_for(MAX_PERCENT, &path);
        held.stopped = at[2] > top;
        [at[0], at[1], at[2].min(top)]
    }

    /// Writes the end of a drag through the ramp's checks, and says why a refused change is refused.
    fn finish_ramp_drag(&mut self, held: RampDrag) {
        let Some((ramp, path)) = ramp_edit::ramp_of(&self.doc, held.ramp) else {
            return;
        };
        let (from, to) = (held.drag.from, held.drag.to);
        let normal = left_normal(&path, held.index).unwrap_or_default();
        // How far to the left of the flight the grip has gone.
        let left = (to[0] - from[0]) * normal[0] + (to[1] - from[1]) * normal[1];
        let doc = &mut self.doc;
        let result = match held.kind {
            GripKind::Point => ramp_edit::move_point(doc, held.ramp, held.index, to),
            GripKind::Flight => {
                let by = [normal[0] * left, normal[1] * left];
                ramp_edit::slide_flight(doc, held.ramp, held.index, by)
            }
            GripKind::Width(side) => {
                let width = ramp.width + side.sign() * left;
                ramp_edit::set_width(doc, held.ramp, width, side)
            }
            GripKind::Rise => ramp_edit::set_rise(doc, held.ramp, ramp.rise + to[2] - from[2]),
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
        if let Some(mut held) = self.mouse.ramp_drag.take() {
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
                self.mouse.ramp_drag = Some(held);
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
            self.mouse.ramp_drag = Some(held);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_change_says_why_unless_there_was_nothing_to_change() {
        let says = |refusal| refusal_message(Refusal::Ramp(refusal)).is_some();
        assert!(says(ramp_object::Refusal::TooSteep(15.04)));
        assert!(says(ramp_object::Refusal::NoRoomForCorner));
        assert!(says(ramp_object::Refusal::NoSize));
        assert!(refusal_message(Refusal::NoSuchPart).is_none());
    }

    #[test]
    fn the_grips_of_a_flight_going_along_x_are_on_its_top_and_its_edges() {
        let path = [[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]];
        let ramp = Ramp {
            rise: 500.0,
            base_offset: 100.0,
            ..Ramp::of(&Default::default(), 1.0)
        };
        let at = |kind, index| grip_place(&ramp, &path, kind, index).expect("a grip");
        assert_eq!(middle_leg(&path), Some(0));
        assert_eq!(at(GripKind::Width(Side::Left), 0), [5000.0, 600.0, 350.0]);
        assert_eq!(at(GripKind::Width(Side::Right), 0), [5000.0, -600.0, 350.0]);
        assert_eq!(at(GripKind::Point, 0), [0.0, 0.0, 100.0]);
        assert_eq!(at(GripKind::Rise, 1), [10000.0, 0.0, 600.0]);
    }
}
