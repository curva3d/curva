//! Moving a selected column's or beam's ends by one grip at each end of its path.
//!
//! A column stands on its first point and reaches up to its second: its base and top grips set
//! the heights, each kept at least `MIN_MM` from the other. A beam runs from its first point to its
//! second, and each of its ends is free: the end follows the pointer on the beam's own level, so it can reach another column. While it is dragged the length and the
//! angle in plan are shown. A typed number sets the length along the current direction. Shift keeps
//! the beam's axis, so the end only slides along the beam. Release commits the member as one undo
//! step, and Escape keeps it as it was.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE, PATH};
use curva_commands::DisplayMode;
use curva_document::Document;
use curva_kernel::Point;
use curva_viewport::{CPlane, SnapSet, constrained};

/// The least a column or beam may be, in millimetres, between its two ends.
pub(crate) const MIN_MM: f64 = 100.0;

/// The side of a beam end's grip, in pixels.
const GRIP: f32 = 9.0;

/// How near a beam end the pointer must be to take its grip, in pixels.
const REACH_PX: f32 = 12.0;

/// How near a level, in pixels, a column end snaps to its height.
const LEVEL_REACH_PX: f32 = 8.0;

/// Draws a grip square at `at`.
fn grip_square(painter: &egui::Painter, at: egui::Pos2, colour: egui::Color32) {
    let square = egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP));
    painter.rect_filled(square, 0.0, colour);
}

/// Which end of the member's path a grip is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum End {
    /// The first point: a column's base, a beam's first end.
    Start,
    /// The second point: a column's top, a beam's second end.
    End,
}

/// A column end being dragged in height.
pub(crate) type MemberDrag = crate::grip_drag::Drag<End>;

/// A beam end being dragged freely: the object and end, the point the end is at now, and what is
/// typed for its length.
#[derive(Clone, Debug, PartialEq)]
struct Free {
    object: u64,
    end: End,
    point: Point,
    typed: String,
}

/// A member's two path points, and whether it is a column (its ends move in height) or a beam.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Member {
    column: bool,
    a: Point,
    b: Point,
}

impl Member {
    fn end_point(&self, end: End) -> Point {
        match end {
            End::Start => self.a,
            End::End => self.b,
        }
    }

    /// The other end, which the grip does not move.
    fn anchor(&self, end: End) -> Point {
        match end {
            End::Start => self.b,
            End::End => self.a,
        }
    }

    /// A column's height at an end.
    fn height(&self, end: End) -> f64 {
        self.end_point(end)[2]
    }

    fn length(&self) -> f64 {
        let (a, b) = (self.a, self.b);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        d[0].hypot(d[1]).hypot(d[2])
    }

    /// The member with one end at `p`, the other end where it was.
    fn with_end(&self, end: End, p: Point) -> Member {
        Member {
            a: if end == End::Start { p } else { self.a },
            b: if end == End::End { p } else { self.b },
            ..*self
        }
    }

    /// The column with one end at a height `mm`, its plan position where it was.
    fn at_height(&self, end: End, mm: f64) -> Point {
        let p = self.end_point(end);
        [p[0], p[1], mm]
    }

    /// The column with one end moved to a height `mm`.
    fn moved_height(&self, end: End, mm: f64) -> Member {
        self.with_end(end, self.at_height(end, mm))
    }
}

/// The member of this id, or None for anything that is not a column or beam with two points.
fn member_of(doc: &Document, id: u64) -> Option<Member> {
    let object = doc
        .opo_object(id)
        .filter(|o| o.opo_type == COLUMN_TYPE || o.opo_type == BEAM_TYPE)?;
    let path = object.inputs.get(PATH)?;
    if path.len() != 2 {
        return None;
    }
    let member = Member {
        column: object.opo_type == COLUMN_TYPE,
        a: path[0],
        b: path[1],
    };
    (member.length() > f64::EPSILON).then_some(member)
}

/// Where a column's end may go in height, given the other end stays: `MIN_MM` from it.
fn clamp_height(member: &Member, end: End, mm: f64) -> f64 {
    match end {
        End::Start => mm.min(member.b[2] - MIN_MM),
        End::End => mm.max(member.a[2] + MIN_MM),
    }
}

