//! The handles of a room drawn by hand, on screen: a grip on each corner and each edge of the selected room that is
//! not a wall, and one on its label. A corner moves its outline's corner, an edge moves across (a shared edge moves
//! the room beside it too), and the label moves on its own. While a drag goes on, the room's area and volume show;
//! the drop writes the change as one undo step, and an outline that is refused says why. Esc ends a drag.

use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_document::Shape;
use curva_document::annotation::Annotation;
use curva_document::space_edit::{EdgeKind, OutlineRefusal, crosses, move_edge};
use curva_document::spaces::{
    HEIGHT_KEY, OUTLINE_KEY, area_within, holes_of, metres, square_metres,
};
use curva_kernel::Point;

/// What a room grip does when dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RoomGrip {
    /// A corner, by its place in the outline.
    Corner(usize),
    /// The edge from corner `n` to the next: it moves across.
    Edge(usize),
    /// The room's label: it moves on its own.
    Label,
}

/// A drag of one room grip.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoomDrag {
    /// The room whose grip it is.
    pub(crate) room: u64,
    /// What the grip does.
    pub(crate) grip: RoomGrip,
    /// Where the grip was when the drag began, and where it is now.
    pub(crate) drag: CornerDrag,
}

/// The reach, in model units, within which two edges count as the same edge: a millimetre.
fn reach_of(unit_mm: f64) -> f64 {
    1.0 / unit_mm
}

fn midpoint(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]]
}

/// The unit normal of the edge from `a` to `b`, on its left, in plan.
fn left_normal(a: Point, b: Point) -> Point {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(f64::MIN_POSITIVE);
    [-d[1] / len, d[0] / len, 0.0]
}

/// How far an edge of the outline moves for a drag: along its left normal, by how far the pointer went across it.
fn edge_push(outline: &[Point], edge: usize, drag: &CornerDrag) -> Point {
    let n = outline.len();
    let normal = left_normal(outline[edge], outline[(edge + 1) % n]);
    let push = (drag.to[0] - drag.from[0]) * normal[0] + (drag.to[1] - drag.from[1]) * normal[1];
    [normal[0] * push, normal[1] * push, 0.0]
}

/// The outline a drag would make, for the area to show while it goes on; `None` for the label, which changes no area.
fn preview(outline: &[Point], grip: RoomGrip, drag: &CornerDrag) -> Option<Vec<Point>> {
    match grip {
        RoomGrip::Corner(k) => {
            let mut out = outline.to_vec();
            let z = out.get(k)?[2];
            out[k] = [drag.to[0], drag.to[1], z];
            Some(out)
        }
        RoomGrip::Edge(i) => move_edge(outline, i, edge_push(outline, i, drag)),
        RoomGrip::Label => None,
    }
}

/// The outline a drag shows: the one it would make, unless that crosses itself, when no area is shown.
fn shown_outline(outline: &[Point], grip: RoomGrip, drag: &CornerDrag) -> Option<Vec<Point>> {
    preview(outline, grip, drag).filter(|shown| !crosses(shown))
}

fn refusal_key(refusal: OutlineRefusal) -> &'static str {
    match refusal {
        OutlineRefusal::TooFew => "warn.room.too_few",
        OutlineRefusal::Crosses => "warn.room.crosses",
        OutlineRefusal::NotClosed => "warn.room.not_closed",
        OutlineRefusal::NoOutline => "warn.room.no_outline",
        OutlineRefusal::HoleOut => "warn.room.hole_out",
        OutlineRefusal::Locked => "warn.room.locked",
    }
}

impl Curva {
    /// The selected room, its outline and what each edge is, when exactly one room is selected.
    fn selected_room(&self) -> Option<(u64, Vec<Point>, Vec<EdgeKind>)> {
        let [id] = self.doc.selection().as_slice() else {
            return None;
        };
        let reach = reach_of(self.doc.state().unit.millimetres());
        if self.doc.room_locked(*id) {
            return None;
        }
        let outline = self.doc.room_outline(*id)?;
        let kinds = self.doc.room_edge_kinds(*id, reach)?;
        Some((*id, outline, kinds))
    }

