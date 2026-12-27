//! The handles of the one selected object that has an outline (a slab now, a roof later), in the
//! view. A ring grip sits at the middle of each edge: dragging one moves that edge's two corners,
//! snapped as the scene is, as one undo step, and a double click adds a corner there.
//!
//! A corner is picked by a click. Delete then removes it, and a double click on a corner removes
//! it too. An outline keeps at least three corners, and a picked corner on a triangle says so.
//! Escape drops the pick. No double click starts a drag.

use crate::slab_edit::{add_corner, move_edge, outline_slot, remove_corner};
use crate::*;
use curva_document::Document;
use curva_kernel::Point;

/// The corner picked for removal: the object and the corner's index.
type Pick = (u64, usize);

fn pick_id(ui: &egui::Ui) -> egui::Id {
    ui.make_persistent_id("outline corner pick")
}

/// Adds a corner on an edge. A corner added drops the pick: the pick is an index, and a corner
/// inserted before the picked one would leave it on the wrong corner, so Delete would remove that.
fn add_corner_and_drop_pick(
    ui: &egui::Ui,
    doc: &mut Document,
    id: u64,
    slot: &str,
    edge: usize,
    at: Point,
) -> bool {
    let added = add_corner(doc, id, slot, edge, at);
    if added {
        ui.ctx().data_mut(|d| d.remove::<Pick>(pick_id(ui)));
    }
    added
}