/// A beam's end at `point`, held to `MIN_MM` from the anchor along the direction it is in. With
/// `keep_axis`, the point is first slid onto the beam's own line through the anchor.
pub(crate) fn beam_end_point(point: Point, anchor: Point, axis: Point, keep_axis: bool) -> Point {
    let along = |v: Point| v[0] * axis[0] + v[1] * axis[1] + v[2] * axis[2];
    let delta = [
        point[0] - anchor[0],
        point[1] - anchor[1],
        point[2] - anchor[2],
    ];
    let (dir, length) = if keep_axis {
        (axis, along(delta))
    } else {
        let len = delta[0].hypot(delta[1]).hypot(delta[2]);
        if len <= f64::EPSILON {
            (axis, MIN_MM)
        } else {
            ([delta[0] / len, delta[1] / len, delta[2] / len], len)
        }
    };
    let length = length.max(MIN_MM);
    [
        anchor[0] + dir[0] * length,
        anchor[1] + dir[1] * length,
        anchor[2] + dir[2] * length,
    ]
}

/// How close, in millimetres, a snap may be to the beam itself and still count as not on it.
const ON_BEAM_MM: f64 = 1.0;

/// Where a beam end lands: the snap, unless it lies on the beam itself, else the plane point.
fn pick_landing(hit: Option<Point>, plane: Option<Point>, beam: [Point; 2]) -> Option<Point> {
    match hit {
        Some(p) if distance_to_segment(p, beam[0], beam[1]) > ON_BEAM_MM => Some(p),
        _ => plane,
    }
}

/// The distance from a point to a segment, in millimetres.
fn distance_to_segment(at: Point, a: Point, b: Point) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len2: f64 = ab.iter().map(|v| v * v).sum();
    let t = if len2 <= f64::EPSILON {
        0.0
    } else {
        let ap = [at[0] - a[0], at[1] - a[1], at[2] - a[2]];
        ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / len2).clamp(0.0, 1.0)
    };
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    ((at[0] - q[0]).powi(2) + (at[1] - q[1]).powi(2) + (at[2] - q[2]).powi(2)).sqrt()
}

/// The angle of a beam in plan, in degrees from the model's x axis, for its direction from the
/// anchor to its end.
fn plan_angle(anchor: Point, end: Point) -> f64 {
    (end[1] - anchor[1]).atan2(end[0] - anchor[0]).to_degrees()
}

/// Sets a column's or beam's path, as one undo step. False when `id` is not a column or beam.
fn commit_member(doc: &mut Document, id: u64, member: &Member) -> bool {
    if member_of(doc, id).is_none() {
        return false;
    }
    let path = vec![member.a, member.b];
    doc.edit_opo(id, |o| {
        o.inputs.insert(PATH.to_owned(), path);
    });
    true
}

fn free_key(ui: &egui::Ui) -> egui::Id {
    ui.make_persistent_id("member end free")
}

