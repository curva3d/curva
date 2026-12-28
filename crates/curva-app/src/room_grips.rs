//! The grips of a room drawn by hand (spec `docs/specs/spaces.md`), on the shared grips the walls and slabs use. A
//! corner grip sits on each corner a wall does not hold in place; it is dragged as a slab's corner is, through the
//! corner drag, and its outline is written on release. An edge grip sits at the middle of each edge that is not a
//! wall: it is dragged across the edge, as a value, and typed in the model's unit, and the drop moves the edge (a
//! shared edge moves the room beside it too). A refused change says why and writes nothing. The label has no grip
//! yet. While a corner drag goes on, the room's area shows.

use crate::grip_drag::{self, GripSpot};
use crate::grips;
use crate::wall_edit::CornerDrag;
use crate::*;
use curva_document::Document;
use curva_document::space_edit::{EdgeKind, OutlineRefusal};
use curva_document::spaces::{area_within, centre, m2_text, square_metres};
use curva_kernel::{Body, Curve, Point};

/// What a room grip does when dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum RoomGrip {
    /// The corner at this place in the outline.
    Corner(usize),
    /// The edge from corner `n` to the next: it moves across.
    Edge(usize),
}

/// A grip as it is placed on the screen this frame: what it is, where it is in the model, where it is drawn,
/// and for an edge the screen movement of 1000 mm across it and the unit normal.
struct Placed {
    grip: RoomGrip,
    model: Point,
    drawn: egui::Pos2,
    per_metre: egui::Vec2,
    normal: Point,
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

/// The outline with its corner at `from` moved to `to`, keeping its height.
fn moved_corner(outline: &[Point], from: Point, to: Point) -> Vec<Point> {
    outline
        .iter()
        .map(|&p| if p == from { [to[0], to[1], p[2]] } else { p })
        .collect()
}

/// The message that says why a room's outline change was refused.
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

/// The selected room, its outline and what each edge is, when exactly one room is selected, drawn by hand and not
/// locked.
fn selected_room(doc: &Document) -> Option<(u64, Vec<Point>, Vec<EdgeKind>)> {
    let selected = doc.selection();
    let [id] = selected.as_slice() else {
        return None;
    };
    if doc.room_locked(*id) {
        return None;
    }
    let reach = curva_document::follows_walls::reach_for(doc.state().unit.millimetres());
    let outline = doc.room_outline(*id)?;
    let kinds = doc.room_edge_kinds(*id, reach)?;
    Some((*id, outline, kinds))
}

/// The lines a corner drag of a room shows: its outline as it would be once the corner moved.
pub(crate) fn preview(doc: &Document, room: u64, drag: &CornerDrag) -> (Vec<Curve>, Vec<Body>) {
    let Some(outline) = doc.room_outline(room) else {
        return (Vec::new(), Vec::new());
    };
    let moved = moved_corner(&outline, drag.from, drag.to);
    let lines = Curve::polyline(moved, true)
        .map(|curve| vec![curve])
        .unwrap_or_default();
    (lines, Vec::new())
}

impl Curva {
    /// Says why an outline change was refused, in the command line.
    fn refuse_room_outline(&mut self, refusal: OutlineRefusal) {
        let said = self
            .text
            .render(&Message::with(refusal_key(refusal), Vec::new()));
        self.processor.note(said);
    }

