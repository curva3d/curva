//! The distances from a selected wall or opening to its neighbours, drawn over the view as
//! dimensions, each clicked to type a new distance. A wall shows its nearest parallel wall on each
//! side, face to face, and its nearest crossing wall at each end (nothing where an end already
//! joins one). An opening shows its distance to the next opening, or to the wall's end, on each
//! side. A typed distance to a parallel wall moves the whole selected wall sideways; one to a
//! crossing wall moves only that end along its own line; an opening moves along its wall and is
//! refused when it would run past the wall's end or into the next opening. Walls joined at a moved
//! corner follow, as they do under a handle. Geometry is in model units; numbers are millimetres.

use crate::dimension_edit::{Typing, typed_value, typing_field};
use crate::dimension_layout;
use crate::grips;
use crate::neighbours::{self, Plan, Side, Span};
use crate::*;
use curva_architecture::doors::DoorSize;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::annotation::{Annotation, Dimension, DimensionKind};
use curva_document::opo::OpoObject;
use curva_document::tie::{Along, Face, Place, Tie};

/// How close, in model units, a point must be to a face or to a tie's place to be the same place.
const MATCH: f64 = 1e-6;
use curva_kernel::Point;

/// How far, in millimetres, a neighbour may be before it is not looked at.
const REACH_MM: f64 = 5000.0;
/// The shortest distance, in model units, that still moves something.
const EPSILON: f64 = 1e-9;

/// How far a dimension made from a shown distance sits off the measured line, in millimetres.
const DIMENSION_OFFSET_MM: f64 = 500.0;

/// A real dimension over a shown distance: aligned to its two points, with its line set off the
/// measured line to the left. It keeps no link to the objects it measures, so it does not follow
/// them when they move. None for a zero-length line.
fn dimension_of(doc: &Document, line: Line, z: f64) -> Option<Dimension> {
    let d = [line.end[0] - line.start[0], line.end[1] - line.start[1]];
    let length = d[0].hypot(d[1]);
    if length <= EPSILON {
        return None;
    }
    let off = DIMENSION_OFFSET_MM / unit_mm(doc);
    let mid = [
        (line.start[0] + line.end[0]) / 2.0 - d[1] / length * off,
        (line.start[1] + line.end[1]) / 2.0 + d[0] / length * off,
        z,
    ];
    Some(Dimension {
        kind: DimensionKind::Aligned,
        first: [line.start[0], line.start[1], z],
        second: [line.end[0], line.end[1], z],
        line: mid,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: doc.current_annotation_style(),
        text: None,
        text_offset: None,
    })
}

/// Which dimension is being typed in: a wall's side or end, or an opening's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Side(Side),
    End(usize),
    Opening(Side),
}

/// One dimension of the selected object: its slot, its distance in millimetres and its ends in
/// model units, with the screen side its number prefers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Line {
    pub(crate) slot: Slot,
    pub(crate) mm: f64,
    pub(crate) start: [f64; 2],
    pub(crate) end: [f64; 2],
}

/// A typed distance, kept between frames in the egui context while it is typed.
#[derive(Clone, Debug, PartialEq)]
struct Typed {
    pane: usize,
    object: u64,
    slot: Slot,
    text: String,
}

fn typed_key() -> egui::Id {
    egui::Id::unique("curva-neighbour-edit")
}

fn typed_of(ctx: &egui::Context) -> Option<Typed> {
    ctx.data(|data| data.get_temp::<Typed>(typed_key()))
}

fn set_typed(ctx: &egui::Context, typed: Option<Typed>) {
    ctx.data_mut(|data| match typed {
        Some(typed) => {
            data.insert_temp(typed_key(), typed);
        }
        None => {
            data.remove::<Typed>(typed_key());
        }
    });
}

fn unit_mm(doc: &Document) -> f64 {
    doc.state().unit.millimetres()
}

/// A wall's plan in model units: its ends and its total thickness, or None for an object that is
/// not a wall with two ends and layers.
pub(crate) fn plan_of(doc: &Document, id: u64) -> Option<Plan> {
    let wall = doc.opo_object(id)?;
    if wall.opo_type != WALL_TYPE {
        return None;
    }
    let ends = crate::wall_edit::corners(doc, id);
    let [a, b] = ends.as_slice() else {
        return None;
    };
    let thickness = wall_thickness_mm(wall) / unit_mm(doc);
    Some(Plan {
        id,
        a: [a[0], a[1]],
        b: [b[0], b[1]],
        thickness,
    })
}