impl Curva {
    /// Draws the end grips of the one selected column or beam, and runs their drags.
    pub(crate) fn paint_member_grips(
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
        let Some(member) = member_of(&self.doc, id) else {
            return;
        };
        // Escape ends a drag and keeps the member as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.ctx().data_mut(|d| d.remove::<Free>(free_key(ui)));
            if self
                .frames
                .member_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
            {
                self.frames.member_drag = None;
            }
        }
        if member.column {
            self.paint_column_ends(ui, pane, rect, size, id, member);
        } else {
            for end in [End::Start, End::End] {
                self.beam_end_drag(ui, pane, rect, size, id, member, end);
            }
        }
    }

    /// The column's base and top: each a grip that moves its height, on the shared grip.
    fn paint_column_ends(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        id: u64,
        member: Member,
    ) {
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let painter = ui.painter_at(rect);
        let levels: Vec<f64> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|l| l.elevation)
            .collect();
        for end in [End::Start, End::End] {
            let value = member.height(end);
            let shown = self
                .frames
                .member_drag
                .as_ref()
                .filter(|d| d.is(pane, id, end))
                .map_or(value, |d| d.now);
            let (Some(at), Some(up)) = (
                screen(member.at_height(end, shown)),
                screen(member.at_height(end, shown + 1000.0)),
            ) else {
                continue;
            };
            let spot = GripSpot {
                name: "column end",
                pane,
                object: id,
                key: end,
                drawn: at,
                per_metre: up - at,
                colour: theme::ACCENT,
                signed: false,
                handle: true,
                label: true,
            };
            let clamp = |mm: f64| clamp_height(&member, end, mm);
            let level_snap = |cursor: egui::Pos2| {
                levels.iter().copied().find(|&e| {
                    screen(member.at_height(end, e))
                        .is_some_and(|p| p.distance(cursor) <= LEVEL_REACH_PX)
                })
            };
            if let Some(now) = grip_drag::run_grip(
                ui,
                &painter,
                &mut self.frames.member_drag,
                &spot,
                value,
                &clamp,
                Some(&level_snap as &dyn Fn(egui::Pos2) -> Option<f64>),
            ) {
                commit_member(&mut self.doc, id, &member.moved_height(end, now));
            }
        }
    }

    /// One beam end, dragged freely: it follows the pointer on the beam's level, with the
    /// length and angle shown. Shift keeps the axis; a typed number sets the length.
    #[allow(clippy::too_many_arguments)]
    fn beam_end_drag(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        id: u64,
        member: Member,
        end: End,
    ) {
        let key = free_key(ui);
        let anchor = member.anchor(end);
        let axis = {
            let p = member.end_point(end);
            let d = [p[0] - anchor[0], p[1] - anchor[1], p[2] - anchor[2]];
            let len = d[0].hypot(d[1]).hypot(d[2]).max(f64::EPSILON);
            [d[0] / len, d[1] / len, d[2] / len]
        };
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let stored: Option<Free> = ui
            .ctx()
            .data(|d| d.get_temp(key))
            .filter(|f: &Free| f.object == id && f.end == end);
        let shown = stored.as_ref().map_or(member.end_point(end), |f| f.point);
        let Some(at) = screen(shown) else {
            return;
        };
        let area = egui::Rect::from_center_size(at, egui::Vec2::splat(REACH_PX));
        let response = ui.interact(
            area,
            ui.scope_id().with(("member end", id, end)),
            egui::Sense::click_and_drag(),
        );
        if response.drag_started() {
            let start = Free {
                object: id,
                end,
                point: shown,
                typed: String::new(),
            };
            ui.ctx().data_mut(|d| d.insert_temp(key, start));
        }
        let Some(mut free) = ui.ctx().data(|d| d.get_temp::<Free>(key)) else {
            return;
        };
        if free.object != id || free.end != end {
            return;
        }
        if response.drag_stopped() {
            ui.ctx().data_mut(|d| d.remove::<Free>(key));
            commit_member(&mut self.doc, id, &member.with_end(end, free.point));
            return;
        }
        if response.dragged() {
            let keep_axis = ui.input(|i| i.modifiers.shift);
            if let Some(target) =
                self.snapped_point_under(ui, &response, pane, size, anchor, [anchor, free.point])
            {
                free.point = beam_end_point(target, anchor, axis, keep_axis);
            }
            free.typed = grip_drag::typed_so_far(ui, &free.typed, false);
            apply_typed(&mut free, anchor);
            ui.ctx().data_mut(|d| d.insert_temp(key, free.clone()));
        }
        self.paint_beam_end_grip(ui, pane, rect, size, &free, anchor);
    }

    /// The plan point under the pointer on the beam's level: an object snap in reach that is not on
    /// the beam itself, else the plane point with Ortho from the anchor and grid snap, as the corner
    /// drags take it. Alt turns the snaps off and Shift flips Ortho.
    fn snapped_point_under(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        pane: usize,
        size: [f64; 2],
        anchor: Point,
        beam: [Point; 2],
    ) -> Option<Point> {
        let pos = ui.input(|i| i.pointer.interact_pos())?;
        let local = pos - response.rect.min;
        let level = CPlane {
            origin: [0.0, 0.0, anchor[2]],
            ..CPlane::WORLD_XY
        };
        let cursor = [f64::from(local.x), f64::from(local.y)];
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let view = &self.panes[pane];
        let hit = (!alt)
            .then(|| self.snap_for_member(pane, cursor, size, &level))
            .flatten();
        let plane = view.camera.plane_point(cursor, size, &level).map(|at| {
            constrained(
                &level,
                at,
                Some(anchor),
                self.ortho != shift,
                self.grid_snap,
            )
        });
        pick_landing(hit, plane, beam)
    }

    /// The object snap under the cursor in a pane, on the beam's level, as the corner drags take it.
    fn snap_for_member(
        &self,
        pane: usize,
        cursor: [f64; 2],
        size: [f64; 2],
        level: &CPlane,
    ) -> Option<Point> {
        let view = &self.panes[pane];
        let set = SnapSet {
            visible_only: !matches!(view.display, DisplayMode::Wireframe | DisplayMode::Ghosted),
            ..self.snaps
        };
        let hit = self.outlines.snap(&view.camera, cursor, size, &set, None)?;
        Some(if set.project {
            crate::aiming::onto(level, hit.point)
        } else {
            hit.point
        })
    }

    /// Draws a beam end's grip at its point, and while it is dragged its length and angle.
    fn paint_beam_end_grip(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        free: &Free,
        anchor: Point,
    ) {
        let camera = &self.panes[pane].camera;
        let Some(p) = camera.project(free.point, size) else {
            return;
        };
        let at = rect.min + egui::vec2(p[0] as f32, p[1] as f32);
        let painter = ui.painter_at(rect);
        grip_square(&painter, at, theme::GRIP_COLOUR);
        let length = Member {
            column: false,
            a: anchor,
            b: free.point,
        }
        .length();
        let text = format!("{length:.0} mm · {:.1}°", plan_angle(anchor, free.point));
        painter.text(
            at + egui::vec2(10.0, -10.0),
            egui::Align2::LEFT_BOTTOM,
            &text,
            egui::FontId::proportional(12.0),
            ui.visuals().text_color(),
        );
    }
}

