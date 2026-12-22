//! The handles of a selected slab in the view: a ring grip at the middle of each edge of its
//! outline. Dragging one moves that edge's two corners, snapped as the scene is, as one undo step.
//! A double click on it adds a corner there. Corners are dragged as before, in `wall_edit`.

use crate::*;
use curva_architecture::slabs::{BOUNDARY, SLAB_TYPE};

impl Curva {
    pub(crate) fn paint_slab_handles(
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
        let Some(slab) = self.doc.opo_object(id).filter(|o| o.opo_type == SLAB_TYPE) else {
            return;
        };
        let Some(ring) = slab.inputs.get(BOUNDARY).cloned() else {
            return;
        };
        let n = ring.len();
        if n < 3 {
            return;
        }
        let painter = grips::handle_painter(ui, rect);
        for edge in 0..n {
            let (a, b) = (ring[edge], ring[(edge + 1) % n]);
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
            let camera = &self.panes[pane].camera;
            let Some(p) = camera.project(mid, size) else {
                continue;
            };
            let centre = rect.min + egui::vec2(p[0] as f32, p[1] as f32);
            grips::handle_ring(&painter, centre, grips::GRIP_SIZE * 0.8);
            let area =
                egui::Rect::from_center_size(centre, egui::Vec2::splat(grips::GRIP_SIZE * 2.0));
            let response = ui.interact(
                area,
                ui.scope_id().with(("slab edge", id, edge)),
                egui::Sense::click_and_drag(),
            );
            if response.double_clicked() {
                crate::slab_edit::add_corner(&mut self.doc, id, BOUNDARY, edge, mid);
            }
            if response.drag_stopped() {
                let level = |h: f64| CPlane {
                    origin: [0.0, 0.0, h],
                    ..CPlane::WORLD_XY
                };
                let local = |pos: egui::Pos2| {
                    [f64::from(pos.x - rect.min.x), f64::from(pos.y - rect.min.y)]
                };
                let press = ui.input(|i| i.pointer.press_origin());
                let Some(press) = press else {
                    continue;
                };
                let start = self.panes[pane]
                    .camera
                    .plane_point(local(press), size, &level(mid[2]));
                let end = self.point_under(ui, &response, pane, size, mid[2], start.unwrap_or(mid));
                if let (Some(start), Some(end)) = (start, end) {
                    let offset = [end[0] - start[0], end[1] - start[1]];
                    crate::slab_edit::move_edge(&mut self.doc, id, BOUNDARY, edge, offset);
                }
            }
        }
    }
}
