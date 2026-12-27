//! The rotate grip of a straight wall: a round handle a fixed screen distance from the wall's middle,
//! dragged to turn the wall about that middle. Both ends turn with it, and a wall joined at an end
//! moves its end with it, as a corner drag does. Doors and windows keep their distance along the
//! wall, since they are placed from its path. A turn that would move a locked wall, or a wall joined to
//! a locked one, is refused, and the handle says why. A drag snaps to 15 degrees unless Alt is held,
//! the angle can be typed, Escape leaves the wall as it was, and the turn is one undo step.

use crate::grip_drag::{Drag, typed_so_far};
use crate::handle_layout::{self, Handle};
use crate::rotate_grip::{PlanView, RADIUS, dragged_turn, snapped, typed_degrees, wrapped};
use crate::ui_kit::GRIP_SIDE as GRIP;
use crate::wall_edit::{corners, move_corner_in_doc, walls};
use crate::wall_handles;
use crate::*;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;
use eframe::egui;

/// The message key when the wall is not straight, with exactly two ends.
pub(crate) const NOT_STRAIGHT: &str = "error.wallrotate.straight";

/// The message key when the wall, or a wall joined to one of its ends, is locked.
pub(crate) const LOCKED: &str = "error.wallrotate.locked";

/// The handle sits this many degrees from the wall's direction, on the side away from the flip arrow.
const SIDE_TURN: f64 = -90.0;

/// The least screen distance, in pixels, between the handle and any other handle of the wall.
const GAP: f32 = 24.0;

/// A turn smaller than this is no turn at all, in degrees.
const NO_TURN: f64 = 1e-9;

/// A straight wall that turns: its id and its two ends in plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WallTurn {
    pub(crate) id: u64,
    pub(crate) start: Point,
    pub(crate) end: Point,
}

impl WallTurn {
    /// The middle of the wall, about which it turns.
    pub(crate) fn middle(&self) -> Point {
        [
            (self.start[0] + self.end[0]) / 2.0,
            (self.start[1] + self.end[1]) / 2.0,
            (self.start[2] + self.end[2]) / 2.0,
        ]
    }

    /// The direction of the wall in plan, in degrees, from its start to its end.
    pub(crate) fn facing(&self) -> f64 {
        (self.end[1] - self.start[1])
            .atan2(self.end[0] - self.start[0])
            .to_degrees()
    }
}

/// The straight wall `id` as a turn: a wall with exactly two ends that are apart. None for anything
/// else.
pub(crate) fn wall_turn(doc: &Document, id: u64) -> Option<WallTurn> {
    let wall = doc
        .opo_object(id)
        .filter(|o| o.opo_type.starts_with(WALL_TYPE))?;
    let path = wall.inputs.get(PATH)?;
    if path.len() != 2 {
        return None;
    }
    let (start, end) = (path[0], path[1]);
    if (start[0] - end[0]).hypot(start[1] - end[1]) <= f64::EPSILON {
        return None;
    }
    Some(WallTurn { id, start, end })
}

/// Turns the two ends of a wall by `degrees` about its middle, in plan. The height of each end is
/// kept.
pub(crate) fn turned_ends(turn: &WallTurn, degrees: f64) -> (Point, Point) {
    let mid = turn.middle();
    let (sin, cos) = degrees.to_radians().sin_cos();
    let turn_point = |p: Point| -> Point {
        let (dx, dy) = (p[0] - mid[0], p[1] - mid[1]);
        [
            mid[0] + cos * dx - sin * dy,
            mid[1] + sin * dx + cos * dy,
            p[2],
        ]
    };
    (turn_point(turn.start), turn_point(turn.end))
}

/// Whether an object is locked.
fn is_locked(doc: &Document, id: u64) -> bool {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .is_some_and(|o| o.locked)
}

/// Why a turn of this wall must be refused, or None when it may go ahead: the wall is locked, or a
/// wall joined at either of its ends is.
pub(crate) fn locked_reason(doc: &Document, turn: &WallTurn) -> Option<&'static str> {
    if is_locked(doc, turn.id) {
        return Some(LOCKED);
    }
    for end in [turn.start, turn.end] {
        let joined = walls(doc)
            .into_iter()
            .filter(|&wall| corners(doc, wall).contains(&end));
        if joined.into_iter().any(|wall| is_locked(doc, wall)) {
            return Some(LOCKED);
        }
    }
    None
}

