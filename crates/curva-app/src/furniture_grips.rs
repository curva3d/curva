//! A furniture piece's rotate grip and its distance to the nearest wall.
//!
//! The rotate grip sits at the piece's turn point: dragged, it turns the piece about its base point
//! and holds the turn to 15 degree steps; the scene's snapping applies to the pointer. Release sets
//! the turn point as one undo step, and Escape keeps the piece as it was. The distance to the nearest
//! wall is drawn from the base point to the wall's face, with its length shown in millimetres.
//! Typing that distance is not here yet.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::furniture::{BASE_POINT, TURN_POINT, is_furniture};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_kernel::Point;

/// The step a turn snaps to, in degrees.
const TURN_STEP_DEG: f64 = 15.0;

/// The side of the rotate grip, in pixels.
const GRIP: f32 = 9.0;

/// A turn being dragged: the piece and the angle it is turned to now, in radians.
#[derive(Clone, Debug, PartialEq)]
struct Turning {
    object: u64,
    angle: f64,
}

fn turning_key(ui: &egui::Ui) -> egui::Id {
    ui.make_persistent_id("furniture turn")
}

/// The angle snapped to the nearest 15 degree step, in radians.
pub(crate) fn snapped_angle(angle: f64) -> f64 {
    let step = TURN_STEP_DEG.to_radians();
    (angle / step).round() * step
}

/// The turn point for a piece turned to `angle` about `base`, at the radius its turn point has.
pub(crate) fn turned_point(base: Point, turn: Point, angle: f64) -> Point {
    let radius = (turn[0] - base[0]).hypot(turn[1] - base[1]);
    [
        base[0] + radius * angle.cos(),
        base[1] + radius * angle.sin(),
        turn[2],
    ]
}

/// The point on the segment `a`–`b` nearest `at`, in plan.
fn closest_on_segment(at: Point, a: Point, b: Point) -> Point {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq <= f64::EPSILON {
        0.0
    } else {
        (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / len_sq).clamp(0.0, 1.0)
    };
    [a[0] + dx * t, a[1] + dy * t, a[2]]
}

/// The nearest point of any wall's face to `at`, and its distance, in plan.
pub(crate) fn nearest_wall(doc: &Document, at: Point) -> Option<(f64, Point)> {
    let mut best: Option<(f64, Point)> = None;
    for object in &doc.state().objects {
        if doc
            .opo_object(object.id)
            .is_none_or(|w| w.opo_type != WALL_TYPE)
        {
            continue;
        }
        for pair in crate::wall_edit::corners(doc, object.id).windows(2) {
            let foot = closest_on_segment(at, pair[0], pair[1]);
            let d = (foot[0] - at[0]).hypot(foot[1] - at[1]);
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, foot));
            }
        }
    }
    best
}

/// Sets a furniture piece's turn point, as one undo step. False when `id` is not furniture.
pub(crate) fn commit_turn(doc: &mut Document, id: u64, turn: Point) -> bool {
    if !doc
        .opo_object(id)
        .is_some_and(|o| is_furniture(&o.opo_type))
    {
        return false;
    }
    doc.edit_opo(id, |o| {
        o.inputs.insert(TURN_POINT.to_owned(), vec![turn]);
    });
    true
}

impl Curva {
    /// The distance from the base to the nearest wall face, drawn and labelled.
    fn paint_wall_distance(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        (pane, id, rect, size): (usize, u64, egui::Rect, [f64; 2]),
        base: Point,
    ) {
        let Some((distance, foot)) = nearest_wall(&self.doc, base) else {
            return;
        };
        let (dx, dy) = (base[0] - foot[0], base[1] - foot[1]);
        let len = dx.hypot(dy);
        if len <= f64::EPSILON {
            return;
        }
        let normal = [dx / len, dy / len];
        let at_mm = |mm: f64| [foot[0] + normal[0] * mm, foot[1] + normal[1] * mm, foot[2]];
        let shown = self
            .frames
            .furniture_drag
            .as_ref()
            .filter(|d| d.is(pane, id, FurnitureGrip::Distance))
            .map_or(distance, |d| d.now);
        let camera = &self.panes[pane].camera;
        let screen = |p: Point| {
            camera
                .project(p, size)
                .map(|q| rect.min + egui::vec2(q[0] as f32, q[1] as f32))
        };
        let (Some(face), Some(at), Some(up)) = (
            screen(foot),
            screen(at_mm(shown)),
            screen(at_mm(shown + 1000.0)),
        ) else {
            return;
        };
        painter.line_segment([face, at], egui::Stroke::new(1.0, theme::ACCENT));
        let spot = GripSpot {
            name: "furniture distance",
            pane,
            object: id,
            key: FurnitureGrip::Distance,
            drawn: at,
            per_metre: up - at,
            colour: theme::ACCENT,
            signed: false,
            handle: true,
            label: true,
        };
        let clamp = |mm: f64| mm.max(0.0);
        if let Some(now) = grip_drag::run_grip(
            ui,
            painter,
            &mut self.frames.furniture_drag,
            &spot,
            distance,
            &clamp,
            None,
        ) {
            move_piece(&mut self.doc, id, normal, now - distance);
        }
    }

