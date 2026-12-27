//! The grips of the one selected rectangle, a floor opening or a shaft: a grip on each corner, on each side, and
//! one at the middle that moves it as a whole. A corner keeps the rectangle (its opposite corner stays), a side
//! moves parallel to itself, and the whole moves as one. A drag shows its grip at the pointer, and the drop writes
//! the change as one undo step. A side shorter than the least allowed is refused and the rectangle keeps its last
//! shape, with the reason. Esc ends a drag.

use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_document::Shape;
use curva_document::rect_edit;
use curva_kernel::Point;

/// The least a rectangle's side may be, in millimetres.
const LEAST_MM: f64 = 100.0;

/// What a rectangle grip does when dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RectGrip {
    /// A corner, by its place: the rectangle keeps its shape.
    Corner(usize),
    /// A side, from corner `n` to the next: it moves parallel to itself.
    Side(usize),
    /// The middle: the whole moves.
    Whole,
}

/// A drag of one rectangle grip.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RectDrag {
    /// The object whose outline it is.
    pub(crate) object: u64,
    /// What the grip does.
    pub(crate) grip: RectGrip,
    /// Where the grip was when the drag began, and where it is now.
    pub(crate) drag: CornerDrag,
}

/// The middle of the side from `a` to `b`.
fn midpoint(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]]
}

/// The place of a grip on a rectangle's corners.
fn place(corners: [Point; 4], grip: RectGrip) -> Point {
    match grip {
        RectGrip::Corner(k) => corners[k],
        RectGrip::Side(s) => midpoint(corners[s], corners[(s + 1) % 4]),
        RectGrip::Whole => {
            let sum = corners.iter().fold([0.0; 3], |acc, p| {
                [acc[0] + p[0], acc[1] + p[1], acc[2] + p[2]]
            });
            [sum[0] / 4.0, sum[1] / 4.0, sum[2] / 4.0]
        }
    }
}

impl Curva {
    /// The selected rectangle: its object, its outline's points and its corners, when exactly one closed
    /// rectangular outline is selected.
    fn selected_rect(&self) -> Option<(u64, Vec<Point>, [Point; 4])> {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            return None;
        };
        let object = self.doc.state().object(*id)?;
        let Shape::Curve(curva_kernel::Curve::Polyline {
            points,
            closed: true,
        }) = &object.shape
        else {
            return None;
        };
        let corners = rect_edit::rectangle(points)?;
        Some((*id, points.clone(), corners))
    }

    /// The grips of the selected rectangle, in model units, each with its kind. A grip being dragged is at the
    /// pointer's place.
    fn rect_grips_at(&self) -> Vec<(RectGrip, Point)> {
        let Some((object, _, corners)) = self.selected_rect() else {
            return Vec::new();
        };
        let held = self.rect_drag.filter(|d| d.object == object);
        let grips = (0..4)
            .map(RectGrip::Corner)
            .chain((0..4).map(RectGrip::Side))
            .chain(std::iter::once(RectGrip::Whole));
        grips
            .map(|grip| match held {
                Some(h) if h.grip == grip => (grip, h.drag.to),
                _ => (grip, place(corners, grip)),
            })
            .collect()
    }

    /// Paints the grips of the selected rectangle: corners and the middle with the wall corners, the sides with
    /// the arrows.
    pub(crate) fn paint_rect_grips(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let camera = self.panes[pane].camera;
        let (mut corners, mut arrows) = (Vec::new(), Vec::new());
        for (grip, at) in self.rect_grips_at() {
            let Some(s) = camera.project(at, size) else {
                continue;
            };
            match grip {
                RectGrip::Side(_) => arrows.push(s),
                RectGrip::Corner(_) | RectGrip::Whole => corners.push(s),
            }
        }
        Curva::paint_wall_marks(ui, rect, &corners, &arrows);
    }

    /// The grip under a screen point, within reach, with its drag started where the grip is.
    fn rect_grip_at(&self, pane: usize, size: [f64; 2], at: [f64; 2]) -> Option<RectDrag> {
        let camera = self.panes[pane].camera;
        let (object, _, _) = self.selected_rect()?;
        let items = self
            .rect_grips_at()
            .into_iter()
            .filter_map(|(grip, p)| camera.project(p, size).map(|s| ((grip, p), s)));
        let (grip, start) = nearest(items, at)?;
        Some(RectDrag {
            object,
            grip,
            drag: CornerDrag::start(start),
        })
    }

    /// Writes a rectangle's corners as its outline, as one undo step. A five-point outline keeps its closing point.
    fn write_rect(&mut self, object: u64, corners: [Point; 4], five: bool) -> bool {
        let mut out = corners.to_vec();
        if five {
            out.push(corners[0]);
        }
        let Ok(curve) = curva_kernel::Curve::polyline(out, true) else {
            return false;
        };
        let mark = self.doc.undo_mark();
        let before = self.doc.state().clone();
        self.doc.replace_shape(object, Shape::Curve(curve));
        self.doc.squash_undo(mark, before);
        true
    }

    /// Writes the end of a drag: the rectangle moves as the grip says, and a refused side says why.
    fn finish_rect_drag(&mut self, held: RectDrag) {
        let Some((object, points, corners)) = self.selected_rect().filter(|r| r.0 == held.object)
        else {
            return;
        };
        let least = LEAST_MM * crate::size_dimensions::model_per_mm(&self.doc);
        let delta = [
            held.drag.to[0] - held.drag.from[0],
            held.drag.to[1] - held.drag.from[1],
        ];
        let moved = match held.grip {
            RectGrip::Corner(k) => rect_edit::move_corner(corners, k, held.drag.to, least),
            RectGrip::Side(s) => rect_edit::side_normal(corners, s)
                .and_then(|n| rect_edit::move_side(corners, s, delta[0] * n[0] + delta[1] * n[1])),
            RectGrip::Whole => Some(rect_edit::move_all(corners, delta)),
        };
        match moved {
            Some(c) => {
                self.write_rect(object, c, points.len() == 5);
            }
            None => {
                let message = Message::with("warn.rect.too_small", vec![format!("{LEAST_MM:.0}")]);
                let said = self.text.render(&message);
                self.processor.note(said);
            }
        }
    }

    /// A press on a rectangle grip starts its drag, and the drop writes it. Returns true when it took the event.
    pub(crate) fn rect_grip_gesture(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if let Some(mut held) = self.rect_drag.take() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return true;
            }
            if let Some(at) = self.point_under(ui, response, pane, size, &held.drag) {
                held.drag.drag_to(at);
            }
            if response.drag_stopped() {
                self.finish_rect_drag(held);
            } else {
                self.rect_drag = Some(held);
            }
            return true;
        }
        let press = ui.input(|i| i.pointer.press_origin());
        let local = |p: egui::Pos2| {
            let l = p - response.rect.min;
            [f64::from(l.x), f64::from(l.y)]
        };
        if response.drag_started()
            && let Some(held) = press.and_then(|p| self.rect_grip_at(pane, size, local(p)))
        {
            self.rect_drag = Some(held);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_is_the_average_of_the_corners_and_a_side_grip_is_its_middle() {
        let c = [
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 2.0, 0.0],
            [0.0, 2.0, 0.0],
        ];
        assert_eq!(place(c, RectGrip::Whole), [2.0, 1.0, 0.0]);
        assert_eq!(place(c, RectGrip::Side(0)), [2.0, 0.0, 0.0]);
        assert_eq!(place(c, RectGrip::Corner(2)), [4.0, 2.0, 0.0]);
    }
}