/// The unit direction in plan from the anchor to a point, or the x axis for a point on the anchor.
fn plan_direction(anchor: Point, point: Point) -> Point {
    let d = [point[0] - anchor[0], point[1] - anchor[1], 0.0];
    let len = d[0].hypot(d[1]);
    if len <= f64::EPSILON {
        [1.0, 0.0, 0.0]
    } else {
        [d[0] / len, d[1] / len, 0.0]
    }
}

/// A typed length sets the end's length from the anchor along the direction it is in now.
fn apply_typed(free: &mut Free, anchor: Point) {
    let Some(mm) = grip_drag::typed_mm(&free.typed) else {
        return;
    };
    let along = plan_direction(anchor, free.point);
    let at = [
        anchor[0] + along[0] * mm,
        anchor[1] + along[1] * mm,
        anchor[2],
    ];
    free.point = beam_end_point(at, anchor, along, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(base: f64, top: f64) -> Member {
        Member {
            column: true,
            a: [0.0, 0.0, base],
            b: [0.0, 0.0, top],
        }
    }

    #[test]
    fn a_column_end_moves_in_height_and_keeps_its_minimum() {
        let c = column(0.0, 3000.0);
        assert_eq!(c.moved_height(End::End, 3500.0).b, [0.0, 0.0, 3500.0]);
        assert_eq!(clamp_height(&c, End::Start, 5000.0), 3000.0 - MIN_MM);
        assert_eq!(clamp_height(&column(0.0, 0.0), End::End, -50.0), MIN_MM);
    }

    #[test]
    fn a_free_beam_end_follows_the_pointer_and_keeps_its_length_minimum() {
        let anchor = [0.0, 0.0, 3000.0];
        let axis = [1.0, 0.0, 0.0];
        let p = beam_end_point([4000.0, 3000.0, 3000.0], anchor, axis, false);
        assert!(
            (p[0] - 4000.0).abs() < 1e-6 && (p[1] - 3000.0).abs() < 1e-6,
            "free: {p:?}"
        );
        assert_eq!(p[2], 3000.0, "the end stays on the beam's level");
        let tiny = beam_end_point([10.0, 0.0, 3000.0], anchor, axis, false);
        assert!((tiny[0] - MIN_MM).abs() < 1e-6, "held to the minimum");
    }

    #[test]
    fn shift_keeps_the_beams_axis() {
        let anchor = [0.0, 0.0, 3000.0];
        let axis = [1.0, 0.0, 0.0];
        let p = beam_end_point([4000.0, 3000.0, 3000.0], anchor, axis, true);
        assert!((p[0] - 4000.0).abs() < 1e-6, "slides along the beam");
        assert!(p[1].abs() < 1e-6, "the end is back on the axis: {p:?}");
    }

    #[test]
    fn the_angle_is_measured_in_plan_from_the_x_axis() {
        assert!((plan_angle([0.0; 3], [1.0, 1.0, 0.0]) - 45.0).abs() < 1e-9);
        assert!((plan_angle([0.0; 3], [0.0, 2.0, 0.0]) - 90.0).abs() < 1e-9);
    }

    #[test]
    fn a_member_shows_its_own_grips_and_no_generic_points() {
        let mut doc = Document::default();
        let column = doc.add_opo(
            curva_document::opo::OpoObject::new(COLUMN_TYPE)
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]),
        );
        assert_eq!(
            doc.points_on(&[column]),
            0,
            "a member shows its own grips only"
        );
        assert!(doc.shown_grips().is_empty());
    }

    #[test]
    fn a_beam_end_lands_on_a_snap_unless_it_is_on_the_beam_itself() {
        let beam = [[0.0, 0.0, 3000.0], [4000.0, 0.0, 3000.0]];
        let plane = Some([1.0, 1.0, 3000.0]);
        assert_eq!(
            pick_landing(Some([5000.0, 0.0, 3000.0]), plane, beam),
            Some([5000.0, 0.0, 3000.0]),
            "a snap to another point lands"
        );
        assert_eq!(
            pick_landing(Some([2000.0, 0.0, 3000.0]), plane, beam),
            plane,
            "a snap onto the beam itself is not taken"
        );
        assert_eq!(pick_landing(None, plane, beam), plane);
    }
}