/// A wall's thickness in millimetres: its layers' total, else its own stored thickness, else its
/// type's default. Zero when none of them is there.
fn wall_thickness_mm(wall: &OpoObject) -> f64 {
    if let Some(layers) = wall
        .values
        .get("layers")
        .and_then(serde_json::Value::as_array)
        .filter(|layers| !layers.is_empty())
    {
        return crate::wall_dimensions::thickness_mm(layers);
    }
    let stored = wall
        .values
        .get("thickness")
        .and_then(serde_json::Value::as_f64);
    let default = || {
        curva_architecture::settings::parameters(WALL_TYPE)
            .iter()
            .find(|p| p.name.contains("thickness"))
            .and_then(|p| p.default.as_f64())
    };
    stored
        .or_else(default)
        .map_or(0.0, |metres| metres * 1000.0)
}

/// Where a point lies on a wall, as a tie place: the face or centre line it is on, and where along
/// the wall it sits. None when it is off those lines or beyond the wall's ends.
fn face_place(plan: &Plan, p: [f64; 2]) -> Option<(Face, Along)> {
    let u = direction(plan.a, plan.b)?;
    let length = direction_length(plan);
    let rel = [p[0] - plan.a[0], p[1] - plan.a[1]];
    let along = rel[0] * u[0] + rel[1] * u[1];
    // Across the wall: positive to the left of its direction.
    let across = -rel[0] * u[1] + rel[1] * u[0];
    if along < -MATCH || along > length + MATCH {
        return None;
    }
    let half = plan.thickness / 2.0;
    let face = if (across - half).abs() < MATCH {
        Face::Left
    } else if (across + half).abs() < MATCH {
        Face::Right
    } else if across.abs() < MATCH {
        Face::Centre
    } else {
        return None;
    };
    let along = if along.abs() < MATCH {
        Along::Start
    } else if (along - length).abs() < MATCH {
        Along::End
    } else {
        Along::Distance(along)
    };
    Some((face, along))
}

/// The tie to `place` on `object`, if that place is at `point` now; None otherwise.
fn checked_tie(doc: &Document, object: u64, place: Place, point: [f64; 3]) -> Option<Tie> {
    let at = doc.tie_point(&Tie {
        object,
        part: None,
        place,
        at: point,
        face: None,
    })?;
    let same = (0..3).all(|i| (at[i] - point[i]).abs() < MATCH);
    same.then_some(Tie {
        object,
        part: None,
        place,
        at,
        face: None,
    })
}

/// The tie for a measured end at `p` on a level of `z`: the selected wall's faces first, then any
/// other wall's, then any opening's edges. None when the end is on none of them, and so stays a
/// plain point.
fn tie_for(doc: &Document, p: [f64; 2], z: f64, selected: u64) -> Option<Tie> {
    let point = [p[0], p[1], z];
    let mut walls = walls_plan(doc);
    walls.sort_by_key(|wall| wall.id != selected);
    for wall in &walls {
        if let Some((face, along)) = face_place(wall, p) {
            let place = Place::WallFace { face, along };
            if let Some(tie) = checked_tie(doc, wall.id, place, point) {
                return Some(tie);
            }
        }
    }
    let openings: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .map(|o| o.id)
        .filter(|id| doc.opo_object(*id).is_some_and(|o| o.host.is_some()))
        .collect();
    for id in openings {
        for right in [false, true] {
            if let Some(tie) = checked_tie(doc, id, Place::OpeningEdge { right }, point) {
                return Some(tie);
            }
        }
    }
    None
}

/// Every wall of the document as a plan.
fn walls_plan(doc: &Document) -> Vec<Plan> {
    doc.state()
        .objects
        .iter()
        .filter_map(|object| plan_of(doc, object.id))
        .collect()
}

/// An opening's wall, its distance along the wall from the wall's start, and its half width, in
/// model units. None for an object that is not a door or window in a wall, or has no width.
fn opening_of(doc: &Document, id: u64) -> Option<(u64, f64, f64)> {
    let object = doc.opo_object(id)?;
    if !curva_architecture::doors::is_opening(&object.opo_type) {
        return None;
    }
    let host = object.host.as_ref()?;
    let width_mm = DoorSize::of(&object.opo_type, &object.values).width?;
    Some((host.wall, host.distance, width_mm / unit_mm(doc) / 2.0))
}

