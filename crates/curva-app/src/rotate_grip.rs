//! The rotate grip: a round handle a fixed screen distance from the selected object's insertion
//! point, dragged to turn the object about the vertical axis through that point. It turns objects
//! that have one direction, such as furniture; a wall, a slab or anything hosted in a wall does not
//! turn this way. A drag snaps the turn to 15 degrees unless Alt is held, the turn can be typed,
//! and Escape leaves the object as it was. The turn is one undo step.

use crate::grip_drag::{Drag, typed_so_far};
use crate::ui_kit::GRIP_SIDE as GRIP;
use crate::ui_kit::{ROTATE_BELOW_TOP, ROTATE_EDGE, ROTATE_HANDLE_RADIUS, ROTATE_RADIUS};
use crate::*;
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_kernel::{Point, Similarity};
use eframe::egui;

/// The snap of a dragged turn, in degrees.
const SNAP_DEGREES: f64 = 15.0;

/// The point the object turns about: its insertion point when that lies on or within the object
/// seen from above (its box in plan, with a small margin), otherwise the middle of its base.
pub(crate) fn turning_point(origin: Point, plan: Option<(Point, Point)>) -> Point {
    const MARGIN: f64 = 50.0;
    let Some((low, high)) = plan else {
        return origin;
    };
    let inside = (0..2).all(|k| origin[k] >= low[k] - MARGIN && origin[k] <= high[k] + MARGIN);
    if inside {
        // On the base plane, under the insertion point.
        [
            origin[0],
            origin[1],
            plan.map_or(origin[2], |(low, _)| low[2]),
        ]
    } else {
        [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0, low[2]]
    }
}

/// Whether a handle at `at` lies in the free part of the view: inside it, a margin from the
/// edges, and below the top band where the command bar sits.
pub(crate) fn free_spot(at: egui::Pos2, rect: egui::Rect) -> bool {
    rect.shrink(ROTATE_EDGE).contains(at) && at.y > rect.min.y + ROTATE_BELOW_TOP
}

/// The object a rotate grip turns: its insertion point, and its facing in plan in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turnable {
    pub(crate) id: u64,
    pub(crate) origin: Point,
    pub(crate) facing: f64,
}

/// The one selected object the rotate grip turns, if it has a direction: a placed object that is
/// not a wall, a slab, or hosted in a wall.
pub(crate) fn turnable(doc: &Document, id: u64) -> Option<Turnable> {
    let object = doc.opo_object(id)?;
    if object.host.is_some()
        || object.opo_type.starts_with(WALL_TYPE)
        || object.opo_type.starts_with(SLAB_TYPE)
    {
        return None;
    }
    let m = object.placement;
    Some(Turnable {
        id,
        origin: [m[3][0], m[3][1], m[3][2]],
        facing: m[0][1].atan2(m[0][0]).to_degrees(),
    })
}

/// How the two plan axes show on screen at the object: the screen vectors of one metre along each.
/// It turns a plan angle into a screen direction, and a screen direction back into a plan angle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlanView {
    pub(crate) ex: egui::Vec2,
    pub(crate) ey: egui::Vec2,
}

impl PlanView {
    /// The plan view at `origin`, with `metre` model units in a metre. None when the view shows no
    /// plan (the axes are on one line on screen) or the point is off screen.
    pub(crate) fn between(
        screen: &dyn Fn(Point) -> Option<egui::Pos2>,
        origin: Point,
        metre: f64,
    ) -> Option<Self> {
        let o = screen(origin)?;
        let ex = screen([origin[0] + metre, origin[1], origin[2]])? - o;
        let ey = screen([origin[0], origin[1] + metre, origin[2]])? - o;
        let view = Self { ex, ey };
        (view.det().abs() > 1e-6).then_some(view)
    }

    fn det(&self) -> f64 {
        f64::from(self.ex.x * self.ey.y - self.ey.x * self.ex.y)
    }

    /// The screen direction, of unit length, of a plan angle in degrees.
    pub(crate) fn direction(&self, degrees: f64) -> egui::Vec2 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        (self.ex * cos as f32 + self.ey * sin as f32).normalized()
    }

    /// The plan angle in degrees of a screen vector, measured from the object on screen.
    pub(crate) fn angle_of(&self, v: egui::Vec2) -> f64 {
        let det = self.det();
        let (vx, vy) = (f64::from(v.x), f64::from(v.y));
        let a = (f64::from(self.ey.y) * vx - f64::from(self.ey.x) * vy) / det;
        let b = (-f64::from(self.ex.y) * vx + f64::from(self.ex.x) * vy) / det;
        b.atan2(a).to_degrees()
    }
}