    /// Paints the grips of the selected room, and runs their drags. Drawn after the outline handles, so a room
    /// that is also a slab's outline is not handled twice.
    pub(crate) fn paint_room_grips(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let Some((room, outline, kinds)) = selected_room(&self.doc) else {
            return;
        };
        let n = outline.len();
        if n < 3 {
            return;
        }
        let unit = self.doc.state().unit;
        let unit_mm = unit.millimetres();

        // The grips are placed first, so the camera's borrow ends before a drag changes the model.
        let placed: Vec<Placed> = {
            let camera = &self.panes[pane].camera;
            let screen = |at: Point| {
                camera
                    .project(at, size)
                    .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
            };
            let mut placed = Vec::new();
            for i in 0..n {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                if kinds[i] == EdgeKind::Wall {
                    continue;
                }
                let mid = midpoint(a, b);
                let normal = left_normal(a, b);
                let far = [
                    mid[0] + normal[0] * 1000.0 / unit_mm,
                    mid[1] + normal[1] * 1000.0 / unit_mm,
                    mid[2],
                ];
                if let (Some(drawn), Some(far)) = (screen(mid), screen(far)) {
                    placed.push(Placed {
                        grip: RoomGrip::Edge(i),
                        model: mid,
                        drawn,
                        per_metre: far - drawn,
                        normal,
                    });
                }
            }
            for i in 0..n {
                let free = kinds[i] != EdgeKind::Wall || kinds[(i + n - 1) % n] != EdgeKind::Wall;
                if !free {
                    continue;
                }
                if let Some(drawn) = screen(outline[i]) {
                    placed.push(Placed {
                        grip: RoomGrip::Corner(i),
                        model: outline[i],
                        drawn,
                        per_metre: egui::Vec2::ZERO,
                        normal: [0.0, 0.0, 0.0],
                    });
                }
            }
            placed
        };

        let painter = grips::handle_painter(ui, rect);
        for p in &placed {
            match p.grip {
                RoomGrip::Edge(i) => {
                    grips::handle_ring(&painter, p.drawn, grips::GRIP_SIZE * 0.8);
                    let spot = GripSpot {
                        name: "room edge",
                        pane,
                        object: room,
                        key: p.grip,
                        drawn: p.drawn,
                        per_metre: p.per_metre,
                        colour: crate::theme::GRIP_COLOUR,
                        signed: false,
                        handle: false,
                        label: true,
                        unit,
                    };
                    let reach = curva_document::follows_walls::reach_for(unit_mm);
                    if let Some(now) = grip_drag::run_grip(
                        ui,
                        &painter,
                        &mut self.room_drag,
                        &spot,
                        0.0,
                        &|mm: f64| mm,
                        None,
                    ) {
                        // The push is in millimetres across the edge; the model moves it in its own units.
                        let delta = [
                            p.normal[0] * now / unit_mm,
                            p.normal[1] * now / unit_mm,
                            0.0,
                        ];
                        if let Err(refusal) = self.doc.move_room_edge(room, i, delta, reach) {
                            self.refuse_room_outline(refusal);
                        }
                    }
                }
                RoomGrip::Corner(i) => {
                    grips::handle_square(&painter, p.drawn, crate::ui_kit::GRIP_SIDE);
                    let area = egui::Rect::from_center_size(
                        p.drawn,
                        egui::Vec2::splat(crate::ui_kit::REACH_PX),
                    );
                    let response = ui.interact(
                        area,
                        ui.scope_id().with(("room corner", room, i)),
                        egui::Sense::drag(),
                    );
                    if response.drag_started() {
                        self.corner_drag = Some(CornerDrag {
                            owner: Some(room),
                            ..CornerDrag::start(p.model)
                        });
                    }
                }
            }
        }

        // While a corner drag of this room goes on, its area shows where the outline would be.
        if let Some(drag) = self.corner_drag.as_ref().filter(|d| d.owner == Some(room)) {
            let moved = moved_corner(&outline, drag.from, drag.to);
            let holes = self.doc.holes_of_room(room);
            let mm = self.doc.state().unit.millimetres();
            let text = m2_text(square_metres(area_within(&moved, &holes), mm));
            let camera = &self.panes[pane].camera;
            if let Some(p) = camera.project(centre(&moved), size) {
                let at = rect.min + egui::vec2(p[0] as f32, p[1] as f32);
                grips::dimension_text(
                    &painter,
                    at,
                    egui::Align2::CENTER_CENTER,
                    &text,
                    &grips::dimension_font(),
                    grips::dimension_colour(ui),
                );
            }
        }
    }
}
