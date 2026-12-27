//! The grips of the one selected rectangle, a floor opening or a shaft: a grip on each corner, on each side, and
//! one at the middle that moves it as a whole. A corner keeps the rectangle (its opposite corner stays), a side
//! moves parallel to itself, and the whole moves as one. A shaft also has a top and a base arrow, dragged up and
//! down; they snap to the levels near them, and set the shaft's span. A drag shows its grip at the pointer, and the
//! drop writes the change as one undo step. A change that is refused keeps the last good shape and says why: a
//! side shorter than the least allowed, an opening pulled over its slab's edge, or a shaft whose top is not above
//! its base. Esc ends a drag.

use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_document::Shape;
use curva_document::rect_edit;
use curva_document::shafts::{SHAFT_KEY, ShaftRefusal, parse_span};
use curva_kernel::Point;

/// The least a rectangle's side may be, in millimetres.
const LEAST_MM: f64 = 100.0;
/// How near a level a shaft's arrow must be to snap to it, in millimetres.
const SNAP_MM: f64 = 50.0;

/// What a rectangle grip does when dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RectGrip {
    /// A corner, by its place: the rectangle keeps its shape.
    Corner(usize),
    /// A side, from corner `n` to the next: it moves parallel to itself.
    Side(usize),
    /// The middle: the whole moves.
    Whole,
    /// A shaft's top, dragged up and down, snapping to levels.
    ShaftTop,
    /// A shaft's base, dragged up and down, snapping to levels.
    ShaftBase,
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

/// The middle of a rectangle's corners, in plan (its z is the first corner's).
fn centre(corners: [Point; 4]) -> Point {
    let sum = corners.iter().fold([0.0; 3], |acc, p| {
        [acc[0] + p[0], acc[1] + p[1], acc[2] + p[2]]
    });
    [sum[0] / 4.0, sum[1] / 4.0, corners[0][2]]
}

