//! The handles of the one selected object that has an outline (a slab now, a roof later), in the
//! view. Each straight side has a ring grip at its middle: dragging it moves the side, a double
//! click adds a corner there. Each arc has a grip on its middle, dragged to bend it; each circle
//! has a grip at its centre and one on its edge, dragged to set the radius. Corners are picked
//! by a click, and Delete, or a double click, removes one.
//!
//! Every drag is one undo step, and Escape during a drag cancels it. The edits are made by
//! [`crate::slab_edit`], which writes through the document's loop edits, so arcs and circles keep
//! their shape.

use crate::slab_edit::{add_corner, drag_arc, move_edge, outline_slot, remove_corner, set_circle};
use crate::*;
use curva_document::loops::StoredEdge;
use curva_kernel::Point;

/// The corner picked for removal: the object and the corner's index.
type Pick = (u64, usize);

fn pick_id(ui: &egui::Ui) -> egui::Id {
    ui.make_persistent_id("outline corner pick")
}

/// The outline's handles: the object, its slot and edges, and the view they are drawn in.
struct OutlineView<'a> {
    pane: usize,
    id: u64,
    slot: &'a str,
    rect: egui::Rect,
    size: [f64; 2],
    edges: &'a [StoredEdge],
    painter: &'a egui::Painter,
}

/// The plane point under the pointer at height `z`, given as the screen position `pos`.
fn plane_at(
    camera: &Camera,
    rect: egui::Rect,
    size: [f64; 2],
    pos: egui::Pos2,
    z: f64,
) -> Option<Point> {
    let level = CPlane {
        origin: [0.0, 0.0, z],
        ..CPlane::WORLD_XY
    };
    let local = [f64::from(pos.x - rect.min.x), f64::from(pos.y - rect.min.y)];
    camera.plane_point(local, size, &level)
}

