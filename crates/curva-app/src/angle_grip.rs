//! The angle grip: a value handle whose drag turns its value by the pointer's angle around its
//! anchor, taken in plan, or where the pointer's sight meets the plane through the anchor in 3D.
//! The value steps by 15 degrees unless Alt is held, and is written as one undo step on release.

use crate::column_grips::COLUMN_ROLL;
use crate::grip_drag;
use crate::grips;
use crate::object_handles::{Canvas, ValueHandle, anchor_point, plan_dir, point_along};
use crate::*;
use curva_viewport::CPlane;

/// An angle drag in progress: the pointer's angle around the anchor when it began, the value then, and
/// the value now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AngleDrag {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) index: usize,
    pub(crate) start: f64,
    pub(crate) first: f64,
    pub(crate) now: f64,
}

/// The value an angle grip ends at: the value it began at, turned by the pointer's angle since the
/// drag began, in 15 degree steps unless Alt is held, and kept within the grip's range.
fn turned_value(first: f64, start: f64, angle: f64, alt: bool, value: &ValueHandle) -> f64 {
    let turned = (angle - start + 540.0).rem_euclid(360.0) - 180.0;
    let raw = first + turned;
    let stepped = if alt {
        raw
    } else {
        (raw / value.step).round() * value.step
    };
    stepped.clamp(value.min, value.max)
}

impl Curva {
    /// Draws an angle grip beside its anchor; its drag turns the value, written once on release.
    /// Shows the turn beside the pointer while it is dragged.
    fn draw_angle_label(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        key: (usize, u64, usize),
        value: &ValueHandle,
    ) {
        let (pane, object, index) = key;
        let live = self
            .frames
            .object_angle_drag
            .as_ref()
            .filter(|d| d.pane == pane && d.object == object && d.index == index)
            .map(|d| d.now);
        if let Some(now) = live {
            let text = format!("{} {:.*}{}", value.label, value.decimals, now, value.unit);
            grip_drag::draw_drag_label(ui, painter, &text);
        }
    }

    pub(crate) fn paint_angle_grip(
        &mut self,
        ui: &egui::Ui,
        view: Canvas,
        object: u64,
        index: usize,
        value: &ValueHandle,
        points: &[Point],
    ) {
        let Canvas { pane, rect, size } = view;
        let unit_mm = self.doc.state().unit.millimetres();
        let Some(stored) = self.doc.opo_object(object).map(|o| (value.read)(o)) else {
            return;
        };
        let screen = |p: Point| {
            self.panes[pane]
                .camera
                .project(p, size)
                .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
        };
        let centre = anchor_point(points, value.anchor);
        let plan = self.doc.opo_object(object).and_then(|o| plan_dir(value, o));
        let grip_at = point_along(points, value, unit_mm, value.offset_mm, plan);
        let Some(grip) = screen(grip_at) else {
            return;
        };
        // The angle where the pointer's sight meets the plane through the base, so 3D holds too.
        let plane = CPlane {
            origin: centre,
            ..CPlane::WORLD_XY
        };
        let camera = &self.panes[pane].camera;
        let angle_of = |pos: egui::Pos2| -> Option<f64> {
            let screen = [(pos.x - rect.min.x) as f64, (pos.y - rect.min.y) as f64];
            let p = camera.plane_point(screen, size, &plane)?;
            Some((p[1] - centre[1]).atan2(p[0] - centre[0]).to_degrees())
        };
        let id = egui::Id::new(("object angle grip", object, index));
        let hit = egui::Rect::from_center_size(grip, egui::vec2(18.0, 18.0));
        let response = ui.interact(hit, id, egui::Sense::drag());
        if response.drag_started()
            && let Some(pos) = response.interact_pointer_pos()
            && let Some(start) = angle_of(pos)
        {
            self.frames.object_angle_drag = Some(crate::object_handles::AngleDrag {
                pane,
                object,
                index,
                start,
                first: stored,
                now: stored,
            });
        }
        let alt = ui.input(|i| i.modifiers.alt);
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos())
            && let Some(angle) = angle_of(pos)
            && let Some(drag) = self.frames.object_angle_drag.as_mut()
            && drag.pane == pane
            && drag.object == object
            && drag.index == index
        {
            drag.now = turned_value(drag.first, drag.start, angle, alt, value);
        }
        let painter = grips::handle_painter(ui, rect);
        painter.circle_filled(grip, 5.0, grips::dimension_colour(ui));
        self.draw_angle_label(ui, &painter, (pane, object, index), value);
        self.member_dimension_at(ui, (pane, object, index), value, grip);
        // Escape ends the turn and leaves the value as it was: no write on release.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.object_angle_drag = None;
        }
        if response.drag_stopped()
            && let Some(drag) = self.frames.object_angle_drag.take()
            && drag.pane == pane
            && drag.object == object
            && drag.index == index
        {
            let now = drag.now;
            self.doc.edit_opo(object, |o| (value.write)(o, now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An angle grip turns in 15 degree steps, free with Alt, and a drag across 180 degrees turns the
    /// short way round.
    #[test]
    fn an_angle_grip_steps_in_fifteens_unless_alt_is_held() {
        assert_eq!(turned_value(0.0, 0.0, 20.0, false, &COLUMN_ROLL), 15.0);
        assert_eq!(turned_value(0.0, 0.0, 20.0, true, &COLUMN_ROLL), 20.0);
        assert_eq!(turned_value(0.0, 170.0, -170.0, true, &COLUMN_ROLL), 20.0);
    }

    /// A column's width runs along its turn in plan and its depth across it: at a turn of 90 degrees
    /// the width runs along +y and the depth along -x.
    #[test]
    fn a_column_width_runs_along_its_turn_and_its_depth_across() {
        let mut object = OpoObject::new(COLUMN_TYPE);
        object.values.insert("roll".to_owned(), json!(90.0));
        let width = plan_dir(&COLUMN_WIDTH, &object).expect("a direction");
        let depth = plan_dir(&COLUMN_DEPTH, &object).expect("a direction");
        assert!(width[0].abs() < 1e-9 && (width[1] - 1.0).abs() < 1e-9);
        assert!((depth[0] + 1.0).abs() < 1e-9 && depth[1].abs() < 1e-9);
    }

    /// A centred column's width grip sits half the width out, so the drag doubles its effect; a
    /// column justified to a face keeps its grip at the full width.
    #[test]
    fn a_centred_width_grip_sits_half_its_width_out() {
        let centred = OpoObject::new(COLUMN_TYPE);
        let mut justified = OpoObject::new(COLUMN_TYPE);
        justified
            .values
            .insert("justification_h".to_owned(), json!("left"));
        assert_eq!(grip_scale(&COLUMN_WIDTH, &centred), 0.5);
        assert_eq!(grip_scale(&COLUMN_WIDTH, &justified), 1.0);
        assert_eq!(value_pos_mm(&COLUMN_WIDTH, 2000.0, 0.5), 1000.0);
    }
}
