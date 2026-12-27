//! The handles of the one selected railing or stair, in the view.
//!
//! Each path point is a handle, as a wall corner is: a drag moves that point along the plan, with
//! the object snap and the grid or ortho, and the move goes through the same mover as the points
//! display (F10): the object is made again from its path, as one undo step on release. Escape
//! cancels a drag. A height grip sits above the object's top and is dragged or typed over with
//! digits, as a wall's height is. A railing's height is the height of its top rail; a stair's is
//! its total rise, and the number of steps follows by the stair's own rule. A stair also has a
//! width grip beside its first point; a railing has none.

use crate::grip_drag::{self, Drag, GripSpot};
use crate::*;
use curva_architecture::railings::height_mm;
use curva_architecture::stairs::is_stair;
use curva_commands::DisplayMode;
use curva_document::opo::PATH;
use curva_kernel::Point;
use curva_viewport::{CPlane, SnapSet, constrained};
use serde_json::{Value, json};

/// The height steps by this much, in millimetres, as the drag goes.
const HEIGHT_STEP: f64 = 10.0;
/// The width steps by this much, in millimetres, as the drag goes.
const WIDTH_STEP: f64 = 5.0;
/// How far beside the first point, in millimetres, a stair's width grip sits.
const WIDTH_OFFSET_MM: f64 = 300.0;

/// A path point being dragged: which point, where it was and where it is now.
#[derive(Clone, Debug)]
pub(crate) struct PointDrag {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) index: usize,
    pub(crate) from: Point,
    pub(crate) to: Point,
}

/// The height drag of the selected object.
pub(crate) type HeightDrag = Drag<()>;

/// A railing's or stair's path and height, as the handles read them.
struct ObjectSpot {
    path: Vec<Point>,
    /// Whether the object is a stair, whose height is its rise.
    stair: bool,
    height_mm: f64,
    /// The unit normal of the first segment in plan, to the left of the path.
    normal: [f64; 2],
    width_mm: f64,
}

/// The path and stored height of a railing or stair with two path points, or None for anything else.
fn object_spot(doc: &Document, object: u64) -> Option<ObjectSpot> {
    let found = doc
        .opo_object(object)
        .filter(|o| o.opo_type.starts_with("railing") || is_stair(&o.opo_type))?;
    let path = found.inputs.get(PATH)?.clone();
    if path.len() < 2 {
        return None;
    }
    let (first, second) = (path[0], path[1]);
    let (dx, dy) = (second[0] - first[0], second[1] - first[1]);
    let len = dx.hypot(dy);
    if len <= f64::EPSILON {
        return None;
    }
    let stair = is_stair(&found.opo_type);
    let width_mm = found
        .values
        .get("width")
        .and_then(Value::as_f64)
        .map_or(1000.0, |m| m * 1000.0);
    let height_mm = if stair {
        found
            .values
            .get("rise_value")
            .and_then(Value::as_f64)
            .map_or(3000.0, |m| m * 1000.0)
    } else {
        height_mm(&found.values)
    };
    Some(ObjectSpot {
        path,
        stair,
        height_mm,
        normal: [-dy / len, dx / len],
        width_mm,
    })
}

/// Writes a stair's width, in metres: its whole width, and the two sides of its walkline.
pub(crate) fn write_width(doc: &mut Document, object: u64, metres: f64) {
    doc.edit_opo(object, |o| {
        o.values.insert("width".to_owned(), json!(metres));
        o.values
            .insert("left_width".to_owned(), json!(metres / 2.0));
        o.values
            .insert("right_width".to_owned(), json!(metres / 2.0));
    });
}

/// Writes a height, in metres, as the object stores it: a railing's `height`, or a stair's total
/// rise as a typed value, which its steps then follow.
pub(crate) fn write_height(doc: &mut Document, object: u64, metres: f64) {
    let stair = doc
        .opo_object(object)
        .is_some_and(|o| is_stair(&o.opo_type));
    doc.edit_opo(object, |o| {
        if stair {
            o.values.insert("rise_mode".to_owned(), json!("value"));
            o.values.insert("rise_value".to_owned(), json!(metres));
        } else {
            o.values.insert("height".to_owned(), json!(metres));
        }
    });
}

/// The point of the path that is `mm` above the object's top point, in model units.
fn top_of(spot: &ObjectSpot, unit_mm: f64, mm: f64) -> Point {
    let last = spot.path[spot.path.len() - 1];
    let first = spot.path[0];
    // A stair rises from its first point to the top of its last; a railing stands on its path.
    let base = if spot.stair { last } else { first };
    [base[0], base[1], base[2] + mm / unit_mm]
}