/// Turns a straight wall by `degrees` about its middle, as one undo step. Each end moves with
/// `move_corner_in_doc`, so the walls joined at an end move with it. Err gives the message key of
/// the refusal, and nothing changes then.
pub(crate) fn turn_wall(doc: &mut Document, id: u64, degrees: f64) -> Result<(), &'static str> {
    let turn = wall_turn(doc, id).ok_or(NOT_STRAIGHT)?;
    if let Some(reason) = locked_reason(doc, &turn) {
        return Err(reason);
    }
    if degrees.abs() <= NO_TURN {
        return Ok(());
    }
    let (start, end) = turned_ends(&turn, degrees);
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    move_corner_in_doc(doc, turn.start, start);
    move_corner_in_doc(doc, turn.end, end);
    doc.squash_undo(mark, before);
    Ok(())
}

impl Curva {
    /// Draws the rotate grip of the one selected straight wall, and runs its drag.
    pub(crate) fn paint_wall_rotate(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let turn = match selected.as_slice() {
            [only] => wall_turn(&self.doc, *only),
            _ => None,
        };
        let Some(turn) = turn else {
            self.frames.wall_rotate_drag = None;
            self.frames.wall_rotate_refusal = None;
            return;
        };
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.frames.wall_rotate_drag = None;
            self.frames.wall_rotate_refusal = None;
        }
        let unit_mm = self.doc.state().unit.millimetres();
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let middle = turn.middle();
        let (Some(centre), Some(view)) = (
            screen(middle),
            PlanView::between(&screen, middle, 1000.0 / unit_mm),
        ) else {
            return;
        };
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let drag = self
            .frames
            .wall_rotate_drag
            .clone()
            .filter(|d| d.is(pane, turn.id, ()));
        let amount = drag.as_ref().map_or(0.0, |d| d.now);
        let side = view.direction(turn.facing() + SIDE_TURN + amount);
        let mut handles = Vec::new();
        handles.extend(
            self.gumball()
                .and_then(|g| screen(g.centre))
                .map(Handle::fixed),
        );
        handles.extend(
            wall_handles::grip_screen_points(&self.doc, turn.id, &screen, unit_mm)
                .into_iter()
                .map(Handle::fixed),
        );
        handles.push(Handle::movable(centre + side * RADIUS));
        handle_layout::settle(&mut handles, side, GAP);
        let at = handles.last().map_or(centre, |h| h.at);

        let key = ui.scope_id().with(("wall rotate grip", turn.id));
        let square = egui::Rect::from_center_size(at, egui::Vec2::splat(GRIP));
        let response = ui.interact(square.expand(4.0), key, egui::Sense::drag());
        let lit = response.hovered() || response.dragged();
        let fill = if lit {
            crate::theme::HANDLE
        } else {
            crate::theme::GRIP_COLOUR
        };
        grips::handle_square_in(&painter, at, GRIP, fill);