/// The outline's handles: the object, its slot and outline, and the view they are drawn in.
struct OutlineView<'a> {
    pane: usize,
    id: u64,
    slot: &'a str,
    rect: egui::Rect,
    size: [f64; 2],
    ring: &'a [Point],
    painter: &'a egui::Painter,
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

        // Escape during a drag only cancels the drag; a second Escape drops the pick. A Delete removes
        // the picked corner, unless a text field has the keys.
        let dragging = ui.input(|i| i.pointer.any_down());
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !dragging {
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
        // An outline too small on screen shows neither its dimensions nor its handles.
        let camera = &self.panes[pane].camera;
        let outline_px: Vec<egui::Pos2> = ring
            .iter()
            .filter_map(|&p| {
                camera
                    .project(p, size)
                    .map(|q| rect.min + egui::vec2(q[0] as f32, q[1] as f32))
            })
            .collect();
        if !crate::dimension_layout::shows_handles(crate::dimension_layout::screen_extent(
            &outline_px,
        )) {
            return;
        }
        let view = OutlineView {
            pane,
            id,
            slot,
            rect,
            size,
            ring: &ring,
            painter: &painter,
        };
        self.paint_edge_grips(ui, &view);
        self.paint_corner_grips(ui, &view, picked);
    }

    /// The edge grips: a drag moves the edge, a double click adds a corner on it. The grip slides
    /// along its edge when the gumball's square is nearer than its clearance.
    fn paint_edge_grips(&mut self, ui: &egui::Ui, view: &OutlineView) {
        let (pane, id, slot, rect, size) = (view.pane, view.id, view.slot, view.rect, view.size);
        let (ring, painter, n) = (view.ring, view.painter, view.ring.len());
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        // The gumball's scale squares, on screen: an edge grip slides off them.
        let avoid: Vec<egui::Pos2> = self
            .gumball()
            .map(|gumball| {
                gumball
                    .square_lines(camera, size)
                    .into_iter()
                    .map(|(_, [_, to])| rect.min + egui::vec2(to[0] as f32, to[1] as f32))
                    .collect()
            })
            .unwrap_or_default();

        for edge in 0..n {
            let (a, b) = (ring[edge], ring[(edge + 1) % n]);
            let (Some(sa), Some(sb)) = (screen(a), screen(b)) else {
                continue;
            };
            let t = crate::dimension_layout::slide_clear(sa, sb, 0.5, &avoid).unwrap_or(0.5);
            let t = f64::from(t);
            let mid = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2]];
            let Some(centre) = screen(mid) else {
                continue;
            };
            grips::handle_ring(painter, centre, grips::GRIP_SIZE * 0.8);
            let area = egui::Rect::from_center_size(
                centre,
                egui::Vec2::splat(crate::dimension_layout::REACH_PX),
            );
            let response = ui.interact(
                area,
                ui.scope_id().with(("outline edge", id, edge)),
                egui::Sense::click_and_drag(),
            );
            // Escape during the drag cancels it: an edge moves only on release, so a cancel leaves the
            // slab as it was.
            let cancel = ui.scope_id().with(("outline edge cancel", id, edge));
            if response.dragged() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                ui.ctx().data_mut(|d| d.insert_temp(cancel, true));
            }
            let cancelled = response.drag_stopped()
                && ui
                    .ctx()
                    .data_mut(|d| d.remove_temp::<bool>(cancel))
                    .unwrap_or(false);
            if response.double_clicked() {
                add_corner_and_drop_pick(ui, &mut self.doc, id, slot, edge, mid);
            } else if response.drag_stopped() && !cancelled {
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
                let now = ui.input(|i| i.pointer.interact_pos());
                if let Some(start) = start
                    && let Some(now) = now
                    && let Some(end) = camera.plane_point(local(now), size, &level(mid[2]))
                {
                    let offset = [end[0] - start[0], end[1] - start[1]];
                    move_edge(&mut self.doc, id, slot, edge, offset);
                }
            }
        }
    }

    /// The corner grips: a drag moves the corner (the drag itself is run by the wall edit, as it
    /// is for walls), a double click removes it, a click picks it. Only these three read the
    /// corner, so no other layer senses it. The grip is 9 px, and reacts within 16 px.
    fn paint_corner_grips(&mut self, ui: &egui::Ui, view: &OutlineView, picked: Option<Pick>) {
        let (pane, id, slot, size) = (view.pane, view.id, view.slot, view.size);
        let (ring, painter, n) = (view.ring, view.painter, view.ring.len());
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| view.rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        for (index, &point) in ring.iter().enumerate() {
            let Some(centre) = screen(point) else {
                continue;
            };
            grips::handle_square(painter, centre, CORNER_SIDE);
            let area = egui::Rect::from_center_size(
                centre,
                egui::Vec2::splat(crate::dimension_layout::REACH_PX),
            );
            let response = ui.interact(
                area,
                ui.scope_id().with(("outline corner", id, index)),
                egui::Sense::click_and_drag(),
            );
            if response.drag_started() {
                self.corner_drag = Some(crate::wall_edit::CornerDrag {
                    owner: Some(id),
                    ..crate::wall_edit::CornerDrag::start(point)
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
                grips::handle_ring(painter, centre, CORNER_SIDE * 0.8);
                if n <= 3 {
                    grips::dimension_text(
                        painter,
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

/// The side of a corner grip, in pixels.
use crate::ui_kit::GRIP_SIDE as CORNER_SIDE;

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::slabs::{BOUNDARY, SLAB_TYPE};
    use curva_document::opo::OpoObject;

    #[test]
    fn adding_a_corner_clears_the_picked_corner() {
        let mut doc = Document::default();
        let ring = vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        let id = doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, ring));
        let ctx = egui::Context::default();
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            // Corner 2 is picked, then a corner is added on edge 0, before it.
            ui.ctx()
                .data_mut(|d| d.insert_temp(pick_id(ui), (id, 2usize)));
            let added = add_corner_and_drop_pick(ui, &mut doc, id, BOUNDARY, 0, [3000.0, 0.0, 0.0]);
            assert!(added);
            let picked: Option<Pick> = ui.ctx().data(|d| d.get_temp(pick_id(ui)));
            assert_eq!(picked, None);
        });
        output.drop_without_applying_deltas();
        assert_eq!(
            doc.opo_object(id).expect("a slab").inputs[BOUNDARY].len(),
            5
        );
    }
}
