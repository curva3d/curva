//! The grips of a room drawn by hand (spec `docs/specs/spaces.md`), on the shared grips the walls and slabs use. A
//! corner grip sits on each corner a wall does not hold in place. It is dragged as a slab's corner is, through the
//! corner drag, and its outline is written on release. A click picks a corner, Delete removes the picked one, and a
//! double click removes it too; a room keeps at least three corners. An edge grip sits at the middle of each edge
//! that is not a wall. It is dragged across as a value, typed in the model's unit, and a double click adds a corner
//! there. The label has a grip that moves it on its own. A refused change writes nothing and says why.

use crate::grip_drag::{self, GripSpot};
use crate::grips;
use crate::wall_edit::CornerDrag;
use crate::*;
use curva_document::Document;
use curva_document::Shape;
use curva_document::annotation::Annotation;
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
    /// The room's label: it moves on its own.
    Label,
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

/// The corner picked for removal: the room and the corner's place in its outline.
type Pick = (u64, usize);

fn pick_id(ui: &egui::Ui) -> egui::Id {
    ui.make_persistent_id("room corner pick")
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
pub(crate) fn refusal_key(refusal: OutlineRefusal) -> &'static str {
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

/// The lines a corner drag of a room shows: its outline as it would be once the corner moved. A label drag shows
/// none.
pub(crate) fn preview(doc: &Document, room: u64, drag: &CornerDrag) -> (Vec<Curve>, Vec<Body>) {
    let Some(outline) = doc.room_outline(room) else {
        return (Vec::new(), Vec::new());
    };
    if drag.label {
        return (Vec::new(), Vec::new());
    }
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

    /// Paints the grips of the selected room, and runs their drags and clicks. Drawn after the outline handles, so a
    /// room that is also a slab's outline is not handled twice.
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

        // Escape drops the picked corner, and Delete removes it, unless a text field has the keys. A removal
        // changes the outline, so the grips are placed again on the next frame.
        let picked: Option<Pick> = ui
            .ctx()
            .data(|d| d.get_temp(pick_id(ui)))
            .filter(|(r, _)| *r == room);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && self.corner_drag.is_none() {
            ui.ctx().data_mut(|d| d.remove::<Pick>(pick_id(ui)));
        }
        if let Some((_, index)) = picked
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Delete))
        {
            match self.doc.remove_room_corner(room, index) {
                Ok(()) => ui.ctx().data_mut(|d| d.remove::<Pick>(pick_id(ui))),
                Err(refusal) => self.refuse_room_outline(refusal),
            }
            return;
        }
        let picked = picked.map(|(_, index)| index);

        // The grips are placed first, so the camera's borrow ends before a drag changes the model.
        let label_origin = match self.doc.state().object(room).map(|o| &o.shape) {
            Some(Shape::Annotation(Annotation::Text(text))) => Some(text.origin),
            _ => None,
        };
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
            if let Some(origin) = label_origin
                && let Some(drawn) = screen(origin)
            {
                placed.push(Placed {
                    grip: RoomGrip::Label,
                    model: origin,
                    drawn,
                    per_metre: egui::Vec2::ZERO,
                    normal: [0.0, 0.0, 0.0],
                });
            }
            placed
        };

        let too_few = self
            .text
            .render(&Message::with(refusal_key(OutlineRefusal::TooFew), Vec::new()));
        let painter = grips::handle_painter(ui, rect);
        let reach = curva_document::follows_walls::reach_for(unit_mm);
        for p in &placed {
            let area = egui::Rect::from_center_size(p.drawn, egui::Vec2::splat(crate::ui_kit::REACH_PX));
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
                        let delta = [p.normal[0] * now / unit_mm, p.normal[1] * now / unit_mm, 0.0];
                        if let Err(refusal) = self.doc.move_room_edge(room, i, delta, reach) {
                            self.refuse_room_outline(refusal);
                        }
                    }
                    // A double click on the edge's grip adds a corner there.
                    let double = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary))
                        && ui
                            .input(|i| i.pointer.interact_pos())
                            .is_some_and(|at| area.contains(at));
                    if double && let Err(refusal) = self.doc.add_room_corner(room, i, p.model) {
                        self.refuse_room_outline(refusal);
                    }
                }
                RoomGrip::Corner(i) => {
                    grips::handle_square(&painter, p.drawn, crate::ui_kit::GRIP_SIDE);
                    let response = ui.interact(
                        area,
                        ui.scope_id().with(("room corner", room, i)),
                        egui::Sense::click_and_drag(),
                    );
                    if response.drag_started() {
                        self.corner_drag = Some(CornerDrag {
                            owner: Some(room),
                            ..CornerDrag::start(p.model)
                        });
                    } else if response.double_clicked() {
                        match self.doc.remove_room_corner(room, i) {
                            Ok(()) => ui.ctx().data_mut(|d| d.remove::<Pick>(pick_id(ui))),
                            Err(refusal) => {
                                self.refuse_room_outline(refusal);
                                ui.ctx().data_mut(|d| d.insert_temp(pick_id(ui), (room, i)));
                            }
                        }
                    } else if response.clicked() {
                        ui.ctx().data_mut(|d| d.insert_temp(pick_id(ui), (room, i)));
                    }
                    if picked == Some(i) {
                        grips::handle_ring(&painter, p.drawn, crate::ui_kit::GRIP_SIDE * 0.8);
                        if n <= 3 {
                            grips::dimension_text(
                                &painter,
                                p.drawn + egui::vec2(10.0, -10.0),
                                egui::Align2::LEFT_BOTTOM,
                                &too_few,
                                &grips::dimension_font(),
                                grips::dimension_colour(ui),
                            );
                        }
                    }
                }
                RoomGrip::Label => {
                    grips::handle_square(&painter, p.drawn, crate::ui_kit::GRIP_SIDE);
                    let response = ui.interact(
                        area,
                        ui.scope_id().with(("room label", room)),
                        egui::Sense::drag(),
                    );
                    if response.drag_started() {
                        self.corner_drag = Some(CornerDrag {
                            owner: Some(room),
                            label: true,
                            ..CornerDrag::start(p.model)
                        });
                    }
                }
            }
        }

        // While a corner drag of this room goes on, its area shows where the outline would be.
        if let Some(drag) = self
            .corner_drag
            .as_ref()
            .filter(|d| d.owner == Some(room) && !d.label)
        {
            let moved = moved_corner(&outline, drag.from, drag.to);
            let holes = self.doc.holes_of_room(room);
            let text = m2_text(square_metres(
                area_within(&moved, &holes),
                self.doc.state().unit.millimetres(),
            ));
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