        if response.drag_started() {
            self.frames.wall_rotate_refusal = None;
            self.frames.wall_rotate_grab = Some(at - centre);
            self.frames.wall_rotate_drag = Some(Drag::begin(pane, turn.id, (), 0.0));
        }
        if response.dragged()
            && let Some(mut current) = self.frames.wall_rotate_drag.clone()
            && current.is(pane, turn.id, ())
        {
            current.offset += response.drag_delta();
            if current.typed.is_empty() {
                let grab = self
                    .frames
                    .wall_rotate_grab
                    .unwrap_or_else(|| view.direction(turn.facing() + SIDE_TURN) * RADIUS);
                let alt = ui.input(|i| i.modifiers.alt);
                current.now = snapped(dragged_turn(&view, grab, current.offset), alt);
            }
            let typed = typed_so_far(ui, &current.typed, true);
            if typed != current.typed {
                current.typed = typed;
                if let Some(degrees) = typed_degrees(&current.typed) {
                    current.now = wrapped(degrees);
                }
            }
            self.frames.wall_rotate_drag = Some(current);
        }

        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter))
            && self
                .frames
                .wall_rotate_drag
                .as_ref()
                .is_some_and(|d| d.is(pane, turn.id, ()) && !d.typed.is_empty());
        if (response.drag_stopped() || enter)
            && self
                .frames
                .wall_rotate_drag
                .as_ref()
                .is_some_and(|d| d.is(pane, turn.id, ()))
            && let Some(done) = self.frames.wall_rotate_drag.take()
            && done.now.abs() > NO_TURN
            && let Err(reason) = turn_wall(&mut self.doc, turn.id, done.now)
        {
            self.frames.wall_rotate_refusal = Some(reason);
        }

        if let Some(drag) = self
            .frames
            .wall_rotate_drag
            .as_ref()
            .filter(|d| d.is(pane, turn.id, ()))
        {
            painter.text(
                at + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                format!("{:.1}°", drag.now),
                crate::ui_kit::dimension_font(),
                colour,
            );
        } else if let Some(reason) = self.frames.wall_rotate_refusal {
            let words = self.text.render(&Message::new(reason));
            painter.text(
                at + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                words,
                crate::ui_kit::dimension_font(),
                colour,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Unit;
    use curva_document::opo::OpoObject;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    fn wall(doc: &mut Document, start: Point, end: Point) -> u64 {
        doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, vec![start, end]))
    }

    fn path_of(doc: &Document, id: u64) -> Vec<Point> {
        doc.opo_object(id)
            .and_then(|o| o.inputs.get(PATH))
            .cloned()
            .unwrap_or_default()
    }

    #[test]
    fn a_turn_keeps_the_middle_and_turns_both_ends_in_plan() {
        let turn = WallTurn {
            id: 1,
            start: [0.0, 0.0, 0.0],
            end: [4000.0, 0.0, 300.0],
        };
        let (a, b) = turned_ends(&turn, 90.0);
        // The middle is (2000, 0). The start is 2000 west of it, the end 2000 east: a quarter turn
        // puts them 2000 south and north, with the heights kept.
        assert!(
            close(a[0], 2000.0) && close(a[1], -2000.0) && close(a[2], 0.0),
            "{a:?}"
        );
        assert!(
            close(b[0], 2000.0) && close(b[1], 2000.0) && close(b[2], 300.0),
            "{b:?}"
        );
    }

    #[test]
    fn a_metre_model_turns_the_same_angle() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let id = wall(&mut doc, [0.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
        turn_wall(&mut doc, id, 90.0).expect("a straight wall turns");
        let p = path_of(&doc, id);
        assert!(close(p[0][0], 2.0) && close(p[0][1], -2.0), "{p:?}");
        assert!(close(p[1][0], 2.0) && close(p[1][1], 2.0), "{p:?}");
    }

    #[test]
    fn a_turn_is_one_undo_step() {
        let mut doc = Document::default();
        let id = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        turn_wall(&mut doc, id, 30.0).expect("turns");
        assert!(doc.undo(), "one undo takes the whole turn back");
        assert_eq!(path_of(&doc, id), vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_locked_wall_refuses_the_turn_and_keeps_its_ends() {
        let mut doc = Document::default();
        let id = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        doc.lock(&[id]);
        assert_eq!(turn_wall(&mut doc, id, 90.0), Err(LOCKED));
        assert_eq!(path_of(&doc, id), vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_wall_joined_to_a_locked_wall_is_refused_too() {
        let mut doc = Document::default();
        let a = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let b = wall(&mut doc, [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]);
        doc.lock(&[b]);
        assert_eq!(turn_wall(&mut doc, a, 90.0), Err(LOCKED));
    }

    #[test]
    fn joined_walls_follow_the_turned_end() {
        let mut doc = Document::default();
        let a = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let b = wall(&mut doc, [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]);
        turn_wall(&mut doc, a, 90.0).expect("turns");
        // The shared end of a was (4000, 0), 2000 east of its middle: a quarter turn puts it at
        // (2000, 2000), and b's start follows it there.
        let p = path_of(&doc, b);
        assert!(close(p[0][0], 2000.0) && close(p[0][1], 2000.0), "{p:?}");
        assert!(
            close(p[1][0], 4000.0) && close(p[1][1], 3000.0),
            "b's far end stays"
        );
    }

    #[test]
    fn a_wall_with_a_bend_does_not_turn_this_way() {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(
            PATH,
            vec![[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 2000.0, 0.0]],
        ));
        assert_eq!(wall_turn(&doc, id), None);
        assert_eq!(turn_wall(&mut doc, id, 45.0), Err(NOT_STRAIGHT));
    }
}
