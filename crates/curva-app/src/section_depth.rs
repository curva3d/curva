//! The depth grip of a section line: a square at the far end of the depth the section sees, out from
//! the middle of the line on the side it looks to. Dragged to set the depth, typed in millimetres
//! while it is held. Dragging snaps to steps of 100 mm and never goes below one step. One undo step;
//! Escape leaves the depth as it was. Not drawn where the line has no length on screen.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_document::Document;
use curva_kernel::Point;

/// The step a dragged or typed depth is rounded to, in millimetres.
const STEP_MM: f64 = 100.0;

/// A section line's depth grip: the middle of the line, the unit side it looks to, and its depth in
/// model units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DepthSpot {
    pub(crate) id: u64,
    pub(crate) middle: Point,
    pub(crate) normal: Point,
    pub(crate) depth: f64,
}

/// The side a section line looks to in plan: a unit vector square to the line, on its left, or on its
/// right when flipped. The same side the drawing puts its arrows on. None for a line with no length.
pub(crate) fn viewing_normal(first: Point, last: Point, flip: bool) -> Option<Point> {
    let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
    let length = dx.hypot(dy);
    if length <= 1e-12 {
        return None;
    }
    let sign = if flip { -1.0 } else { 1.0 };
    Some([-dy / length * sign, dx / length * sign, 0.0])
}

/// The point the depth grip stands at: `depth` model units out from the middle, on the side the
/// section looks to.
pub(crate) fn depth_point(spot: &DepthSpot, depth: f64) -> Point {
    [
        spot.middle[0] + spot.normal[0] * depth,
        spot.middle[1] + spot.normal[1] * depth,
        spot.middle[2],
    ]
}

/// A typed or dragged depth in millimetres, rounded to steps of 100 mm and never below one step.
pub(crate) fn clamp_depth(mm: f64) -> f64 {
    ((mm / STEP_MM).round() * STEP_MM).max(STEP_MM)
}

/// The depth grip of a section line, when `id` is one.
pub(crate) fn depth_spot(doc: &Document, id: u64) -> Option<DepthSpot> {
    let line = doc.section_line_settings(id)?;
    let points = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)?
        .shape
        .curve()?
        .sample()
        .ok()?;
    if points.len() < 2 {
        return None;
    }
    let (first, last) = (*points.first()?, *points.last()?);
    let normal = viewing_normal(first, last, line.flip)?;
    Some(DepthSpot {
        id,
        middle: [
            (first[0] + last[0]) / 2.0,
            (first[1] + last[1]) / 2.0,
            first[2],
        ],
        normal,
        depth: line.depth,
    })
}

/// Sets a section line's depth in model units, as one undo step. False when `id` is no section line.
pub(crate) fn set_depth(doc: &mut Document, id: u64, depth: f64) -> bool {
    let before = doc.state().clone();
    let selection = doc.selection();
    let changed = doc.set_section_line_depth(id, depth);
    if doc.state() != &before {
        doc.record_change_with(before, &selection);
    }
    changed
}

impl Curva {
    /// Draws the depth grip of the one selected section line, and runs its drag.
    pub(crate) fn paint_section_depth(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let spot = match selected.as_slice() {
            [only] => depth_spot(&self.doc, *only),
            _ => None,
        };
        let Some(spot) = spot else {
            self.frames.section_depth_drag = None;
            return;
        };
        let unit_mm = self.doc.state().unit.millimetres();
        let drag = self
            .frames
            .section_depth_drag
            .clone()
            .filter(|d| d.is(pane, spot.id, ()));
        let shown_mm = drag.as_ref().map_or(spot.depth * unit_mm, |d| d.now);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let tip = depth_point(&spot, shown_mm / unit_mm);
        let beyond = depth_point(&spot, shown_mm / unit_mm + 1000.0 / unit_mm);
        let (Some(drawn), Some(out)) = (screen(tip), screen(beyond)) else {
            return;
        };
        let per_metre = out - drawn;
        if per_metre.length() < 2.0 {
            // Seen so that the depth has no length on screen: nothing to drag.
            self.frames.section_depth_drag = None;
            return;
        }
        let painter = grips::handle_painter(ui, rect);
        let grip = GripSpot {
            name: "section depth grip",
            pane,
            object: spot.id,
            key: (),
            drawn,
            per_metre,
            colour: grips::dimension_colour(ui),
            signed: false,
            handle: true,
            label: true,
            unit: self.doc.state().unit,
        };
        let clamp = |mm: f64| clamp_depth(mm);
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.section_depth_drag,
            &grip,
            spot.depth * unit_mm,
            &clamp,
            None,
        ) {
            set_depth(&mut self.doc, spot.id, now / unit_mm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn the_section_looks_to_the_left_of_the_line_and_to_the_right_when_flipped() {
        let (a, b) = ([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let left = viewing_normal(a, b, false).expect("a line has a side");
        assert!(close(left[0], 0.0) && close(left[1], 1.0), "{left:?}");
        let right = viewing_normal(a, b, true).expect("a line has a side");
        assert!(close(right[0], 0.0) && close(right[1], -1.0), "{right:?}");
        assert_eq!(viewing_normal(a, a, false), None, "no line, no side");
    }

    #[test]
    fn the_depth_grip_stands_the_depth_out_from_the_middle_on_that_side() {
        let spot = DepthSpot {
            id: 1,
            middle: [2000.0, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            depth: 4500.0,
        };
        let tip = depth_point(&spot, 4500.0);
        assert!(close(tip[0], 2000.0) && close(tip[1], 4500.0), "{tip:?}");
        // A metre model: the same depth is 4.5 units out.
        let metres = depth_point(&spot, 4.5);
        assert!(close(metres[1], 4.5));
    }

    #[test]
    fn a_depth_is_rounded_to_steps_of_100_mm_and_never_below_one_step() {
        assert!(close(clamp_depth(4540.0), 4500.0));
        assert!(close(clamp_depth(4560.0), 4600.0));
        assert!(close(clamp_depth(40.0), 100.0));
    }

    #[test]
    fn a_depth_is_set_and_one_undo_takes_it_back() {
        let mut doc = Document::default();
        let line = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]], 4500.0, "A")
            .expect("a section line");
        let spot = depth_spot(&doc, line).expect("it has a grip");
        assert!(close(spot.depth, 4500.0));
        assert!(set_depth(&mut doc, line, 6000.0));
        assert!(close(
            doc.section_line_settings(line).expect("the line").depth,
            6000.0
        ));
        assert!(doc.undo(), "one undo takes the new depth back");
        assert!(close(
            doc.section_line_settings(line).expect("the line").depth,
            4500.0
        ));
    }
}
