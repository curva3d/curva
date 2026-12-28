//! Selections on screen for Rhino's SelWindow, SelCrossing, SelVisible and SelBoundary (#851):
//! a box dragged while one asks answers it, and typed corners, SelVisible's Enter and
//! SelBoundary's curve come back as view requests the last-used viewport carries out, adding what
//! the box or the curve takes to the selection. A crossing box or boundary takes surfaces, solids
//! and meshes by their faces where the viewport's style draws them so that Rhino 8 counts them.

use crate::mouse::{Picking, is_box_drag};
use crate::viewports::pane_size;
use crate::*;
use curva_commands::BoxMode;

impl Curva {
    /// A box dragged where a step takes one ([`curva_commands::Request::in_box`]) answers it with
    /// what the box takes, in the step's mode whichever way it was dragged. Returns whether it did.
    pub(crate) fn answer_box(&mut self, p: &Picking, from: egui::Pos2, to: egui::Pos2) -> bool {
        let mode = self
            .processor
            .current_request()
            .and_then(|request| request.in_box);
        let Some(mode) = mode.filter(|_| is_box_drag(from, to)) else {
            return false;
        };
        let (from, to) = box_corners(p.local(from), p.local(to), mode);
        let taken = self.outlines.in_box(&p.camera, from, to, p.size, &p.style);
        let taken = self.visible_picks_with_groups(taken, &p.hidden);
        let before = self.doc.selection();
        self.processor.select_in_box(&mut self.doc, taken);
        self.say_selection_change(&before);
        true
    }

    /// Adds to the selection what the box between two typed corners takes in the last-used
    /// viewport, in `mode` whichever way round they were typed, and says so as a pick does.
    pub(crate) fn select_typed_box(&mut self, a: Point, b: Point, mode: BoxMode) {
        self.refresh_scene();
        let Some((rect, _)) = self.pane_areas[self.active] else {
            return;
        };
        let camera = self.panes[self.active].camera;
        let style = self.pane_style(self.active);
        let size = pane_size(rect);
        let taken = taken_by_corners(&self.outlines, &camera, size, (a, b), mode, &style);
        self.add_taken(taken);
    }

    /// Adds to the selection everything with a part in the last-used viewport, as Rhino's
    /// SelVisible does when Enter answers it: a crossing box over the part of the view on show.
    pub(crate) fn select_visible(&mut self) {
        self.refresh_scene();
        let Some((rect, visible)) = self.pane_areas[self.active] else {
            return;
        };
        let size = pane_size(rect);
        let local = |at: egui::Pos2| [f64::from(at.x - rect.min.x), f64::from(at.y - rect.min.y)];
        let (from, to) = box_corners(local(visible.min), local(visible.max), BoxMode::Crossing);
        let camera = self.panes[self.active].camera;
        let style = self.pane_style(self.active);
        let taken = self.outlines.in_box(&camera, from, to, size, &style);
        self.add_taken(taken);
    }

    /// Adds to the selection what lies inside a closed curve drawn through `points` as the
    /// last-used viewport shows it, leaving the curve, `boundary`, out, as Rhino's SelBoundary
    /// does (#851): what is wholly inside it when `window`, else what it crosses too; exactly
    /// when `precise`, else with its own pixels counted as outside, as Rhino 8 does on the screen.
    pub(crate) fn select_in_boundary(
        &mut self,
        points: &[Point],
        boundary: u64,
        window: bool,
        precise: bool,
    ) {
        self.refresh_scene();
        let Some((rect, _)) = self.pane_areas[self.active] else {
            return;
        };
        let camera = self.panes[self.active].camera;
        let style = self.pane_style(self.active);
        let margin = if precise { 0.0 } else { 1.0 };
        let shape = (points, window, margin);
        let mut taken = taken_by_boundary(&self.outlines, &camera, pane_size(rect), shape, &style);
        taken.retain(|id| *id != boundary);
        self.add_taken(taken);
    }

    /// Adds what a box took to the selection, groups whole, saying what was added as Rhino does;
    /// a box that took nothing new says nothing.
    fn add_taken(&mut self, taken: Vec<u64>) {
        // Typed boxes, Select Visible and boundaries act in the last-used viewport, so what it hides
        // is left out of what they take, as it is for a pick.
        let hidden = self.panes[self.active].hidden.clone();
        let taken = self.visible_picks_with_groups(taken, &hidden);
        let before = self.doc.selection();
        let mut chosen = before.clone();
        chosen.extend(taken.into_iter().filter(|id| !before.contains(id)));
        if chosen != before {
            self.doc.select(&chosen);
            self.say_selection_change(&before);
        }
    }

    /// Says what the selection gained since `before` as a pick does ("1 curve added to
    /// selection."), as Rhino's SelWindow says it; nothing when it is unchanged.
    fn say_selection_change(&mut self, before: &[u64]) {
        let after = self.doc.selection();
        let said = curva_commands::selection_report::selection_change(
            &self.doc, before, &after, &self.text,
        );
        if let Some(line) = said {
            self.processor.note(line);
        }
    }
}