impl Curva {
    /// Draws the handles of the one selected railing or stair, and runs their drags. Nothing is drawn
    /// for no selection, several objects or any other object.
    pub(crate) fn paint_object_handles(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [only] = selected.as_slice() else {
            self.frames.object_height_drag = None;
            self.frames.object_point_drag = None;
            return;
        };
        let object = *only;
        let Some(spot) = object_spot(&self.doc, object) else {
            return;
        };
        // Escape ends a drag and leaves the object as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.object_height_drag = None;
            self.frames.object_point_drag = None;
        }
        self.paint_path_points(ui, pane, rect, size, object, &spot.path);
        self.paint_height_grip(ui, pane, rect, size, object, &spot);
        if spot.stair {
            self.paint_width_grip(ui, pane, rect, size, object, &spot);
        }
    }

    /// Draws a stair's width grip beside its first point and runs its drag.
    fn paint_width_grip(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        object: u64,
        spot: &ObjectSpot,
    ) {
        let unit_mm = self.doc.state().unit.millimetres();
        let drag = self.frames.object_width_drag.clone();
        let shown = drag
            .as_ref()
            .filter(|d| d.is(pane, object, ()))
            .map_or(spot.width_mm, |d| d.now);
        let first = spot.path[0];
        let beside = |along: f64| -> Point {
            let k = 1.0 / unit_mm;
            [
                first[0] + spot.normal[0] * along * k,
                first[1] + spot.normal[1] * along * k,
                first[2],
            ]
        };
        let placed = {
            let camera = &self.panes[pane].camera;
            let screen = |p: Point| {
                camera
                    .project(p, size)
                    .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
            };
            screen(beside(WIDTH_OFFSET_MM)).zip(screen(beside(WIDTH_OFFSET_MM + 1000.0)))
        };
        let Some((centre, across)) = placed else {
            return;
        };
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let grip = GripSpot {
            name: "stair width grip",
            pane,
            object,
            key: (),
            drawn: centre,
            per_metre: across - centre,
            colour,
            signed: false,
            handle: true,
            label: false,
        };
        let clamp = |mm: f64| ((mm / WIDTH_STEP).round() * WIDTH_STEP).max(WIDTH_STEP);
        let dragging = drag.is_some();
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.object_width_drag,
            &grip,
            spot.width_mm,
            &clamp,
            None,
        ) {
            write_width(&mut self.doc, object, now / 1000.0);
        }
        if dragging {
            grips::dimension_text(
                &painter,
                centre + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                &format!("Width {shown:.0} mm"),
                &grips::dimension_font(),
                colour,
            );
        }
    }

    /// Draws each path point as a handle and runs its drag, which moves that point and nothing else.
    fn paint_path_points(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        object: u64,
        path: &[Point],
    ) {
        let painter = grips::handle_painter(ui, rect);
        for (index, at) in path.iter().enumerate() {
            let project = |p: Point| {
                self.panes[pane]
                    .camera
                    .project(p, size)
                    .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
            };
            let Some(centre) = project(*at) else {
                continue;
            };
            let shown = match &self.frames.object_point_drag {
                Some(d) if d.pane == pane && d.object == object && d.index == index => d.to,
                _ => *at,
            };
            let shown_centre = project(shown).unwrap_or(centre);
            grips::handle_square(&painter, shown_centre, crate::ui_kit::GRIP_SIDE);
            let area =
                egui::Rect::from_center_size(centre, egui::Vec2::splat(crate::ui_kit::REACH_PX));
            let id = ui.id().with(("object point", object, index));
            let response = ui.interact(area, id, egui::Sense::drag());
            if response.drag_started() {
                self.frames.object_point_drag = Some(PointDrag {
                    pane,
                    object,
                    index,
                    from: *at,
                    to: *at,
                });
            }
            if response.dragged() {
                self.drag_point_to_pointer(ui, rect, pane, size, object, index);
            }
            if response.drag_stopped()
                && let Some(drag) = self.frames.object_point_drag.take()
            {
                self.commit_point(drag);
            }
        }
    }

    /// Moves the dragged point to the pointer: the object snap, or the plane point constrained as a
    /// wall corner is. Alt turns the snap off.
    fn drag_point_to_pointer(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        pane: usize,
        size: [f64; 2],
        object: u64,
        index: usize,
    ) {
        let Some(drag) = self
            .frames
            .object_point_drag
            .as_ref()
            .filter(|d| d.pane == pane && d.object == object && d.index == index)
            .cloned()
        else {
            return;
        };
        let Some(to) = self.point_under(ui, rect, pane, size, drag.from) else {
            return;
        };
        if let Some(current) = self.frames.object_point_drag.as_mut() {
            current.to = to;
        }
    }

    /// The point under the pointer on the drag's level, snapped when there is a snap in reach.
    fn point_under(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        pane: usize,
        size: [f64; 2],
        from: Point,
    ) -> Option<Point> {
        let pos = ui.input(|i| i.pointer.interact_pos())?;
        let local = pos - rect.min;
        let cursor = [f64::from(local.x), f64::from(local.y)];
        let level = CPlane {
            origin: [0.0, 0.0, from[2]],
            ..CPlane::WORLD_XY
        };
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let hit = (!alt)
            .then(|| self.snap_for_point(pane, cursor, size, &level))
            .flatten();
        let plane = self.panes[pane]
            .camera
            .plane_point(cursor, size, &level)
            .map(|at| constrained(&level, at, Some(from), self.ortho != shift, self.grid_snap));
        hit.or(plane)
    }

    /// The object snap under the cursor in a pane, on the drag's level, as a wall corner takes it.
    fn snap_for_point(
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

    /// Ends a point drag: the point moves to where it was dropped, through the points mover, as one
    /// undo step. Nothing changes when the point did not move.
    fn commit_point(&mut self, drag: PointDrag) {
        let delta = [
            drag.to[0] - drag.from[0],
            drag.to[1] - drag.from[1],
            drag.to[2] - drag.from[2],
        ];
        if delta == [0.0, 0.0, 0.0] {
            return;
        }
        let before = self.doc.state().clone();
        match self.doc.grips_reshaped(&[(drag.object, drag.index)], |p| {
            [p[0] + delta[0], p[1] + delta[1], p[2] + delta[2]]
        }) {
            Ok(made) => {
                for (id, shape) in made {
                    self.doc.replace_shape(id, shape);
                }
                self.doc.refresh_history();
                self.doc.record_change(before);
            }
            Err(error) => self.processor.note(error.to_string()),
        }
    }

    /// Draws the height grip above the object's top and runs its drag.
    fn paint_height_grip(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        object: u64,
        spot: &ObjectSpot,
    ) {
        let unit_mm = self.doc.state().unit.millimetres();
        let drag = self.frames.object_height_drag.clone();
        let shown = drag
            .as_ref()
            .filter(|d| d.is(pane, object, ()))
            .map_or(spot.height_mm, |d| d.now);
        let placed = {
            let camera = &self.panes[pane].camera;
            let screen = |p: Point| {
                camera
                    .project(p, size)
                    .map(|s| rect.min + egui::vec2(s[0] as f32, s[1] as f32))
            };
            let top = top_of(spot, unit_mm, shown);
            let above = top_of(spot, unit_mm, shown + 1000.0);
            screen(top).zip(screen(above))
        };
        let Some((centre, up)) = placed else {
            return;
        };
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let grip = GripSpot {
            name: "object height grip",
            pane,
            object,
            key: (),
            drawn: centre,
            per_metre: up - centre,
            colour,
            signed: false,
            handle: true,
            label: false,
        };
        let clamp = |mm: f64| ((mm / HEIGHT_STEP).round() * HEIGHT_STEP).max(HEIGHT_STEP);
        let dragging = drag.is_some();
        if let Some(now) = grip_drag::run_grip(
            ui,
            &painter,
            &mut self.frames.object_height_drag,
            &grip,
            spot.height_mm,
            &clamp,
            None,
        ) {
            write_height(&mut self.doc, object, now / 1000.0);
        }
        if dragging {
            grips::dimension_text(
                &painter,
                centre + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                &format!("Height {shown:.0} mm"),
                &grips::dimension_font(),
                colour,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::railings::RAILING_TYPE;
    use curva_architecture::stairs::STRAIGHT;
    use curva_document::opo::OpoObject;

    fn stair(doc: &mut Document) -> u64 {
        let path: Vec<Point> = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        doc.add_opo(OpoObject::new(STRAIGHT).with_input(PATH, path))
    }

    /// A typed total height of a stair is stored as its rise, with the rise mode set to the value, so
    /// its steps follow the stair's own rule from that total.
    #[test]
    fn a_typed_stair_height_is_stored_as_the_total_rise() {
        let mut doc = Document::default();
        let id = stair(&mut doc);
        write_height(&mut doc, id, 2.7);
        let values = &doc.opo_object(id).expect("the stair").values;
        assert_eq!(values.get("rise_value").and_then(Value::as_f64), Some(2.7));
        assert_eq!(
            values.get("rise_mode").and_then(Value::as_str),
            Some("value")
        );
    }

    /// A typed stair width is stored as the whole width and as the two sides of its walkline.
    #[test]
    fn a_typed_stair_width_is_stored_as_the_whole_and_its_two_sides() {
        let mut doc = Document::default();
        let id = stair(&mut doc);
        write_width(&mut doc, id, 1.2);
        let values = &doc.opo_object(id).expect("the stair").values;
        assert_eq!(values.get("width").and_then(Value::as_f64), Some(1.2));
        assert_eq!(values.get("left_width").and_then(Value::as_f64), Some(0.6));
        assert_eq!(values.get("right_width").and_then(Value::as_f64), Some(0.6));
    }

    #[test]
    fn a_typed_railing_height_is_stored_as_its_height() {
        let mut doc = Document::default();
        let path: Vec<Point> = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let id = doc.add_opo(OpoObject::new(RAILING_TYPE).with_input(PATH, path));
        write_height(&mut doc, id, 1.1);
        let values = &doc.opo_object(id).expect("the railing").values;
        assert_eq!(values.get("height").and_then(Value::as_f64), Some(1.1));
    }
}