    /// The grips of the selected room, each with its place; a grip being dragged is at the pointer.
    fn room_grips_at(&self) -> Vec<(RoomGrip, Point)> {
        let Some((room, outline, kinds)) = self.selected_room() else {
            return Vec::new();
        };
        let n = outline.len();
        let mut grips: Vec<(RoomGrip, Point)> = Vec::new();
        for i in 0..n {
            let free = kinds[i] != EdgeKind::Wall || kinds[(i + n - 1) % n] != EdgeKind::Wall;
            if free {
                grips.push((RoomGrip::Corner(i), outline[i]));
            }
        }
        for i in 0..n {
            if kinds[i] != EdgeKind::Wall {
                grips.push((
                    RoomGrip::Edge(i),
                    midpoint(outline[i], outline[(i + 1) % n]),
                ));
            }
        }
        if let Some(Shape::Annotation(Annotation::Text(text))) =
            self.doc.state().object(room).map(|o| &o.shape)
        {
            grips.push((RoomGrip::Label, text.origin));
        }
        let held = self.room_drag.filter(|d| d.room == room);
        grips
            .into_iter()
            .map(|(grip, at)| match held {
                Some(h) if h.grip == grip => (grip, h.drag.to),
                _ => (grip, at),
            })
            .collect()
    }

    /// Paints the grips of the selected room, the corners and the label with the wall corners, the edges with the
    /// arrows, and the area and volume while a drag goes on.
    pub(crate) fn paint_room_grips(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let camera = self.panes[pane].camera;
        let (mut corners, mut arrows) = (Vec::new(), Vec::new());
        for (grip, at) in self.room_grips_at() {
            let Some(s) = camera.project(at, size) else {
                continue;
            };
            match grip {
                RoomGrip::Edge(_) => arrows.push(s),
                _ => corners.push(s),
            }
        }
        Curva::paint_wall_marks(ui, rect, &corners, &arrows);
        if let Some((at, label)) = self.room_readout(pane, size, rect) {
            ui.painter_at(rect).text(
                at,
                egui::Align2::LEFT_BOTTOM,
                label,
                egui::FontId::proportional(12.0),
                ui.visuals().text_color(),
            );
        }
    }

    /// The area and volume of the room as its drag would leave it, shown beside the pointer.
    fn room_readout(
        &self,
        pane: usize,
        size: [f64; 2],
        rect: egui::Rect,
    ) -> Option<(egui::Pos2, String)> {
        let held = self.room_drag?;
        let (room, outline, _) = self.selected_room()?;
        if room != held.room {
            return None;
        }
        let reach = reach_of(self.doc.state().unit.millimetres());
        let fits = match held.grip {
            RoomGrip::Corner(i) => self
                .doc
                .plan_room_corner(room, i, held.drag.to, reach)
                .is_ok(),
            RoomGrip::Edge(i) => {
                let push = edge_push(&outline, i, &held.drag);
                self.doc.plan_room_edge(room, i, push, reach).is_ok()
            }
            RoomGrip::Label => true,
        };
        if !fits {
            return None;
        }
        let shown = shown_outline(&outline, held.grip, &held.drag)?;
        let label = self.area_and_volume(room, &shown)?;
        let s = self.panes[pane].camera.project(held.drag.to, size)?;
        Some((rect.min + egui::vec2(s[0] as f32, s[1] as f32), label))
    }

    /// The room's area less its holes, and its volume at its height, for an outline; the height is read when the
    /// room has one.
    fn area_and_volume(&self, room: u64, outline: &[Point]) -> Option<String> {
        let object = self.doc.state().object(room)?;
        let holes = holes_of(&self.doc.state().objects, &object.user_text);
        let unit_mm = self.doc.state().unit.millimetres();
        let m2 = square_metres(area_within(outline, &holes), unit_mm);
        let height = object
            .user_text
            .get(HEIGHT_KEY)
            .and_then(|t| t.parse::<f64>().ok());
        Some(match height {
            Some(h) => format!("{m2:.2} m²  {:.2} m³", m2 * metres(h, unit_mm)),
            None => format!("{m2:.2} m²"),
        })
    }

    /// The room grip under a screen point, within reach, with its drag started where the grip is.
    fn room_grip_at(&self, pane: usize, size: [f64; 2], at: [f64; 2]) -> Option<RoomDrag> {
        let camera = self.panes[pane].camera;
        let (room, _, _) = self.selected_room()?;
        let items = self
            .room_grips_at()
            .into_iter()
            .filter_map(|(grip, p)| camera.project(p, size).map(|s| ((grip, p), s)));
        let (grip, start) = nearest(items, at)?;
        Some(RoomDrag {
            room,
            grip,
            drag: CornerDrag::start(start),
        })
    }