/// What the box between the typed corners `a` and `b` takes in `mode`, seen by `camera` in a view
/// `size` pixels across drawn with `style`; nothing when a corner is behind the camera.
fn taken_by_corners(
    outlines: &Outlines,
    camera: &Camera,
    size: [f64; 2],
    (a, b): (Point, Point),
    mode: BoxMode,
    style: &curva_viewport::Style,
) -> Vec<u64> {
    let (Some(a), Some(b)) = (camera.project(a, size), camera.project(b, size)) else {
        return Vec::new();
    };
    let (from, to) = box_corners(a, b, mode);
    outlines.in_box(camera, from, to, size, style)
}

/// What a boundary through `points` takes, as a window or not, with `margin` pixels kept clear of
/// its edges, seen by `camera` in a view `size` pixels across drawn with `style`; nothing when a
/// point is behind the camera.
fn taken_by_boundary(
    outlines: &Outlines,
    camera: &Camera,
    size: [f64; 2],
    (points, window, margin): (&[Point], bool, f64),
    style: &curva_viewport::Style,
) -> Vec<u64> {
    let polygon: Option<Vec<[f64; 2]>> = points.iter().map(|p| camera.project(*p, size)).collect();
    let Some(mut polygon) = polygon else {
        return Vec::new();
    };
    // A closed curve's points end where they start, and the polygon closes by itself.
    if polygon.len() > 1 && polygon.first() == polygon.last() {
        polygon.pop();
    }
    outlines.in_polygon(camera, &polygon, window, margin, size, style)
}

/// The corners to give the viewport's box pick so it takes objects in `mode` whichever way round
/// `a` and `b` are: a window runs rightwards, a crossing box leftwards.
fn box_corners(a: [f64; 2], b: [f64; 2], mode: BoxMode) -> ([f64; 2], [f64; 2]) {
    let low = [a[0].min(b[0]), a[1].min(b[1])];
    let high = [a[0].max(b[0]), a[1].max(b[1])];
    match mode {
        BoxMode::Window => (low, high),
        BoxMode::Crossing => (high, low),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_corners_take_a_window_or_a_crossing_box_whichever_way_round_they_are() {
        let mut doc = curva_document::Document::default();
        let line = |a: Point, b: Point| curva_kernel::Curve::line(a, b).unwrap();
        let inside = doc.add(line([2.0, 2.0, 0.0], [4.0, 4.0, 0.0]));
        let across = doc.add(line([8.0, 5.0, 0.0], [12.0, 5.0, 0.0]));
        doc.add(line([30.0, 30.0, 0.0], [32.0, 30.0, 0.0]));
        let outlines = Outlines::of(doc.state());
        let camera = StandardView::Top.camera();
        let size = [800.0, 600.0];
        let corners = ([10.0, 10.0, 0.0], [0.0, 0.0, 0.0]);
        let style = curva_viewport::Style::wireframe();
        // Rhino 8: SelWindow's typed corners are a window either way round, SelCrossing's a
        // crossing box.
        let window = taken_by_corners(&outlines, &camera, size, corners, BoxMode::Window, &style);
        assert_eq!(window, vec![inside]);
        let crossing = BoxMode::Crossing;
        let mut crossing = taken_by_corners(&outlines, &camera, size, corners, crossing, &style);
        crossing.sort_unstable();
        assert_eq!(crossing, vec![inside, across]);
    }

    #[test]
    fn a_boundary_takes_what_is_inside_it_and_crossing_what_it_crosses_too() {
        // Rhino 8, with an L-shaped boundary: a line across the L's notch only with Crossing.
        let mut doc = curva_document::Document::default();
        let line = |a: Point, b: Point| curva_kernel::Curve::line(a, b).unwrap();
        let corners = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 4.0, 0.0],
            [4.0, 4.0, 0.0],
            [4.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        let l_shape = curva_kernel::Curve::polyline(corners.to_vec(), true).unwrap();
        let points = l_shape.sample().unwrap();
        let boundary = doc.add(l_shape);
        let inside = doc.add(line([1.0, 1.0, 0.0], [3.0, 2.0, 0.0]));
        let across = doc.add(line([2.0, 7.0, 0.0], [8.0, 7.0, 0.0]));
        doc.add(line([20.0, 20.0, 0.0], [22.0, 20.0, 0.0]));
        let outlines = Outlines::of(doc.state());
        let camera = StandardView::Top.camera();
        let size = [800.0, 600.0];
        let style = curva_viewport::Style::wireframe();
        let window = taken_by_boundary(&outlines, &camera, size, (&points, true, 0.0), &style);
        assert_eq!(window, vec![inside]);
        let mut crossing =
            taken_by_boundary(&outlines, &camera, size, (&points, false, 0.0), &style);
        crossing.retain(|id| *id != boundary);
        crossing.sort_unstable();
        assert_eq!(crossing, vec![inside, across]);
    }

    #[test]
    fn a_window_runs_rightwards_and_a_crossing_box_leftwards_whichever_way_they_were_drawn() {
        let (a, b) = ([30.0, 5.0], [10.0, 40.0]);
        assert_eq!(
            box_corners(a, b, BoxMode::Window),
            ([10.0, 5.0], [30.0, 40.0])
        );
        assert_eq!(
            box_corners(b, a, BoxMode::Window),
            ([10.0, 5.0], [30.0, 40.0])
        );
        assert_eq!(
            box_corners(a, b, BoxMode::Crossing),
            ([30.0, 40.0], [10.0, 5.0])
        );
        assert_eq!(
            box_corners(b, a, BoxMode::Crossing),
            ([30.0, 40.0], [10.0, 5.0])
        );
    }
}