/// The openings in a wall, as spans along it, in model units.
fn spans_of(doc: &Document, wall: u64) -> Vec<Span> {
    doc.hosted_by(wall)
        .into_iter()
        .filter_map(|id| {
            let (_, distance, half) = opening_of(doc, id)?;
            Some(Span {
                id,
                start: distance - half,
                end: distance + half,
            })
        })
        .collect()
}

/// The unit direction from `a` to `b`, or None when they are one point.
fn direction(a: [f64; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    (length > EPSILON).then(|| [dx / length, dy / length])
}

/// The point `s` model units along a direction from `origin`.
fn along(origin: [f64; 2], dir: [f64; 2], s: f64) -> [f64; 2] {
    [origin[0] + dir[0] * s, origin[1] + dir[1] * s]
}

/// The dimensions of a selected wall: its nearest parallel wall on each side and its nearest
/// crossing wall at each end. Nothing for a wall with no neighbours, or a wall that is not a wall.
fn wall_lines(doc: &Document, plan: &Plan) -> Vec<Line> {
    let Some(u) = direction(plan.a, plan.b) else {
        return Vec::new();
    };
    let n = [-u[1], u[0]];
    let unit = unit_mm(doc);
    let walls = walls_plan(doc);
    let candidates = neighbours::near(&walls, plan, REACH_MM / unit);
    let mut lines = Vec::new();
    let middle = along(plan.a, u, direction_length(plan) / 2.0);
    for (side, gap) in neighbours::parallel_gaps(plan, &candidates)
        .into_iter()
        .flatten()
    {
        let sign = if side == Side::Left { 1.0 } else { -1.0 };
        let face = [
            middle[0] + n[0] * sign * plan.thickness / 2.0,
            middle[1] + n[1] * sign * plan.thickness / 2.0,
        ];
        lines.push(Line {
            slot: Slot::Side(side),
            mm: gap.distance * unit,
            start: face,
            end: along(face, [n[0] * sign, n[1] * sign], gap.distance),
        });
    }
    for (index, gap) in neighbours::end_gaps(plan, &candidates)
        .into_iter()
        .enumerate()
    {
        let Some(gap) = gap else {
            continue;
        };
        let (end, toward) = if index == 0 {
            (plan.a, u)
        } else {
            (plan.b, [-u[0], -u[1]])
        };
        lines.push(Line {
            slot: Slot::End(index),
            mm: gap.distance * unit,
            start: end,
            end: along(end, toward, gap.distance),
        });
    }
    lines
}

/// The length of a plan's centreline, in model units.
fn direction_length(plan: &Plan) -> f64 {
    (plan.b[0] - plan.a[0]).hypot(plan.b[1] - plan.a[1])
}

/// The distances of a selected opening: to the next opening, or the wall's end, on each side.
fn opening_lines(doc: &Document, id: u64) -> Vec<Line> {
    let Some((wall, distance, half)) = opening_of(doc, id) else {
        return Vec::new();
    };
    let Some(plan) = plan_of(doc, wall) else {
        return Vec::new();
    };
    let Some(u) = direction(plan.a, plan.b) else {
        return Vec::new();
    };
    let length = direction_length(&plan);
    let Some(gaps) = neighbours::opening_gaps(length, &spans_of(doc, wall), id) else {
        return Vec::new();
    };
    let unit = unit_mm(doc);
    let (left, right) = (distance - half, distance + half);
    let sides = [
        (Side::Left, gaps[0].distance, left - gaps[0].distance, left),
        (
            Side::Right,
            gaps[1].distance,
            right,
            right + gaps[1].distance,
        ),
    ];
    sides
        .into_iter()
        .map(|(side, gap, from, to)| Line {
            slot: Slot::Opening(side),
            mm: gap * unit,
            start: along(plan.a, u, from),
            end: along(plan.a, u, to),
        })
        .collect()
}

/// Moves a wall sideways so that its distance to the parallel wall on `side` becomes `distance`
/// model units. Both ends move, and walls joined at them follow. False when there is no such wall.
fn move_side(doc: &mut Document, id: u64, side: Side, distance: f64) -> bool {
    let Some(plan) = plan_of(doc, id) else {
        return false;
    };
    let Some(u) = direction(plan.a, plan.b) else {
        return false;
    };
    let unit = unit_mm(doc);
    let walls = walls_plan(doc);
    let candidates = neighbours::near(&walls, &plan, REACH_MM / unit);
    let Some((_, gap)) = neighbours::parallel_gaps(&plan, &candidates)
        .into_iter()
        .flatten()
        .find(|(found, _)| *found == side)
    else {
        return false;
    };
    let n = [-u[1], u[0]];
    let sign = if side == Side::Left { 1.0 } else { -1.0 };
    let delta = distance - gap.distance;
    // Moving away from the neighbour on this side makes the distance grow.
    let shift = [-n[0] * sign * delta, -n[1] * sign * delta];
    let z = crate::wall_edit::corners(doc, id)[0][2];
    move_corner(doc, plan.a, shift, z);
    move_corner(doc, plan.b, shift, z);
    true
}

/// Moves one corner of a wall by `shift`, through the handle's own corner drag, so walls joined
/// there follow.
fn move_corner(doc: &mut Document, from: [f64; 2], shift: [f64; 2], z: f64) {
    let start: Point = [from[0], from[1], z];
    let to: Point = [from[0] + shift[0], from[1] + shift[1], z];
    let mut drag = crate::wall_edit::CornerDrag::start(start);
    drag.drag_to(to);
    drag.commit(doc);
}

/// Moves one end of a wall so that its distance to the crossing wall becomes `distance` model
/// units, along the wall's own line. The other end stays. False when the wall would have no length.
fn move_end(doc: &mut Document, id: u64, index: usize, distance: f64) -> bool {
    let Some(plan) = plan_of(doc, id) else {
        return false;
    };
    let Some(u) = direction(plan.a, plan.b) else {
        return false;
    };
    let unit = unit_mm(doc);
    let walls = walls_plan(doc);
    let candidates = neighbours::near(&walls, &plan, REACH_MM / unit);
    let Some(gap) = neighbours::end_gaps(&plan, &candidates)[index] else {
        return false;
    };
    let (end, other, toward) = if index == 0 {
        (plan.a, plan.b, u)
    } else {
        (plan.b, plan.a, [-u[0], -u[1]])
    };
    // The end moves away from the crossing wall when the distance grows.
    let delta = distance - gap.distance;
    let target = along(end, toward, -delta);
    if (target[0] - other[0]).hypot(target[1] - other[1]) <= EPSILON {
        return false;
    }
    let z = crate::wall_edit::corners(doc, id)[index][2];
    move_corner(doc, end, [target[0] - end[0], target[1] - end[1]], z);
    true
}

/// Moves a selected opening along its wall so that its distance to the neighbour on `side`
/// becomes `distance`. False, and nothing moves, when it would run past the wall's end or into
/// the next opening.
fn move_opening(doc: &mut Document, id: u64, side: Side, distance: f64) -> bool {
    let Some((wall, _, _)) = opening_of(doc, id) else {
        return false;
    };
    let Some(plan) = plan_of(doc, wall) else {
        return false;
    };
    if direction(plan.a, plan.b).is_none() {
        return false;
    }
    let length = direction_length(&plan);
    let Some(gaps) = neighbours::opening_gaps(length, &spans_of(doc, wall), id) else {
        return false;
    };
    let (mine, other) = match side {
        Side::Left => (gaps[0].distance, gaps[1].distance),
        Side::Right => (gaps[1].distance, gaps[0].distance),
    };
    let step = match side {
        Side::Left => distance - mine,
        Side::Right => mine - distance,
    };
    let (left, right) = match side {
        Side::Left => (mine + step, other - step),
        Side::Right => (other + step, mine - step),
    };
    if left < -EPSILON || right < -EPSILON {
        return false;
    }
    // The opening keeps its host: its distance along the wall is what moves, as a slide does.
    let Some(current) = doc
        .opo_object(id)
        .and_then(|o| o.host.as_ref())
        .map(|h| h.distance)
    else {
        return false;
    };
    crate::opening_slide::commit_slide(doc, id, current + step)
}

/// A small button beside a neighbour distance's number, with a plus, that turns the distance into
/// a real dimension. True when it was clicked this frame.
fn dimension_button(
    ui: &egui::Ui,
    painter: &egui::Painter,
    label: egui::Rect,
    colour: egui::Color32,
    id: egui::Id,
) -> bool {
    let button = egui::Rect::from_center_size(
        label.right_center() + egui::vec2(12.0, 0.0),
        egui::vec2(14.0, 14.0),
    );
    let stroke = crate::ui_kit::line_stroke(colour);
    painter.circle_stroke(button.center(), 6.0, stroke);
    painter.line_segment(
        [
            button.center() - egui::vec2(3.0, 0.0),
            button.center() + egui::vec2(3.0, 0.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            button.center() - egui::vec2(0.0, 3.0),
            button.center() + egui::vec2(0.0, 3.0),
        ],
        stroke,
    );
    ui.interact(button, id, egui::Sense::click()).clicked()
}

impl Curva {
    /// Draws the neighbour distances of the one selected wall or opening over the view, each a
    /// clickable number that takes a typed distance. Nothing for no selection, several objects,
    /// or an object with no neighbours, and a dimension too small on screen is not drawn.
    pub(crate) fn paint_neighbour_dimensions(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            set_typed(&ui.ctx().clone(), None);
            return;
        };
        let id = *id;
        let lines = self.neighbour_lines(id);
        if lines.is_empty() {
            return;
        }
        let z = crate::wall_edit::corners(&self.doc, id)
            .first()
            .map_or(0.0, |corner| corner[2]);
        let placed = self.neighbour_screen_ends(pane, rect, size, z, lines);
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let font = grips::dimension_font();
        let panel = crate::ui_kit::colours::panel();
        let ctx = ui.ctx().clone();
        for (line, ends) in placed {
            let Some((start, end)) = ends else {
                continue;
            };
            if !dimension_layout::shows_handles(dimension_layout::screen_extent(&[start, end])) {
                continue;
            }
            let Some(place) = dimension_layout::place_dimension(start, end, egui::vec2(0.0, 1.0))
            else {
                continue;
            };
            grips::dimension_marks(&painter, &place, colour);
            let key = ui.make_persistent_id(("neighbour", id, format!("{:?}", line.slot)));
            let editing = typed_of(&ctx).filter(|typed| {
                typed.pane == pane && typed.object == id && typed.slot == line.slot
            });
            if let Some(typed) = editing {
                self.edit_neighbour(ui, key, typed, place.label);
                continue;
            }
            let label = grips::number_label(
                &painter,
                place.label,
                egui::Align2::CENTER_CENTER,
                &curva_document::units::rounded_text(line.mm, 0),
                &font,
                colour,
                panel,
            );
            if dimension_button(ui, &painter, label, colour, key.with("dimension")) {
                self.add_dimension(id, line, z);
            }
            let response = ui.interact(label, key, egui::Sense::click());
            if response.clicked() {
                set_typed(
                    &ctx,
                    Some(Typed {
                        pane,
                        object: id,
                        slot: line.slot,
                        text: curva_document::units::rounded_text(line.mm, 0),
                    }),
                );
            }
        }
    }

    /// Each line's two ends on screen, measured before anything is changed; a line with an end
    /// off screen has no ends.
    fn neighbour_screen_ends(
        &self,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        z: f64,
        lines: Vec<Line>,
    ) -> Vec<(Line, Option<(egui::Pos2, egui::Pos2)>)> {
        let camera = &self.panes[pane].camera;
        let screen = |p: [f64; 2]| {
            camera
                .project([p[0], p[1], z], size)
                .map(|at| rect.min + egui::vec2(at[0] as f32, at[1] as f32))
        };
        lines
            .into_iter()
            .map(|line| (line, screen(line.start).zip(screen(line.end))))
            .collect()
    }

    /// Turns a shown distance into a real dimension in the drawing, as one undo step. Each end that
    /// sits on a wall face or an opening's edge is tied to it, so the dimension follows it; an end
    /// that sits on none stays a plain point.
    fn add_dimension(&mut self, id: u64, line: Line, z: f64) {
        let Some(mut dimension) = dimension_of(&self.doc, line, z) else {
            return;
        };
        let ties = [
            tie_for(&self.doc, line.start, z, id),
            tie_for(&self.doc, line.end, z, id),
        ];
        if let Some(tie) = ties[0] {
            dimension.first = tie.at;
        }
        if let Some(tie) = ties[1] {
            dimension.second = tie.at;
        }
        let before = self.doc.state().clone();
        let dimension_id = self.doc.add_annotation(Annotation::Dimension(dimension));
        self.doc.set_ties(dimension_id, ties.to_vec());
        self.doc.refresh_history();
        self.doc.record_change(before);
    }

    /// The neighbour dimensions of an object, in model units, for a wall or an opening.
    fn neighbour_lines(&self, id: u64) -> Vec<Line> {
        match plan_of(&self.doc, id) {
            Some(plan) => wall_lines(&self.doc, &plan),
            None => opening_lines(&self.doc, id),
        }
    }

    /// Takes the typed distance of a neighbour dimension field: Enter applies it, Escape drops it.
    fn edit_neighbour(&mut self, ui: &egui::Ui, key: egui::Id, typed: Typed, at: egui::Pos2) {
        let ctx = ui.ctx().clone();
        let field = egui::Rect::from_center_size(at, egui::vec2(100.0, 18.0));
        let mut text = typed.text.clone();
        match typing_field(ui, key, &mut text, field) {
            Typing::Pending => set_typed(&ctx, Some(Typed { text, ..typed })),
            Typing::Cancel => set_typed(&ctx, None),
            Typing::Apply => {
                set_typed(&ctx, None);
                match typed_value(&text) {
                    Some(mm) => self.apply_neighbour(typed.object, typed.slot, mm),
                    None => self.refuse_typed_length(),
                }
            }
        }
    }

    /// Applies a typed distance to a neighbour dimension as one undo step, and says in plain words
    /// when the change is refused.
    fn apply_neighbour(&mut self, id: u64, slot: Slot, mm: f64) {
        let unit = unit_mm(&self.doc);
        let model = mm / unit;
        let before = self.doc.state().clone();
        let done = match slot {
            Slot::Side(side) => match plan_of(&self.doc, id) {
                Some(_) => move_side(&mut self.doc, id, side, model),
                None => false,
            },
            Slot::End(index) => move_end(&mut self.doc, id, index, model),
            Slot::Opening(side) => {
                let moved = move_opening(&mut self.doc, id, side, model);
                if !moved {
                    let line = self.text.render(&Message::new("ui.neighbours.past_end"));
                    self.processor.note(line);
                }
                moved
            }
        };
        if done {
            self.doc.refresh_history();
            self.doc.record_change(before);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_document::opo::{Host, OpoObject, PATH};
    use serde_json::json;

    /// A wall from `a` to `b` in a millimetre model, 200 mm thick.
    fn wall(doc: &mut Document, a: [f64; 2], b: [f64; 2]) -> u64 {
        let mut wall =
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[a[0], a[1], 0.0], [b[0], b[1], 0.0]]);
        wall.values
            .insert("layers".to_owned(), json!([{ "thickness": 0.2 }]));
        doc.add_opo(wall)
    }

    /// A door hosted in `host` at `distance`, `width` mm wide.
    fn door(doc: &mut Document, host: u64, distance: f64, width: f64) -> u64 {
        let mut door = OpoObject::new(DOOR_TYPE).hosted(Host::new(host, distance));
        door.values
            .insert("nominal_width".to_owned(), json!(width / 1000.0));
        doc.add_opo(door)
    }

    fn corners_of(doc: &Document, id: u64) -> Vec<Point> {
        crate::wall_edit::corners(doc, id)
    }

    fn left_gap(doc: &Document, id: u64) -> Option<f64> {
        let plan = plan_of(doc, id)?;
        neighbours::parallel_gaps(&plan, &walls_plan(doc))
            .into_iter()
            .flatten()
            .find(|(side, _)| *side == Side::Left)
            .map(|(_, gap)| gap.distance)
    }

    fn end_gap(doc: &Document, id: u64, index: usize) -> Option<f64> {
        let plan = plan_of(doc, id)?;
        neighbours::end_gaps(&plan, &walls_plan(doc))[index].map(|gap| gap.distance)
    }

    fn opening_left_gap(doc: &Document, id: u64) -> Option<f64> {
        let host = doc.opo_object(id)?.host.as_ref()?.wall;
        let plan = plan_of(doc, host)?;
        let gaps = neighbours::opening_gaps(direction_length(&plan), &spans_of(doc, host), id)?;
        Some(gaps[0].distance)
    }

    #[test]
    fn a_shown_distance_becomes_an_aligned_dimension_set_off_its_line() {
        let doc = Document::default();
        let line = Line {
            slot: Slot::Side(Side::Left),
            mm: 800.0,
            start: [0.0, 0.0],
            end: [3000.0, 0.0],
        };
        let dimension = dimension_of(&doc, line, 0.0).expect("a measured line");
        assert_eq!(dimension.kind, DimensionKind::Aligned);
        assert_eq!(dimension.first, [0.0, 0.0, 0.0]);
        assert_eq!(dimension.second, [3000.0, 0.0, 0.0]);
        assert_eq!(
            dimension.line,
            [1500.0, 500.0, 0.0],
            "set off to the left by 500 mm"
        );
    }

    #[test]
    fn a_parallel_wall_moves_sideways_and_its_neighbour_stays() {
        let mut doc = Document::default();
        let selected = wall(&mut doc, [0.0, 0.0], [3000.0, 0.0]);
        let neighbour = wall(&mut doc, [0.0, 500.0], [3000.0, 500.0]);
        assert!(move_side(&mut doc, selected, Side::Left, 800.0));
        let gap = left_gap(&doc, selected).expect("a neighbour on the left");
        assert!((gap - 800.0).abs() < 1e-6, "the gap is {gap}, not 800");
        assert_eq!(
            corners_of(&doc, neighbour),
            vec![[0.0, 500.0, 0.0], [3000.0, 500.0, 0.0]],
            "the neighbour does not move"
        );
        // The selected wall moved away from the neighbour, so both its ends are lower than before.
        assert!(corners_of(&doc, selected).iter().all(|p| p[1] < 0.0));
    }

    #[test]
    fn a_crossing_wall_end_moves_only_that_end_along_its_line() {
        let mut doc = Document::default();
        let selected = wall(&mut doc, [0.0, 0.0], [3000.0, 0.0]);
        let crossing = wall(&mut doc, [2000.0, -1000.0], [2000.0, 1000.0]);
        let before = corners_of(&doc, crossing);
        assert!(move_end(&mut doc, selected, 1, 1500.0));
        let gap = end_gap(&doc, selected, 1).expect("a crossing wall at that end");
        assert!((gap - 1500.0).abs() < 1e-6, "the gap is {gap}, not 1500");
        let moved = corners_of(&doc, selected);
        assert_eq!(moved[0], [0.0, 0.0, 0.0], "the other end stays");
        assert_eq!(moved[1][1], 0.0, "the moved end stays on the wall's line");
        assert_eq!(
            corners_of(&doc, crossing),
            before,
            "the crossing wall does not move"
        );
    }

    #[test]
    fn an_opening_cannot_run_past_the_wall_start() {
        let mut doc = Document::default();
        let host = wall(&mut doc, [0.0, 0.0], [5000.0, 0.0]);
        let opening = door(&mut doc, host, 2000.0, 1000.0);
        let before = doc
            .opo_object(opening)
            .and_then(|o| o.host.as_ref())
            .map(|h| h.distance);
        assert!(
            !move_opening(&mut doc, opening, Side::Left, -100.0),
            "an opening past the wall's start is refused"
        );
        let after = doc
            .opo_object(opening)
            .and_then(|o| o.host.as_ref())
            .map(|h| h.distance);
        assert_eq!(before, after, "a refused opening does not move");
        assert!(move_opening(&mut doc, opening, Side::Left, 1000.0));
        let gap = opening_left_gap(&doc, opening).expect("a gap to the wall's start");
        assert!((gap - 1000.0).abs() < 1e-6, "the gap is {gap}, not 1000");
    }

    #[test]
    fn a_neighbour_distance_end_on_a_wall_face_is_tied_to_that_wall_and_any_other_end_is_plain() {
        let mut doc = Document::default();
        let selected = wall(&mut doc, [0.0, 0.0], [3000.0, 0.0]);
        let neighbour = wall(&mut doc, [0.0, 500.0], [3000.0, 500.0]);
        // The selected wall's left face at its start, and the neighbour's right face, which looks back.
        let on_selected = tie_for(&doc, [0.0, 100.0], 0.0, selected).expect("a face is tied");
        assert_eq!(on_selected.object, selected);
        assert_eq!(
            on_selected.place,
            Place::WallFace {
                face: Face::Left,
                along: Along::Start
            }
        );
        let on_neighbour = tie_for(&doc, [0.0, 400.0], 0.0, selected).expect("a face is tied");
        assert_eq!(on_neighbour.object, neighbour);
        assert_eq!(
            on_neighbour.place,
            Place::WallFace {
                face: Face::Right,
                along: Along::Start
            }
        );
        assert!(
            tie_for(&doc, [1500.0, 50.0], 0.0, selected).is_none(),
            "off every face: a plain point"
        );
    }
}
