//! The handles of the one selected object that has an outline (a slab now, a roof later), in the
//! view. A ring grip sits at the middle of each edge: dragging one moves that edge's two corners,
//! snapped as the scene is, as one undo step, and a double click adds a corner there.
//!
//! A corner is picked by a click. Delete then removes it, and a double click on a corner removes
//! it too. An outline keeps at least three corners, and a picked corner on a triangle says so.
//! Escape drops the pick. No double click starts a drag.

use crate::slab_edit::{add_corner, move_edge, outline_slot, remove_corner};
use crate::*;
use curva_kernel::Point;

/// The corner picked for removal: the object and the corner's index.
type Pick = (u64, usize);

fn pick_id(ui: &egui::Ui) -> egui::Id {
    ui.make_persistent_id("outline corner pick")
}

impl Curva {
    pub(crate) fn paint_outline_handles(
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
        let Some(object) = self.doc.opo_object(id) else {
            return;
        };
        let Some(slot) = outline_slot(&object.opo_type) else {
            return;
        };
        let Some(ring) = object.inputs.get(slot).cloned() else {
            return;
        };
        let n = ring.len();
        if n < 3 {
            return;
        }

        // Escape drops the pick; a Delete removes the picked corner, unless a text field has the keys.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.ctx().data_mut(|d| d.remove::<Pick>(pick_id(ui)));
        }
        let picked: Option<Pick> = ui.ctx().data(|d| d.get_temp(pick_id(ui)));
        let picked = picked.filter(|(object, _)| *object == id);
        if let Some((_, index)) = picked
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Delete))
            && remove_corner(&mut self.doc, id, slot, index)
        {
            ui.ctx().data_mut(|d| d.remove::<Pick>(pick_id(ui)));
            return;
        }

        let painter = grips::handle_painter(ui, rect);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };

        // The edge grips: a drag moves the edge, a double click adds a corner on it.
        for edge in 0..n {
            let (a, b) = (ring[edge], ring[(edge + 1) % n]);
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
            let Some(centre) = screen(mid) else {
                continue;
            };
            grips::handle_ring(&painter, centre, grips::GRIP_SIZE * 0.8);
            let area =
                egui::Rect::from_center_size(centre, egui::Vec2::splat(grips::GRIP_SIZE * 2.0));
            let response = ui.interact(
                area,
                ui.scope_id().with(("outline edge", id, edge)),
                egui::Sense::click_and_drag(),
            );
            if response.double_clicked() {
                add_corner(&mut self.doc, id, slot, edge, mid);
            } else if response.drag_stopped() {
                let level = |h: f64| CPlane {
                    origin: [0.0, 0.0, h],
                    ..CPlane::WORLD_XY
                };
                let local = |pos: egui::Pos2| {
                    [f64::from(pos.x - rect.min.x), f64::from(pos.y - rect.min.y)]
                };
                let Some(press) = ui.input(|i| i.pointer.press_origin()) else {
                    continue;
                };
                let start = camera.plane_point(local(press), size, &level(mid[2]));
                if let Some(start) = start {
                    if let Some(end) = self.point_under(ui, &response, pane, size, mid[2], start) {
                        let offset = [end[0] - start[0], end[1] - start[1]];
                        move_edge(&mut self.doc, id, slot, edge, offset);
                    }
                }
            }
        }

        // The corner grips: a drag moves the corner (the drag itself is run by the wall edit, as
        // it is for walls), a double click removes it, a click picks it. Only these three read
        // the corner, so no other layer senses it.
        for index in 0..n {
            let Some(centre) = screen(ring[index]) else {
                continue;
            };
            grips::handle_square(&painter, centre, grips::GRIP_SIZE);
            let area =
                egui::Rect::from_center_size(centre, egui::Vec2::splat(grips::GRIP_SIZE * 2.0));
            let response = ui.interact(
                area,
                ui.scope_id().with(("outline corner", id, index)),
                egui::Sense::click_and_drag(),
            );
            if response.drag_started() {
                self.corner_drag = Some(crate::wall_edit::CornerDrag {
                    slab: Some(id),
                    ..crate::wall_edit::CornerDrag::start(ring[index])
                });
            } else if response.double_clicked() {
                if remove_corner(&mut self.doc, id, slot, index) {
                    ui.ctx().data_mut(|d| d.remove::<Pick>(pick_id(ui)));
                } else {
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(pick_id(ui), (id, index)));
                }
            } else if response.clicked() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(pick_id(ui), (id, index)));
            }
            if picked.is_some_and(|(_, picked)| picked == index) {
                grips::handle_ring(&painter, centre, grips::GRIP_SIZE * 1.2);
                if n <= 3 {
                    grips::dimension_text(
                        &painter,
                        centre + egui::vec2(10.0, -10.0),
                        egui::Align2::LEFT_BOTTOM,
                        "An outline keeps at least three corners",
                        &grips::dimension_font(),
                        grips::dimension_colour(ui),
                    );
                }
            }
        }
    }
}
