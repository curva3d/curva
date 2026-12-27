//! A section line's depth and side, on the line itself: a grip at the depth the section sees, out
//! from the line on the side it looks to, and an arrow on the line that turns that side. The
//! depth grip drags across the line like the other grips, takes a typed number, and is one undo
//! step on release; Escape keeps the depth. The line's ends are its points, which the generic
//! point grips already give, so they are not drawn here.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_document::Document;
use curva_kernel::{Curve, Point};

/// Which control of a section line: only its depth for now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SectionGrip {
    Depth,
}

/// A section depth grip being dragged.
pub(crate) type SectionDrag = grip_drag::Drag<SectionGrip>;

/// The middle of a section line's chord and its unit normal on the side it looks to. The normal
/// is to the left of the line as one walks along it, turned when the section is flipped. None for
/// a line with no length.
fn look_side(points: &[Point], flip: bool) -> Option<(Point, [f64; 2])> {
    let (a, b) = (*points.first()?, *points.last()?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if len <= f64::EPSILON {
        return None;
    }
    let sign = if flip { -1.0 } else { 1.0 };
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
    Some((mid, [sign * -dy / len, sign * dx / len]))
}

/// The depth grip's place: the depth out from the middle of the line on the side it looks to.
fn grip_at(mid: Point, normal: [f64; 2], depth: f64) -> Point {
    [
        mid[0] + normal[0] * depth,
        mid[1] + normal[1] * depth,
        mid[2],
    ]
}

/// The points of a section line, from its curve object. None for a curve that is not a polyline.
fn line_points(doc: &Document, id: u64) -> Option<Vec<Point>> {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| match o.curve() {
            Some(Curve::Polyline { points, .. }) => Some(points.clone()),
            _ => None,
        })
}

impl Curva {
    /// Draws the depth grip and the flip arrow of the one selected section line, and runs the drag.
    pub(crate) fn paint_section_grips(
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
        let Some(line) = self.doc.section_line(id).cloned() else {
            return;
        };
        let Some((mid, normal)) =
            line_points(&self.doc, id).and_then(|pts| look_side(&pts, line.flip))
        else {
            return;
        };
        self.cancel_section_drag(ui, pane, id);
        let shown = self
            .frames
            .section_drag
            .as_ref()
            .filter(|d| d.is(pane, id, SectionGrip::Depth))
            .map_or(line.depth, |d| d.now);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let (Some(from), Some(at), Some(up)) = (
            screen(mid),
            screen(grip_at(mid, normal, shown)),
            screen(grip_at(mid, normal, shown + 1000.0)),
        ) else {
            return;
        };
        let painter = ui.painter_at(rect);
        painter.line_segment([from, at], egui::Stroke::new(1.0, theme::ACCENT));
        painter.circle_stroke(from, 6.0, egui::Stroke::new(1.0, theme::ACCENT));
        self.flip_click(ui, id, from);
        let spot = GripSpot {
            name: "section depth",
            pane,
            object: id,
            key: SectionGrip::Depth,
            drawn: at,
            per_metre: up - at,
            colour: theme::ACCENT,
            signed: false,
            handle: false,
            label: true,
        };
        let clamp = |mm: f64| mm.max(0.0);
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.section_drag,
            &spot,
            line.depth,
            &clamp,
            None,
        ) {
            let before = self.doc.state().clone();
            if self.doc.set_section_depth(id, now) {
                self.doc.record_change(before);
            }
        }
    }

    /// Escape drops a depth drag of this line in this pane, keeping the depth it had.
    fn cancel_section_drag(&mut self, ui: &egui::Ui, pane: usize, id: u64) {
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let ours = self
            .frames
            .section_drag
            .as_ref()
            .is_some_and(|d| d.pane == pane && d.object == id);
        if escape && ours {
            self.frames.section_drag = None;
        }
    }

    /// The flip arrow at `from`, on the line: a click turns the side it looks to, as one undo step.
    fn flip_click(&mut self, ui: &egui::Ui, id: u64, from: egui::Pos2) {
        let area = egui::Rect::from_center_size(from, egui::Vec2::splat(16.0));
        let flip = ui.interact(
            area,
            ui.scope_id().with(("section flip", id)),
            egui::Sense::click(),
        );
        if flip.clicked() {
            let before = self.doc.state().clone();
            if self.doc.flip_section_line(id) {
                self.doc.record_change(before);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line_along_x() -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]
    }

    #[test]
    fn the_depth_grip_sits_out_from_the_middle_on_the_side_the_section_looks_to() {
        let (mid, normal) = look_side(&line_along_x(), false).expect("a line with a length");
        assert_eq!(mid, [5.0, 0.0, 0.0]);
        assert_eq!(grip_at(mid, normal, 3.0), [5.0, 3.0, 0.0]);
    }

    #[test]
    fn flipping_the_section_turns_the_depth_grip_to_the_other_side() {
        let (mid, normal) = look_side(&line_along_x(), true).expect("a line with a length");
        assert_eq!(grip_at(mid, normal, 3.0), [5.0, -3.0, 0.0]);
    }

    #[test]
    fn a_line_with_no_length_has_no_side_to_look_to() {
        let same = vec![[2.0, 2.0, 0.0], [2.0, 2.0, 0.0]];
        assert!(look_side(&same, false).is_none());
        assert!(look_side(&[], false).is_none());
    }
}