    /// Writes the end of a room drag as one undo step; a refused outline says why and keeps the room as it was.
    fn finish_room_drag(&mut self, held: RoomDrag) {
        let Some((room, outline, _)) = self.selected_room().filter(|r| r.0 == held.room) else {
            return;
        };
        let reach = reach_of(self.doc.state().unit.millimetres());
        let result = match held.grip {
            RoomGrip::Label => {
                self.doc.move_room_label(room, held.drag.to);
                Ok(())
            }
            RoomGrip::Corner(i) => self.doc.move_room_corner(room, i, held.drag.to, reach),
            RoomGrip::Edge(i) => {
                let push = edge_push(&outline, i, &held.drag);
                self.doc.move_room_edge(room, i, push, reach)
            }
        };
        if let Err(refusal) = result {
            let said = self.text.render(&Message::new(refusal_key(refusal)));
            self.processor.note(said);
        }
    }

    /// A press on a room grip starts its drag, and the drop writes it. Returns true when it took the event.
    pub(crate) fn room_grip_gesture(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if let Some(mut held) = self.room_drag.take() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return true;
            }
            if let Some(at) = self.point_under(ui, response, pane, size, &held.drag) {
                held.drag.drag_to(at);
            }
            if response.drag_stopped() {
                self.finish_room_drag(held);
            } else {
                self.room_drag = Some(held);
            }
            return true;
        }
        let press = ui.input(|i| i.pointer.press_origin());
        let local = |p: egui::Pos2| {
            let l = p - response.rect.min;
            [f64::from(l.x), f64::from(l.y)]
        };
        if response.drag_started()
            && let Some(held) = press.and_then(|p| self.room_grip_at(pane, size, local(p)))
        {
            self.room_drag = Some(held);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::spaces::area;

    /// A 4 by 3 metre room, counter-clockwise, in metres.
    fn room() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 3.0, 0.0],
            [0.0, 3.0, 0.0],
        ]
    }

    #[test]
    fn dragging_the_right_edge_out_by_a_metre_pushes_it_by_a_metre_in_metres() {
        // The right edge goes from (4,0) to (4,3); the pointer moves a metre to the right, out of the room.
        let drag = CornerDrag::start([4.0, 1.5, 0.0]);
        let mut drag = drag;
        drag.drag_to([5.0, 1.5, 0.0]);
        let push = edge_push(&room(), 1, &drag);
        assert!((push[0] - 1.0).abs() < 1e-9 && push[1].abs() < 1e-9);
        let grown = preview(&room(), RoomGrip::Edge(1), &drag).expect("an edge");
        assert!((area(&grown) - 15.0).abs() < 1e-9);
    }

    #[test]
    fn dragging_a_corner_to_a_new_place_changes_the_area_it_gives() {
        // The top right corner moves from (4,3) to (5,3): a trapezoid of 13.5 square metres.
        let mut drag = CornerDrag::start([4.0, 3.0, 0.0]);
        drag.drag_to([5.0, 3.0, 0.0]);
        let moved = preview(&room(), RoomGrip::Corner(2), &drag).expect("a corner");
        assert!((area(&moved) - 13.5).abs() < 1e-9);
    }

    #[test]
    fn the_label_changes_no_area_and_has_no_preview() {
        let drag = CornerDrag::start([0.0, 0.0, 0.0]);
        assert!(preview(&room(), RoomGrip::Label, &drag).is_none());
    }

    #[test]
    fn a_corner_dragged_across_the_outline_shows_no_area_and_a_fair_one_does() {
        // The top right corner dragged to (1, -1) runs its edges across the bottom one: no area is shown.
        let mut across = CornerDrag::start([4.0, 3.0, 0.0]);
        across.drag_to([1.0, -1.0, 0.0]);
        assert!(shown_outline(&room(), RoomGrip::Corner(2), &across).is_none());
        // Dragged to (5, 3) it is the trapezoid of 13.5 square metres.
        let mut fair = CornerDrag::start([4.0, 3.0, 0.0]);
        fair.drag_to([5.0, 3.0, 0.0]);
        let shown = shown_outline(&room(), RoomGrip::Corner(2), &fair).expect("a fair outline");
        assert!((area(&shown) - 13.5).abs() < 1e-9);
    }
}
