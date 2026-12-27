//! A landing's own grip on screen (item three of `check/stair-edit`): one grip on the middle of each landing's outer edge,
//! which slides the landing along the flight that arrives at it. The corner grip stays the free move; this one never
//! changes the stair's kind. The slide itself is [`crate::stair_landing::move_landing_in_doc`].

use crate::stair_landing::{landing_indices, move_landing_in_doc};
use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_architecture::stairs::PATH;
use curva_kernel::Point;

/// A drag of a landing's grip.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LandingDrag {
    /// The stair whose landing it is.
    pub(crate) stair: u64,
    /// The landing's place in the stair's path.
    pub(crate) index: usize,
    /// Where the grip was when the drag began, and where it is now.
    pub(crate) drag: CornerDrag,
}

/// Whether the outer edge of the landing at `index` is on the left of its arriving flight: a stair that turns right
/// has its outer edge on the left. `None` when the landing has no flight either side of it.
fn outer_edge_is_left(path: &[Point], index: usize) -> Option<bool> {
    let (a, b, c) = (path.get(index.checked_sub(1)?)?, path.get(index)?, path.get(index + 1)?);
    let (d1, d2) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
    let cross = d1[0] * d2[1] - d1[1] * d2[0];
    Some(cross < 0.0)
}

/// Where a landing's grip sits: the middle of its outer edge, out from the landing's point by that side's width, on the
/// outside of the turn.
pub(crate) fn landing_grip(path: &[Point], index: usize, outer_width_m: f64, unit_mm: f64) -> Option<Point> {
    let outer_left = outer_edge_is_left(path, index)?;
    let (a, b) = (path.get(index - 1)?, path.get(index)?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if len < 1e-9 {
        return None;
    }
    // The left normal of the arriving flight, and its right normal.
    let left = [-dy / len, dx / len];
    let n = if outer_left { left } else { [-left[0], -left[1]] };
    let out = outer_width_m / (unit_mm / 1000.0);
    Some([b[0] + n[0] * out, b[1] + n[1] * out, b[2]])
}

impl Curva {
    /// The landings of the selected stair, each with its place and where its grip is; a grip being dragged is at the
    /// pointer.
    fn landing_grips_at(&self) -> Vec<(usize, Point)> {
        let Some((id, path)) = self.selected_stair() else {
            return Vec::new();
        };
        let Some(opo_type) = self.doc.opo_object(id).map(|o| o.opo_type.clone()) else {
            return Vec::new();
        };
        let unit = self.doc.state().unit.millimetres();
        let held = self.stair_landing_drag.filter(|d| d.stair == id);
        landing_indices(&opo_type, &path)
            .into_iter()
            .filter_map(|index| {
                let left = outer_edge_is_left(&path, index)?;
                let width = self.side_width_of(id, left);
                let at = landing_grip(&path, index, width, unit)?;
                let at = match held {
                    Some(h) if h.index == index => h.drag.to,
                    _ => at,
                };
                Some((index, at))
            })
            .collect()
    }

    /// Paints the landing grips of the selected stair, with the wall corner marks.
    pub(crate) fn paint_landing_grips(&self, ui: &egui::Ui, pane: usize, rect: egui::Rect, size: [f64; 2]) {
        let camera = self.panes[pane].camera;
        let corners: Vec<[f64; 2]> = self
            .landing_grips_at()
            .into_iter()
            .filter_map(|(_, at)| camera.project(at, size))
            .collect();
        Curva::paint_wall_marks(ui, rect, &corners, &[]);
    }

    /// The landing grip under a screen point, with its drag started where the grip is.
    fn landing_grip_at(&self, pane: usize, size: [f64; 2], at: [f64; 2]) -> Option<LandingDrag> {
        let camera = self.panes[pane].camera;
        let (stair, _) = self.selected_stair()?;
        let items = self.landing_grips_at().into_iter().filter_map(|(index, p)| {
            camera.project(p, size).map(|s| ((index, p), s))
        });
        let (index, start) = nearest(items, at)?;
        Some(LandingDrag {
            stair,
            index,
            drag: CornerDrag::start(start),
        })
    }

    /// Writes the end of a landing drag: the landing slides along its arriving flight, as one undo step. A flight that
    /// would be too short is refused with its reason, and the stair keeps its landing.
    fn finish_landing_drag(&mut self, held: LandingDrag) {
        let Some((id, _)) = self.selected_stair().filter(|s| s.0 == held.stair) else {
            return;
        };
        if let Err(refusal) = move_landing_in_doc(&mut self.doc, id, held.index, held.drag.to) {
            let said = self.text.render(&refusal);
            self.processor.note(said);
        }
    }

    /// A press on a landing grip starts its drag, and the drop writes it. Returns true when it took the event.
    pub(crate) fn stair_landing_gesture(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if let Some(mut held) = self.stair_landing_drag.take() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return true;
            }
            if let Some(at) = self.point_under(ui, response, pane, size, &held.drag) {
                held.drag.drag_to(at);
            }
            if response.drag_stopped() {
                self.finish_landing_drag(held);
            } else {
                self.stair_landing_drag = Some(held);
            }
            return true;
        }
        let press = ui.input(|i| i.pointer.press_origin());
        let local = |p: egui::Pos2| {
            let l = p - response.rect.min;
            [f64::from(l.x), f64::from(l.y)]
        };
        if response.drag_started()
            && let Some(held) = press.and_then(|p| self.landing_grip_at(pane, size, local(p)))
        {
            self.stair_landing_drag = Some(held);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An L in millimetres: 3 m along x to its landing, which turns left to 3 m along y. The outer edge is on the right.
    fn l_left() -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]]
    }

    #[test]
    fn a_left_turn_has_its_outer_edge_on_the_right() {
        assert_eq!(outer_edge_is_left(&l_left(), 1), Some(false));
    }

    #[test]
    fn in_millimetres_the_grip_is_in_the_middle_of_the_outer_edge() {
        // The outer edge is on the right, 500 mm from the landing's point: the grip is at (3000, -500).
        let at = landing_grip(&l_left(), 1, 0.5, 1.0).expect("a grip");
        assert!((at[0] - 3000.0).abs() < 1e-9 && (at[1] + 500.0).abs() < 1e-9);
    }

    #[test]
    fn in_metres_the_same_grip_is_half_a_metre_out_from_the_landing() {
        let path = vec![[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 3.0, 0.0]];
        let at = landing_grip(&path, 1, 0.5, 1000.0).expect("a grip");
        assert!((at[0] - 3.0).abs() < 1e-9 && (at[1] + 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_straight_stair_has_no_landing_grip() {
        assert!(landing_indices(curva_architecture::stairs::STRAIGHT, &[[0.0; 3], [4000.0, 0.0, 0.0]]).is_empty());
    }
}