/// A drag that is not cancelled by Escape. Escape during the drag marks it, and a cancelled drag
/// changes nothing.
fn drag_cancelled(ui: &egui::Ui, response: &egui::Response, key: egui::Id) -> bool {
    if response.dragged() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui.ctx().data_mut(|d| d.insert_temp(key, true));
    }
    response.drag_stopped()
        && ui
            .ctx()
            .data_mut(|d| d.remove_temp::<bool>(key))
            .unwrap_or(false)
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
        let Some(ring) = object.slot_points(slot) else {
            return;
        };
        let edges = object.slot_loop(slot);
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
            edges: &edges,
            painter: &painter,
        };
        self.paint_edge_grips(ui, &view);
        self.paint_corner_grips(ui, &view, picked);
    }

    /// The edge grips, one per edge: a straight side's middle, an arc's middle, a circle's centre
    /// and its edge. A straight side's grip slides along the side when the gumball's square is
    /// nearer than its clearance.
    fn paint_edge_grips(&mut self, ui: &egui::Ui, view: &OutlineView) {
        let avoid: Vec<egui::Pos2> = self
            .gumball()
            .map(|gumball| {
                let camera = &self.panes[view.pane].camera;
                gumball
                    .square_lines(camera, view.size)
                    .into_iter()
                    .map(|(_, [_, to])| view.rect.min + egui::vec2(to[0] as f32, to[1] as f32))
                    .collect()
            })
            .unwrap_or_default();
        for (index, edge) in view.edges.iter().enumerate() {
            match *edge {
                StoredEdge::Line { start, end } => {
                    self.paint_side_grip(ui, view, index, start, end, &avoid);
                }
                StoredEdge::Arc { through, .. } => {
                    self.paint_arc_grip(ui, view, index, through);
                }
                StoredEdge::Circle {
                    centre, radius, x, ..
                } => {
                    let on_edge = std::array::from_fn(|i| centre[i] + x[i] * radius);
                    self.paint_circle_grips(ui, view, index, centre, on_edge);
                }
                StoredEdge::Curve { .. } | StoredEdge::Other(_) => {}
            }
        }
    }

    /// A straight side's grip: a drag moves the side, a double click adds a corner on it.
    fn paint_side_grip(
        &mut self,
        ui: &egui::Ui,
        view: &OutlineView,
        edge: usize,
        a: Point,
        b: Point,
        avoid: &[egui::Pos2],
    ) {
        let (id, slot, rect, size) = (view.id, view.slot, view.rect, view.size);
        let camera = &self.panes[view.pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let (Some(sa), Some(sb)) = (screen(a), screen(b)) else {
            return;
        };
        let t = f64::from(crate::dimension_layout::slide_clear(sa, sb, 0.5, avoid).unwrap_or(0.5));
        let mid = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2]];
        let Some(centre) = screen(mid) else {
            return;
        };
        grips::handle_ring(view.painter, centre, grips::GRIP_SIZE * 0.8);
        let area = egui::Rect::from_center_size(
            centre,
            egui::Vec2::splat(crate::dimension_layout::REACH_PX),
        );
        let response = ui.interact(
            area,
            ui.scope_id().with(("outline edge", id, edge)),
            egui::Sense::click_and_drag(),
        );
        let cancel = ui.scope_id().with(("outline edge cancel", id, edge));
        let cancelled = drag_cancelled(ui, &response, cancel);
        if response.double_clicked() {
            add_corner(&mut self.doc, id, slot, edge, mid);
        } else if response.drag_stopped() && !cancelled {
            let Some(press) = ui.input(|i| i.pointer.press_origin()) else {
                return;
            };
            let start = plane_at(camera, rect, size, press, mid[2]);
            let now = ui.input(|i| i.pointer.interact_pos());
            if let Some(start) = start
                && let Some(now) = now
                && let Some(end) = plane_at(camera, rect, size, now, mid[2])
            {
                move_edge(
                    &mut self.doc,
                    id,
                    slot,
                    edge,
                    [end[0] - start[0], end[1] - start[1]],
                );
            }
        }
    }

    /// An arc's grip on its middle: a drag bends the arc through the pointer.
    fn paint_arc_grip(&mut self, ui: &egui::Ui, view: &OutlineView, edge: usize, through: Point) {
        let (id, slot, rect, size) = (view.id, view.slot, view.rect, view.size);
        let camera = &self.panes[view.pane].camera;
        let Some(centre) = camera
            .project(through, size)
            .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        else {
            return;
        };
        grips::handle_ring(view.painter, centre, grips::GRIP_SIZE * 0.8);
        let area = egui::Rect::from_center_size(
            centre,
            egui::Vec2::splat(crate::dimension_layout::REACH_PX),
        );
        let response = ui.interact(
            area,
            ui.scope_id().with(("outline arc", id, edge)),
            egui::Sense::click_and_drag(),
        );
        let cancel = ui.scope_id().with(("outline arc cancel", id, edge));
        if drag_cancelled(ui, &response, cancel) {
            return;
        }
        if response.drag_stopped()
            && let Some(now) = ui.input(|i| i.pointer.interact_pos())
            && let Some(to) = plane_at(camera, rect, size, now, through[2])
        {
            drag_arc(&mut self.doc, id, slot, edge, [to[0], to[1], through[2]]);
        }
    }

    /// A circle's two grips: its centre, dragged to move it, and a point on its edge, dragged to
    /// set its radius.
    fn paint_circle_grips(
        &mut self,
        ui: &egui::Ui,
        view: &OutlineView,
        edge: usize,
        centre: Point,
        on_edge: Point,
    ) {
        let (id, slot, rect, size) = (view.id, view.slot, view.rect, view.size);
        let camera = &self.panes[view.pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        for (part, at) in [("centre", centre), ("radius", on_edge)] {
            let Some(pos) = screen(at) else {
                continue;
            };
            grips::handle_ring(view.painter, pos, grips::GRIP_SIZE * 0.8);
            let area = egui::Rect::from_center_size(
                pos,
                egui::Vec2::splat(crate::dimension_layout::REACH_PX),
            );
            let response = ui.interact(
                area,
                ui.scope_id().with(("outline circle", part, id, edge)),
                egui::Sense::click_and_drag(),
            );
            let cancel = ui
                .scope_id()
                .with(("outline circle cancel", part, id, edge));
            if drag_cancelled(ui, &response, cancel) || !response.drag_stopped() {
                continue;
            }
            let Some(now) = ui.input(|i| i.pointer.interact_pos()) else {
                continue;
            };
            let Some(to) = plane_at(camera, rect, size, now, centre[2]) else {
                continue;
            };
            if part == "centre" {
                set_circle(
                    &mut self.doc,
                    id,
                    slot,
                    edge,
                    Some([to[0], to[1], centre[2]]),
                    None,
                );
            } else {
                let radius = (to[0] - centre[0]).hypot(to[1] - centre[1]);
                set_circle(&mut self.doc, id, slot, edge, None, Some(radius));
            }
        }
    }

    /// The corner grips: a drag moves the corner (the drag itself is run by the wall edit, as it
    /// is for walls), a double click removes it, a click picks it. Only these three read the
    /// corner, so no other layer senses it. The grip is 9 px, and reacts within 16 px. A circle
    /// has no corners.
    fn paint_corner_grips(&mut self, ui: &egui::Ui, view: &OutlineView, picked: Option<Pick>) {
        let (pane, id, slot, size) = (view.pane, view.id, view.slot, view.size);
        let painter = view.painter;
        let corners: Vec<(usize, Point)> = view
            .edges
            .iter()
            .enumerate()
            .filter_map(|(index, edge)| match *edge {
                StoredEdge::Line { start, .. } | StoredEdge::Arc { start, .. } => {
                    Some((index, start))
                }
                _ => None,
            })
            .collect();
        let n = corners.len();
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| view.rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        for &(index, point) in &corners {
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