/// A turn in degrees, brought into the range -180 to 180.
pub(crate) fn wrapped(degrees: f64) -> f64 {
    let turn = degrees.rem_euclid(360.0);
    if turn > 180.0 { turn - 360.0 } else { turn }
}

/// A turn snapped to 15 degrees, unless Alt is held.
pub(crate) fn snapped(degrees: f64, alt: bool) -> f64 {
    if alt {
        degrees
    } else {
        (degrees / SNAP_DEGREES).round() * SNAP_DEGREES
    }
}

/// A typed turn in degrees; None when it is not a finite number.
pub(crate) fn typed_degrees(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|d| d.is_finite())
}

/// The turn a drag has made so far, in degrees: the pointer's movement `offset` from where the
/// handle was grabbed, `grab` being the handle's screen vector from the object at that moment.
pub(crate) fn dragged_turn(view: &PlanView, grab: egui::Vec2, offset: egui::Vec2) -> f64 {
    wrapped(view.angle_of(grab + offset) - view.angle_of(grab))
}

/// Turns an object by `degrees` about the vertical axis through its insertion point, as one undo
/// step.
pub(crate) fn turn_object(doc: &mut Document, turn: &Turnable, degrees: f64) {
    let before = doc.state().clone();
    let selection = doc.selection();
    let change = Similarity::rotation(turn.origin, [0.0, 0.0, 1.0], degrees.to_radians());
    doc.transform(&[turn.id], &change);
    if doc.state() != &before {
        doc.record_change_with(before, &selection);
    }
}

/// Draws a rotate handle at `at`, and returns its response, which tells the drag made on it.
pub(crate) fn turn_handle(
    ui: &egui::Ui,
    painter: &egui::Painter,
    key: (&'static str, u64),
    at: egui::Pos2,
) -> egui::Response {
    let id = ui.scope_id().with(key);
    let square = egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP));
    let response = ui.interact(square.expand(4.0), id, egui::Sense::drag());
    let lit = response.hovered() || response.dragged();
    let fill = if lit {
        crate::theme::HANDLE
    } else {
        crate::theme::GRIP_COLOUR
    };
    grips::handle_square_in(painter, at, GRIP, fill);
    response
}

/// Draws the round rotate handle at `at`, with a thin line back to the turning point `from` while
/// it is hovered or dragged, and returns its response.
pub(crate) fn turn_handle_round(
    ui: &egui::Ui,
    painter: &egui::Painter,
    key: (&'static str, u64),
    at: egui::Pos2,
    from: egui::Pos2,
) -> egui::Response {
    let id = ui.scope_id().with(key);
    let square = egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP));
    let response = ui.interact(square.expand(4.0), id, egui::Sense::drag());
    let lit = response.hovered() || response.dragged();
    let colour = if lit {
        crate::theme::HANDLE
    } else {
        crate::theme::GRIP_COLOUR
    };
    if lit {
        painter.line_segment([from, at], crate::ui_kit::line_stroke(crate::theme::HANDLE));
    }
    // 14 px across, filled as the kit's handles are, with the kit's ring so it reads on light and dark.
    painter.circle_filled(at, ROTATE_HANDLE_RADIUS, colour);
    grips::handle_ring(painter, at, ROTATE_HANDLE_RADIUS);
    response
}

/// Runs the drag and the typing of one rotate handle, whose drag is kept in `slot`. `grab` is the
/// handle's screen vector from the object where the drag began. Returns the turn to make when the
/// drag or the typing ends, if it is not nothing.
pub(crate) fn turn_drag(
    ui: &egui::Ui,
    slot: &mut Option<Drag<()>>,
    pane: usize,
    id: u64,
    response: &egui::Response,
    view: &PlanView,
    grab: egui::Vec2,
) -> Option<f64> {
    if response.drag_started() {
        *slot = Some(Drag::begin(pane, id, (), 0.0));
    }
    if response.dragged()
        && let Some(mut current) = slot.clone()
        && current.is(pane, id, ())
    {
        current.offset += response.drag_delta();
        if current.typed.is_empty() {
            let alt = ui.input(|i| i.modifiers.alt);
            current.now = snapped(dragged_turn(view, grab, current.offset), alt);
        }
        let typed = typed_so_far(ui, &current.typed, true);
        if typed != current.typed {
            current.typed = typed;
            if let Some(degrees) = typed_degrees(&current.typed) {
                current.now = wrapped(degrees);
            }
        }
        *slot = Some(current);
    }
    let live = slot.as_ref().is_some_and(|d| d.is(pane, id, ()));
    let typing = slot.as_ref().is_some_and(|d| !d.typed.is_empty());
    let enter = live && typing && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if !live || !(response.drag_stopped() || enter) {
        return None;
    }
    let done = slot.take()?;
    (done.now.abs() > f64::EPSILON).then_some(done.now)
}