/// The place of a plan grip on a rectangle's corners.
fn place(corners: [Point; 4], grip: RectGrip) -> Point {
    match grip {
        RectGrip::Corner(k) => corners[k],
        RectGrip::Side(s) => midpoint(corners[s], corners[(s + 1) % 4]),
        _ => centre(corners),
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

    /// Model units per metre, for a shaft's span.
    fn model_per_metre(&self) -> f64 {
        crate::size_dimensions::model_per_mm(&self.doc) * 1000.0
    }

    /// A shaft's span in metres, `(base, top)`, when the object is a shaft.
    fn shaft_span(&self, object: u64) -> Option<(f64, f64)> {
        let text = self.doc.state().object(object)?.user_text.get(SHAFT_KEY)?;
        parse_span(text)
    }

    /// The grips of the selected rectangle, each with its kind and place. A grip being dragged is at the pointer.
    fn rect_grips_at(&self) -> Vec<(RectGrip, Point)> {
        let Some((object, _, corners)) = self.selected_rect() else {
            return Vec::new();
        };
        let mut grips: Vec<(RectGrip, Point)> = (0..4)
            .map(|k| (RectGrip::Corner(k), place(corners, RectGrip::Corner(k))))
            .chain((0..4).map(|s| (RectGrip::Side(s), place(corners, RectGrip::Side(s)))))
            .chain(std::iter::once((RectGrip::Whole, centre(corners))))
            .collect();
        if let Some((base, top)) = self.shaft_span(object) {
            let per_m = self.model_per_metre();
            let c = centre(corners);
            grips.push((RectGrip::ShaftTop, [c[0], c[1], top * per_m]));
            grips.push((RectGrip::ShaftBase, [c[0], c[1], base * per_m]));
        }
        let held = self.rect_drag.filter(|d| d.object == object);
        grips
            .into_iter()
            .map(|(grip, at)| match held {
                Some(h) if h.grip == grip => (grip, h.drag.to),
                _ => (grip, at),
            })
            .collect()
    }

    /// Paints the grips of the selected rectangle: corners, the middle and the shaft arrows with the wall corners,
    /// the sides with the arrows.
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
                _ => corners.push(s),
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

    /// Where a rectangle grip's drag has the pointer: vertically from the grip for a shaft's arrow, else in plan.
    fn rect_drag_point(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        pane: usize,
        size: [f64; 2],
        held: &RectDrag,
    ) -> Option<Point> {
        if !matches!(held.grip, RectGrip::ShaftTop | RectGrip::ShaftBase) {
            return self.point_under(ui, response, pane, size, &held.drag);
        }
        let pos = ui.input(|i| i.pointer.interact_pos())?;
        let local = pos - response.rect.min;
        let cursor = [f64::from(local.x), f64::from(local.y)];
        self.panes[pane]
            .camera
            .line_point(cursor, size, held.drag.from, [0.0, 0.0, 1.0])
    }

    /// The level nearest a height in model units, when one is within reach; the height itself otherwise.
    fn snap_to_level(&self, z: f64) -> f64 {
        let reach = SNAP_MM * crate::size_dimensions::model_per_mm(&self.doc);
        self.doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| level.elevation)
            .filter(|e| (e - z).abs() <= reach)
            .min_by(|a, b| (a - z).abs().total_cmp(&(b - z).abs()))
            .unwrap_or(z)
    }

    /// Shows the reason a change is refused, as a note.
    fn note_rect(&mut self, key: &str, args: Vec<String>) {
        let said = self.text.render(&Message::with(key, args));
        self.processor.note(said);
    }

    /// Writes a rectangle's corners as its outline, as one undo step. A five-point outline keeps its closing point.
    fn write_rect(&mut self, object: u64, corners: [Point; 4], five: bool) {
        let mut out = corners.to_vec();
        if five {
            out.push(corners[0]);
        }
        let Ok(curve) = curva_kernel::Curve::polyline(out, true) else {
            return;
        };
        let mark = self.doc.undo_mark();
        let before = self.doc.state().clone();
        self.doc.replace_shape_and_refresh(object, Shape::Curve(curve));
        self.doc.squash_undo(mark, before);
    }

    /// Writes the rectangle's moved corners, unless they would reach over the slab the opening is a hole of.
    fn write_rect_if_fits(&mut self, object: u64, corners: [Point; 4], five: bool) {
        if self.doc.hole_fits_slab(object, &corners) == Some(false) {
            self.note_rect("warn.rect.off_slab", Vec::new());
            return;
        }
        self.write_rect(object, corners, five);
    }

    /// Writes a shaft's top or base from the snapped height, as one undo step; a span that is not base below top
    /// is refused with its reason.
    fn write_shaft_level(&mut self, object: u64, grip: RectGrip, z: f64) {
        let Some((base, top)) = self.shaft_span(object) else {
            return;
        };
        let metres = self.snap_to_level(z) / self.model_per_metre();
        let (base, top) = match grip {
            RectGrip::ShaftTop => (base, metres),
            _ => (metres, top),
        };
        let mark = self.doc.undo_mark();
        let before = self.doc.state().clone();
        let result = self.doc.set_shaft(object, base, top);
        self.doc.squash_undo(mark, before);
        if result == Err(ShaftRefusal::Span) {
            self.note_rect("warn.shaft.span", Vec::new());
        }
    }

    /// Writes the end of a drag: the rectangle moves as the grip says, and a refused change says why.
    fn finish_rect_drag(&mut self, held: RectDrag) {
        if matches!(held.grip, RectGrip::ShaftTop | RectGrip::ShaftBase) {
            self.write_shaft_level(held.object, held.grip, held.drag.to[2]);
            return;
        }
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
            _ => Some(rect_edit::move_all(corners, delta)),
        };
        match moved {
            Some(c) => self.write_rect_if_fits(object, c, points.len() == 5),
            None => self.note_rect("warn.rect.too_small", vec![format!("{LEAST_MM:.0}")]),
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
            if let Some(at) = self.rect_drag_point(ui, response, pane, size, &held) {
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
        assert_eq!(place(c, RectGrip::Side(0)), [2.0, 0.0, 0.0]);
        assert_eq!(place(c, RectGrip::Corner(2)), [4.0, 2.0, 0.0]);
        assert_eq!(centre(c), [2.0, 1.0, 0.0]);
    }
}
