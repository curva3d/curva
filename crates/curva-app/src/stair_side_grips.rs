//! The side grips of a selected stair, on screen: one grip on each side of its first flight. Dragging one sets that
//! side's width alone, the other side staying where it is; the drop writes it as one undo step, and a side narrower
//! than the minimum is refused with its reason. The arithmetic is in [`crate::stair_sides`].

use crate::stair_sides::{set_side_width, side_grip, width_at};
use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_architecture::stairs::{self, PATH};
use curva_kernel::Point;

/// A drag of one side grip of a stair.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SideDrag {
    /// The stair whose side it is.
    pub(crate) stair: u64,
    /// Whether the side is the left one.
    pub(crate) left: bool,
    /// Where the grip was when the drag began, and where it is now.
    pub(crate) drag: CornerDrag,
}

/// The width a side is taken to have when the stair has no value written for it: half a metre.
const DEFAULT_SIDE_M: f64 = 0.5;

impl Curva {
    /// The selected stair, its id and its path, when exactly one stair is selected.
    pub(crate) fn selected_stair(&self) -> Option<(u64, Vec<Point>)> {
        let [id] = self.doc.selection().as_slice() else {
            return None;
        };
        let stair = self
            .doc
            .opo_object(*id)
            .filter(|o| stairs::is_stair(&o.opo_type))?;
        let path = stair.inputs.get(PATH)?.clone();
        Some((*id, path))
    }

    /// A side's width in metres, as the stair has it.
    pub(crate) fn side_width_of(&self, id: u64, left: bool) -> f64 {
        let key = if left { "left_width" } else { "right_width" };
        self.doc
            .opo_object(id)
            .and_then(|o| o.values.get(key))
            .and_then(|v| v.as_f64())
            .unwrap_or(DEFAULT_SIDE_M)
    }

    /// The two side grips of the selected stair; a grip being dragged is at the pointer.
    fn side_grips_at(&self) -> Vec<(bool, Point)> {
        let Some((id, path)) = self.selected_stair() else {
            return Vec::new();
        };
        let unit = self.doc.state().unit.millimetres();
        let held = self.stair_side_drag.filter(|d| d.stair == id);
        [true, false]
            .into_iter()
            .filter_map(|left| {
                let width = self.side_width_of(id, left);
                let at = side_grip(&path, left, width, unit)?;
                let at = match held {
                    Some(h) if h.left == left => h.drag.to,
                    _ => at,
                };
                Some((left, at))
            })
            .collect()
    }

    /// Paints the side grips of the selected stair, with the wall corner marks.
    pub(crate) fn paint_stair_side_grips(&self, ui: &egui::Ui, pane: usize, rect: egui::Rect, size: [f64; 2]) {
        let camera = self.panes[pane].camera;
        let corners: Vec<[f64; 2]> = self
            .side_grips_at()
            .into_iter()
            .filter_map(|(_, at)| camera.project(at, size))
            .collect();
        Curva::paint_wall_marks(ui, rect, &corners, &[]);
    }

    /// The side grip under a screen point, with its drag started where the grip is.
    fn side_grip_at(&self, pane: usize, size: [f64; 2], at: [f64; 2]) -> Option<SideDrag> {
        let camera = self.panes[pane].camera;
        let (stair, _) = self.selected_stair()?;
        let items = self.side_grips_at().into_iter().filter_map(|(left, p)| {
            camera.project(p, size).map(|s| ((left, p), s))
        });
        let (left, start) = nearest(items, at)?;
        Some(SideDrag {
            stair,
            left,
            drag: CornerDrag::start(start),
        })
    }

    /// Writes the end of a side drag: the side's width is how far the pointer is from the centre line. A side
    /// narrower than the minimum is refused with its reason, and the stair keeps its width.
    fn finish_side_drag(&mut self, held: SideDrag) {
        let Some((id, path)) = self.selected_stair().filter(|s| s.0 == held.stair) else {
            return;
        };
        let unit = self.doc.state().unit.millimetres();
        let Some(metres) = width_at(&path, held.left, held.drag.to, unit) else {
            return;
        };
        if let Err(refusal) = set_side_width(&mut self.doc, id, held.left, metres) {
            let said = self.text.render(&refusal);
            self.processor.note(said);
        }
    }

    /// A press on a side grip starts its drag, and the drop writes it. Returns true when it took the event.
    pub(crate) fn stair_side_gesture(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if let Some(mut held) = self.stair_side_drag.take() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return true;
            }
            if let Some(at) = self.point_under(ui, response, pane, size, &held.drag) {
                held.drag.drag_to(at);
            }
            if response.drag_stopped() {
                self.finish_side_drag(held);
            } else {
                self.stair_side_drag = Some(held);
            }
            return true;
        }
        let press = ui.input(|i| i.pointer.press_origin());
        let local = |p: egui::Pos2| {
            let l = p - response.rect.min;
            [f64::from(l.x), f64::from(l.y)]
        };
        if response.drag_started()
            && let Some(held) = press.and_then(|p| self.side_grip_at(pane, size, local(p)))
        {
            self.stair_side_drag = Some(held);
            return true;
        }
        false
    }
}