/// Turns the handle to the opposite side of the object when its usual spot is near an edge or under
/// the command bar.
fn facing_free_side(
    turn: Turnable,
    centre: egui::Pos2,
    view: &PlanView,
    rect: egui::Rect,
) -> Turnable {
    let base = if free_spot(centre + view.direction(turn.facing) * ROTATE_RADIUS, rect) {
        turn.facing
    } else {
        turn.facing + 180.0
    };
    Turnable {
        facing: base,
        ..turn
    }
}

/// The turn in degrees, written beside a rotate handle while it is dragged or typed.
fn paint_turn_label(painter: &egui::Painter, at: egui::Pos2, degrees: f64, colour: egui::Color32) {
    painter.text(
        at + egui::vec2(10.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        format!("{degrees:.1}°"),
        crate::ui_kit::dimension_font(),
        colour,
    );
}

impl Curva {
    /// Draws the rotate grip of the one selected object that turns, and runs its drag.
    pub(crate) fn paint_rotate_grip(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let turn = match selected.as_slice() {
            [only] => turnable(&self.doc, *only),
            _ => None,
        };
        let Some(turn) = turn else {
            self.frames.rotate_drag = None;
            self.frames.rotate_hot = false;
            return;
        };
        // The gumball already turns the object, so the handle shows only when it is off.
        if self.gumball().is_some() {
            self.frames.rotate_drag = None;
            self.frames.rotate_hot = false;
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.rotate_drag = None;
        }
        let unit_mm = self.doc.state().unit.millimetres();
        let point = turning_point(turn.origin, self.outlines.bounds_of(&[turn.id]));
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let (Some(centre), Some(view)) = (
            screen(point),
            PlanView::between(&screen, point, 1000.0 / unit_mm),
        ) else {
            return;
        };
        let turn = facing_free_side(turn, centre, &view, rect);
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let drag = self
            .frames
            .rotate_drag
            .clone()
            .filter(|d| d.is(pane, turn.id, ()));
        let amount = drag.as_ref().map_or(0.0, |d| d.now);
        let at = centre + view.direction(turn.facing + amount) * ROTATE_RADIUS;
        let response = turn_handle_round(ui, &painter, ("rotate grip", turn.id), at, centre);
        self.frames.rotate_hot = response.hovered() || response.dragged();
        let grab = view.direction(turn.facing) * ROTATE_RADIUS;
        let done = turn_drag(
            ui,
            &mut self.frames.rotate_drag,
            pane,
            turn.id,
            &response,
            &view,
            grab,
        );
        if let Some(degrees) = done {
            turn_object(&mut self.doc, &turn, degrees);
        }
        if let Some(drag) = self
            .frames
            .rotate_drag
            .as_ref()
            .filter(|d| d.is(pane, turn.id, ()))
        {
            paint_turn_label(&painter, at, drag.now, colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_turning_point_is_the_insertion_point_when_it_lies_on_the_object() {
        let plan = Some(([0.0, 0.0, 0.0], [6000.0, 200.0, 3000.0]));
        assert_eq!(
            turning_point([3000.0, 100.0, 0.0], plan),
            [3000.0, 100.0, 0.0]
        );
    }

    #[test]
    fn the_turning_point_is_the_middle_of_the_base_when_the_insertion_point_is_outside() {
        let plan = Some(([0.0, 0.0, 10.0], [6000.0, 200.0, 3000.0]));
        assert_eq!(
            turning_point([9000.0, -9000.0, 0.0], plan),
            [3000.0, 100.0, 10.0]
        );
    }

    #[test]
    fn with_no_plan_box_the_insertion_point_is_kept() {
        assert_eq!(turning_point([1.0, 2.0, 3.0], None), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn a_handle_near_an_edge_or_under_the_command_bar_is_not_free() {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 1000.0));
        assert!(free_spot(egui::pos2(800.0, 500.0), rect));
        assert!(!free_spot(egui::pos2(800.0, 100.0), rect));
        assert!(!free_spot(egui::pos2(10.0, 500.0), rect));
        assert!(!free_spot(egui::pos2(1590.0, 500.0), rect));
    }
    use curva_document::Unit;
    use curva_document::opo::OpoObject;

    /// A plan view as a top view shows it: one metre is 10 pixels, east is right, north is up.
    fn top_view() -> PlanView {
        PlanView {
            ex: egui::vec2(10.0, 0.0),
            ey: egui::vec2(0.0, -10.0),
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn the_angle_of_a_screen_vector_is_the_plan_angle_from_the_east() {
        let view = top_view();
        assert!(close(view.angle_of(egui::vec2(10.0, 0.0)), 0.0));
        assert!(
            close(view.angle_of(egui::vec2(0.0, -10.0)), 90.0),
            "north is up"
        );
        assert!(close(view.angle_of(egui::vec2(-10.0, 0.0)).abs(), 180.0));
        let there = view.direction(60.0);
        assert!(
            close(view.angle_of(there * 50.0), 60.0),
            "direction and angle agree"
        );
    }

    #[test]
    fn a_drag_turns_by_the_angle_the_pointer_sweeps_and_alt_stops_the_snap() {
        let view = top_view();
        let grab = view.direction(0.0) * ROTATE_RADIUS;
        // Up and right of the grab: the pointer has swept 45 degrees north of east.
        let turned = dragged_turn(&view, grab, egui::vec2(0.0, -90.0));
        assert!(close(turned, 45.0), "{turned}");
        assert!(close(snapped(turned, false), 45.0));
        assert!(close(snapped(22.0, false), 15.0), "22 snaps to 15");
        assert!(close(snapped(23.0, false), 30.0), "23 snaps to 30");
        assert!(close(snapped(22.0, true), 22.0), "Alt keeps the angle");
    }

    #[test]
    fn a_turn_wraps_into_the_half_circle() {
        assert!(close(wrapped(190.0), -170.0));
        assert!(close(wrapped(-190.0), 170.0));
        assert!(close(wrapped(30.0), 30.0));
    }

    #[test]
    fn a_typed_angle_is_read_in_degrees_and_a_bad_one_is_none() {
        assert_eq!(typed_degrees("45"), Some(45.0));
        assert_eq!(typed_degrees("-90"), Some(-90.0));
        assert_eq!(typed_degrees("-"), None);
    }

    /// A chair placed at a point, with its facing given as the x axis of its placement.
    fn chair(doc: &mut Document, at: Point) -> u64 {
        let id = doc.add_opo(OpoObject::new("Chair"));
        doc.edit_opo(id, |o| {
            o.placement = [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [at[0], at[1], at[2], 1.0],
            ];
        });
        id
    }

    #[test]
    fn a_turned_object_is_one_undo_step_and_turns_about_its_insertion_point() {
        let mut doc = Document::default();
        let id = chair(&mut doc, [1000.0, 2000.0, 0.0]);
        let before = doc.opo_object(id).expect("the chair").placement;
        let turn = turnable(&doc, id).expect("a chair turns");
        turn_object(&mut doc, &turn, 90.0);
        let after = doc.opo_object(id).expect("the chair").placement;
        assert!(close(turnable(&doc, id).expect("still").facing, 90.0));
        assert!(
            close(after[3][0], 1000.0) && close(after[3][1], 2000.0),
            "it stays put"
        );
        assert!(doc.undo(), "one undo takes the turn back");
        assert_eq!(doc.opo_object(id).expect("the chair").placement, before);
    }

    #[test]
    fn the_metre_model_turns_the_same_angle() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let id = chair(&mut doc, [1.0, 2.0, 0.0]);
        let turn = turnable(&doc, id).expect("a chair turns");
        assert!(close(turn.origin[0], 1.0) && close(turn.origin[1], 2.0));
        turn_object(&mut doc, &turn, -45.0);
        let facing = turnable(&doc, id).expect("still").facing;
        assert!(close(facing, -45.0), "{facing}");
        assert!(close(
            doc.opo_object(id).expect("the chair").placement[3][0],
            1.0
        ));
    }

    #[test]
    fn walls_and_slabs_do_not_turn_this_way() {
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new(WALL_TYPE));
        let slab = doc.add_opo(OpoObject::new(SLAB_TYPE));
        assert_eq!(turnable(&doc, wall), None);
        assert_eq!(turnable(&doc, slab), None);
    }
}