    /// The rotate grip's drag: it turns the piece as the pointer moves, and release commits the
    /// turn, as one undo step.
    fn turn_drag(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        (pane, size): (usize, [f64; 2]),
        id: u64,
        (base, turn, angle): (Point, Point, f64),
    ) {
        if response.drag_started() {
            let start = Turning { object: id, angle };
            ui.ctx().data_mut(|d| d.insert_temp(turning_key(ui), start));
        }
        if response.dragged()
            && let Some(mut turning) = ui.ctx().data(|d| d.get_temp::<Turning>(turning_key(ui)))
            && turning.object == id
            && let Some(target) = self.point_under(ui, response, pane, size, base[2], base)
        {
            turning.angle = snapped_angle((target[1] - base[1]).atan2(target[0] - base[0]));
            ui.ctx()
                .data_mut(|d| d.insert_temp(turning_key(ui), turning));
        }
        if response.drag_stopped() {
            let done = ui.ctx().data(|d| d.get_temp::<Turning>(turning_key(ui)));
            ui.ctx().data_mut(|d| d.remove::<Turning>(turning_key(ui)));
            if let Some(done) = done.filter(|t| t.object == id) {
                commit_turn(&mut self.doc, id, turned_point(base, turn, done.angle));
            }
        }
    }

    /// Draws the rotate grip and the distance to the nearest wall of the one selected piece, and
    /// runs the turn drag.
    pub(crate) fn paint_furniture_grips(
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
        let Some(piece) = self
            .doc
            .opo_object(id)
            .filter(|o| is_furniture(&o.opo_type))
        else {
            return;
        };
        let base = piece
            .inputs
            .get(BASE_POINT)
            .and_then(|v| v.first())
            .copied();
        let turn = piece
            .inputs
            .get(TURN_POINT)
            .and_then(|v| v.first())
            .copied();
        let (Some(base), Some(turn)) = (base, turn) else {
            return;
        };
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.ctx().data_mut(|d| d.remove::<Turning>(turning_key(ui)));
        }
        let stored: Option<Turning> = ui
            .ctx()
            .data(|d| d.get_temp(turning_key(ui)))
            .filter(|t: &Turning| t.object == id);
        let angle = stored
            .as_ref()
            .map_or((turn[1] - base[1]).atan2(turn[0] - base[0]), |t| t.angle);
        let handle = turned_point(base, turn, angle);
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let Some(at) = screen(handle) else {
            return;
        };
        let painter = ui.painter_at(rect);
        self.paint_wall_distance(ui, &painter, (pane, id, rect, size), base);
        let area = egui::Rect::from_center_size(at, egui::Vec2::splat(16.0));
        let response = ui.interact(
            area,
            ui.scope_id().with(("furniture turn", id)),
            egui::Sense::click_and_drag(),
        );
        painter.rect_filled(
            egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP)),
            0.0,
            theme::ACCENT,
        );
        self.turn_drag(ui, &response, (pane, size), id, (base, turn, angle));
        if let Some(turning) = stored.or_else(|| ui.ctx().data(|d| d.get_temp(turning_key(ui)))) {
            label(
                &painter,
                ui,
                at + egui::vec2(10.0, -10.0),
                &format!("{:.0}°", turning.angle.to_degrees().rem_euclid(360.0)),
            );
        }
    }
}

/// A label at a point, drawn above and to the right of it in the panel's text colour.
fn label(painter: &egui::Painter, ui: &egui::Ui, at: egui::Pos2, text: &str) {
    painter.text(
        at,
        egui::Align2::LEFT_BOTTOM,
        text,
        egui::FontId::proportional(13.0),
        ui.visuals().text_color(),
    );
}

/// Which control of a furniture piece: its distance to the nearest wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum FurnitureGrip {
    Distance,
}

/// A distance grip being dragged.
pub(crate) type FurnitureDrag = grip_drag::Drag<FurnitureGrip>;

/// Moves a piece by `mm` along a plan unit `normal`, its base and turn together, as one undo step.
fn move_piece(doc: &mut Document, id: u64, normal: [f64; 2], mm: f64) {
    let shift = |p: Point| [p[0] + normal[0] * mm, p[1] + normal[1] * mm, p[2]];
    doc.edit_opo(id, |o| {
        for key in [BASE_POINT, TURN_POINT] {
            if let Some(points) = o.inputs.get_mut(key) {
                for p in points.iter_mut() {
                    *p = shift(*p);
                }
            }
        }
    });
}
