//! Rooms by hand: the edits a room's handles make to its outline. An edge that follows a wall has no handle; a
//! free edge moves across; a boundary that another room shares, with no wall, moves both rooms at once; a corner is
//! added to an edge or taken away; an outline may be replaced by a closed curve. An outline that crosses itself, or
//! that would have fewer than three corners, or a hole outside it, is refused with its reason. Each edit is one undo step,
//! a room edited this way is marked by hand, and the label's
//! area follows the outline.

use crate::Document;
use crate::Shape;
use crate::annotation::Annotation;
use crate::room_spaces::ROOM_MANUAL_KEY;
use crate::spaces::{OUTLINE_KEY, area, area_within, holes_of};
use curva_kernel::Point;

/// Why a room's outline edit is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlineRefusal {
    /// The outline would have fewer than three corners.
    TooFew,
    /// The outline would cross itself.
    Crosses,
    /// The curve given is not closed.
    NotClosed,
    /// The room has no outline to edit.
    NoOutline,
    /// A hole of the room would fall outside the new outline.
    HoleOut,
    /// The room is locked, itself or by its layer.
    Locked,
}

/// Takes the repeated last point off a sampled closed curve, so that the outline has its corners only. The first
/// and last point count as one within `reach`: the file's own 1 mm, in the model's units (see
/// `follows_walls::reach_for`), not a fixed fraction of a unit.
pub fn without_closing_point(points: &mut Vec<Point>, reach: f64) {
    if points.len() > 1 && distance(points[0], points[points.len() - 1]) <= reach {
        points.pop();
    }
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn distance(a: Point, b: Point) -> f64 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

/// The distance from `p` to the segment from `a` to `b`.
#[must_use]
pub fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let ab = sub(b, a);
    let len2 = dot(ab, ab);
    let t = if len2 == 0.0 {
        0.0
    } else {
        (dot(sub(p, a), ab) / len2).clamp(0.0, 1.0)
    };
    let on = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    distance(p, on)
}

/// Whether an edge follows a wall: both its ends lie within `reach` of one wall's line.
#[must_use]
pub fn follows_wall(edge: (Point, Point), walls: &[(Point, Point)], reach: f64) -> bool {
    walls.iter().any(|&(a, b)| {
        distance_to_segment(edge.0, a, b) <= reach && distance_to_segment(edge.1, a, b) <= reach
    })
}

/// Whether another outline shares `edge`: one of its edges lies along `edge`, or `edge` lies along one of its
/// edges, both ends within `reach`. So a boundary shared for part of its length counts, either way round.
#[must_use]
pub fn shares_edge(edge: (Point, Point), other: &[Point], reach: f64) -> bool {
    let on = |p: Point| distance_to_segment(p, edge.0, edge.1) <= reach;
    let m = other.len();
    let other_along = (0..m).any(|i| on(other[i]) && on(other[(i + 1) % m]));
    let edge_along = (0..m).any(|i| {
        let (a, b) = (other[i], other[(i + 1) % m]);
        distance_to_segment(edge.0, a, b) <= reach && distance_to_segment(edge.1, a, b) <= reach
    });
    other_along || edge_along
}

/// The outline with the ends of `edge` put in as corners on any edge of `other` that holds both of them, so that
/// `edge` and that edge are shared corner for corner. Unchanged when no edge of `other` holds both ends.
#[must_use]
pub fn split_on(other: &[Point], edge: (Point, Point), reach: f64) -> Vec<Point> {
    let m = other.len();
    let mut out = Vec::with_capacity(m + 2);
    for i in 0..m {
        let (a, b) = (other[i], other[(i + 1) % m]);
        out.push(a);
        let holds = distance_to_segment(edge.0, a, b) <= reach
            && distance_to_segment(edge.1, a, b) <= reach;
        if !holds {
            continue;
        }
        let mut inserts: Vec<Point> = [edge.0, edge.1]
            .into_iter()
            .filter(|&p| distance(p, a) > reach && distance(p, b) > reach)
            .collect();
        inserts.sort_by(|p, q| distance(*p, a).total_cmp(&distance(*q, a)));
        out.extend(inserts);
    }
    out
}

/// The corners of another outline that move with an edge moved by a handle: those lying on the edge, when the
/// other outline shares it, or when it touches one of the edge's ends (a corner common to three rooms). Empty when
/// the other outline has nothing to do with the edge.
#[must_use]
pub fn joined_vertices(edge: (Point, Point), other: &[Point], reach: f64) -> Vec<usize> {
    let on: Vec<bool> = other
        .iter()
        .map(|&p| distance_to_segment(p, edge.0, edge.1) <= reach)
        .collect();
    let m = other.len();
    let shared = (0..m).any(|i| on[i] && on[(i + 1) % m]);
    let at_end = other
        .iter()
        .any(|&p| distance(p, edge.0) <= reach || distance(p, edge.1) <= reach);
    if !(shared || at_end) {
        return Vec::new();
    }
    (0..m).filter(|&i| on[i]).collect()
}

/// The outline with the corners `indices` moved by `delta`, the others where they are.
#[must_use]
pub fn move_points(outline: &[Point], indices: &[usize], delta: Point) -> Vec<Point> {
    let mut out = outline.to_vec();
    for &index in indices {
        let p = out[index];
        out[index] = [p[0] + delta[0], p[1] + delta[1], p[2] + delta[2]];
    }
    out
}

/// Whether a point lies in an outline in plan, the boundary counting as inside.
#[must_use]
pub fn inside_plan(outline: &[Point], p: Point) -> bool {
    let n = outline.len();
    if (0..n).any(|i| distance_to_segment(p, outline[i], outline[(i + 1) % n]) < 1e-6) {
        return true;
    }
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if p[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether every hole lies inside the outline, in plan: its corners inside and no edge of it crossing the outline.
#[must_use]
pub fn holes_fit(outline: &[Point], holes: &[Vec<Point>]) -> bool {
    holes.iter().all(|hole| {
        let m = hole.len();
        hole.iter().all(|&p| inside_plan(outline, p))
            && (0..m).all(|j| {
                let (c, d) = (hole[j], hole[(j + 1) % m]);
                let n = outline.len();
                (0..n).all(|i| !segments_cross(outline[i], outline[(i + 1) % n], c, d))
            })
    })
}

/// Which way a point turns, looking from `a` to `b` at `c`: positive when left, negative when right.
fn turn(a: Point, b: Point, c: Point) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Whether two segments cross, not counting a touch at an end.
fn segments_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    turn(a, b, c) * turn(a, b, d) < 0.0 && turn(c, d, a) * turn(c, d, b) < 0.0
}

/// Whether an outline crosses itself: two edges that are not neighbours cross.
#[must_use]
pub fn crosses(outline: &[Point]) -> bool {
    let n = outline.len();
    if n < 4 {
        return false;
    }
    (0..n).any(|i| {
        ((i + 2)..n).filter(|&j| !(i == 0 && j == n - 1)).any(|j| {
            segments_cross(
                outline[i],
                outline[(i + 1) % n],
                outline[j],
                outline[(j + 1) % n],
            )
        })
    })
}

/// The outline with a corner `at` added on edge `edge`, after its first corner.
#[must_use]
pub fn add_corner(outline: &[Point], edge: usize, at: Point) -> Option<Vec<Point>> {
    if edge >= outline.len() {
        return None;
    }
    let mut out = outline.to_vec();
    out.insert(edge + 1, at);
    Some(out)
}

/// The outline with corner `index` taken away. Refused when fewer than three corners would remain.
pub fn remove_corner(outline: &[Point], index: usize) -> Result<Vec<Point>, OutlineRefusal> {
    if outline.len() <= 3 || index >= outline.len() {
        return Err(OutlineRefusal::TooFew);
    }
    let mut out = outline.to_vec();
    out.remove(index);
    Ok(out)
}

/// The outline with the edge from corner `edge` to the next moved by `delta`, both its corners with it.
#[must_use]
pub fn move_edge(outline: &[Point], edge: usize, delta: Point) -> Option<Vec<Point>> {
    let n = outline.len();
    if edge >= n {
        return None;
    }
    let mut out = outline.to_vec();
    for index in [edge, (edge + 1) % n] {
        let p = out[index];
        out[index] = [p[0] + delta[0], p[1] + delta[1], p[2] + delta[2]];
    }
    Some(out)
}

impl Document {
    /// The outline points of a room, read from its label's outline curve.
    #[must_use]
    pub fn room_outline(&self, label: u64) -> Option<Vec<Point>> {
        let object = self.state.objects.iter().find(|o| o.id == label)?;
        let id: u64 = object.user_text.get(OUTLINE_KEY)?.parse().ok()?;
        let curve = self.state.objects.iter().find(|o| o.id == id)?;
        curve.shape.curve()?.sample().ok()
    }

    /// The area of a room, less its holes, in the model's units squared.
    #[must_use]
    pub fn room_area(&self, label: u64) -> Option<f64> {
        let outline = self.room_outline(label)?;
        let object = self.state.objects.iter().find(|o| o.id == label)?;
        let holes = holes_of(&self.state.objects, &object.user_text);
        Some(area_within(&outline, &holes))
    }

    /// Replaces a room's outline as one undo step; the label's area follows it. Refused, with the reason, when
    /// the outline crosses itself, has fewer than three corners, or the room has no outline.
    pub fn set_room_outline(
        &mut self,
        label: u64,
        outline: Vec<Point>,
    ) -> Result<(), OutlineRefusal> {
        if outline.len() < 3 {
            return Err(OutlineRefusal::TooFew);
        }
        if crosses(&outline) {
            return Err(OutlineRefusal::Crosses);
        }
        self.write_outlines(vec![(label, outline)])
    }

    /// The holes of a room, read from its label, as the outlines they are drawn with.
    #[must_use]
    pub fn holes_of_room(&self, label: u64) -> Vec<Vec<Point>> {
        match self.state.objects.iter().find(|o| o.id == label) {
            Some(object) => holes_of(&self.state.objects, &object.user_text),
            None => Vec::new(),
        }
    }

    /// Applies one handle's change to a room's outline, as one undo step.
    pub fn edit_room_outline(
        &mut self,
        label: u64,
        change: impl FnOnce(&[Point]) -> Result<Vec<Point>, OutlineRefusal>,
    ) -> Result<(), OutlineRefusal> {
        let outline = self.room_outline(label).ok_or(OutlineRefusal::NoOutline)?;
        let changed = change(&outline)?;
        self.set_room_outline(label, changed)
    }

    /// The other rooms with an outline, as their labels and outlines.
    fn other_rooms(&self, label: u64) -> Vec<(u64, Vec<Point>)> {
        self.state
            .objects
            .iter()
            .filter(|o| o.id != label && o.user_text.contains_key(OUTLINE_KEY))
            .filter_map(|o| Some((o.id, self.room_outline(o.id)?)))
            .collect()
    }

    /// Whether a room is locked, itself or by its layer: its outline may not be edited.
    #[must_use]
    pub fn room_locked(&self, label: u64) -> bool {
        self.state
            .objects
            .iter()
            .find(|o| o.id == label)
            .is_some_and(|o| o.locked || self.state.layer_locked(o.layer))
    }

    /// Writes new outlines for rooms, as one undo step, each becoming a room edited by hand. The label of a room
    /// that a change leaves outside it goes to the room's centre, as when the room is moved. Refused, writing
    /// nothing, when a room is locked or a hole of one would fall outside it.
    fn write_outlines(&mut self, plans: Vec<(u64, Vec<Point>)>) -> Result<(), OutlineRefusal> {
        let checked = self.checked_plans(plans)?;
        let before = self.state.clone();
        let mut kept = Vec::new();
        for (room, points) in checked {
            let old = self.room_outline(room).unwrap_or_default();
            let id: u64 = self
                .state
                .objects
                .iter()
                .find(|o| o.id == room)
                .and_then(|o| o.user_text.get(OUTLINE_KEY))
                .and_then(|t| t.parse().ok())
                .ok_or(OutlineRefusal::NoOutline)?;
            let curve = curva_kernel::Curve::polyline(points.clone(), true)
                .map_err(|_| OutlineRefusal::NotClosed)?;
            self.replace_shape(id, crate::Shape::Curve(curve));
            self.set_flag(room, ROOM_MANUAL_KEY, true);
            kept.push((room, old, points));
        }
        for (room, old, new) in &kept {
            self.keep_label_after_edit(*room, old, new);
        }
        self.refresh_history();
        self.record_change(before);
        Ok(())
    }

    /// The plans, if every room in them may be edited: none locked, and every hole kept inside its outline.
    fn checked_plans(
        &self,
        plans: Vec<(u64, Vec<Point>)>,
    ) -> Result<Vec<(u64, Vec<Point>)>, OutlineRefusal> {
        if plans.iter().any(|(room, _)| self.room_locked(*room)) {
            return Err(OutlineRefusal::Locked);
        }
        if plans
            .iter()
            .any(|(room, points)| !holes_fit(points, &self.holes_of_room(*room)))
        {
            return Err(OutlineRefusal::HoleOut);
        }
        Ok(plans)
    }

    /// The outlines a move of edge `edge` of room `label` by `delta` would write: the room, and every other room
    /// along the edge. Nothing is written; a drag shows its area only when this is accepted.
    pub fn plan_room_edge(
        &self,
        label: u64,
        edge: usize,
        delta: Point,
        reach: f64,
    ) -> Result<Vec<(u64, Vec<Point>)>, OutlineRefusal> {
        let outline = self.room_outline(label).ok_or(OutlineRefusal::NoOutline)?;
        let n = outline.len();
        if n < 3 || edge >= n {
            return Err(OutlineRefusal::TooFew);
        }
        let segment = (outline[edge], outline[(edge + 1) % n]);
        let moved = move_edge(&outline, edge, delta).ok_or(OutlineRefusal::TooFew)?;
        if crosses(&moved) {
            return Err(OutlineRefusal::Crosses);
        }
        let mut plans = vec![(label, moved)];
        for (other, points) in self.other_rooms(label) {
            // An edge of the other room that holds this one is split at its ends first, so both rooms
            // share the whole of it; the corners of the other room on the edge then move with it.
            let points = split_on(&points, segment, reach);
            let joined = joined_vertices(segment, &points, reach);
            if joined.is_empty() {
                continue;
            }
            let next = move_points(&points, &joined, delta);
            if crosses(&next) {
                return Err(OutlineRefusal::Crosses);
            }
            plans.push((other, next));
        }
        self.checked_plans(plans)
    }

    /// Moves the edge `edge` of room `label` by `delta`, and the same edge of every other room that shares it
    /// (with no wall between), as one undo step. Refused when any of the outlines would cross itself.
    pub fn move_room_edge(
        &mut self,
        label: u64,
        edge: usize,
        delta: Point,
        reach: f64,
    ) -> Result<(), OutlineRefusal> {
        let plans = self.plan_room_edge(label, edge, delta, reach)?;
        self.write_outlines(plans)
    }

    /// The outlines a move of corner `index` of room `label` to `to` would write: the room, and every other room
    /// with a corner at the same place. Nothing is written.
    pub fn plan_room_corner(
        &self,
        label: u64,
        index: usize,
        to: Point,
        reach: f64,
    ) -> Result<Vec<(u64, Vec<Point>)>, OutlineRefusal> {
        let outline = self.room_outline(label).ok_or(OutlineRefusal::NoOutline)?;
        let n = outline.len();
        if n < 3 || index >= n {
            return Err(OutlineRefusal::TooFew);
        }
        let from = outline[index];
        let mut moved = outline.clone();
        moved[index] = [to[0], to[1], from[2]];
        if crosses(&moved) {
            return Err(OutlineRefusal::Crosses);
        }
        let mut plans = vec![(label, moved)];
        for (other, points) in self.other_rooms(label) {
            let at: Vec<usize> = (0..points.len())
                .filter(|&i| distance(points[i], from) <= reach)
                .collect();
            if at.is_empty() {
                continue;
            }
            let mut next = points.clone();
            for &i in &at {
                next[i] = [to[0], to[1], points[i][2]];
            }
            if crosses(&next) {
                return Err(OutlineRefusal::Crosses);
            }
            plans.push((other, next));
        }
        self.checked_plans(plans)
    }

    /// Moves corner `index` of room `label` to `to`, and the corner of every other room that is at the same place
    /// (a corner common to three rooms), as one undo step. Refused when any of the outlines would cross itself.
    pub fn move_room_corner(
        &mut self,
        label: u64,
        index: usize,
        to: Point,
        reach: f64,
    ) -> Result<(), OutlineRefusal> {
        let plans = self.plan_room_corner(label, index, to, reach)?;
        self.write_outlines(plans)
    }
}
/// What an edge of a room is, which says what its handle does: an edge that follows a wall has none, one another
/// room shares (with no wall) moves both rooms, and the rest are free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// It follows a wall of the room's level.
    Wall,
    /// It is a boundary shared with the room with this label.
    Shared(u64),
    /// It is free.
    Free,
}

/// The kind of one edge of a room, given the walls of its level and the other rooms' outlines. A wall counts when
/// both ends of the edge lie within its face (its thickness, plus `reach`).
#[must_use]
pub fn edge_kind(
    edge: (Point, Point),
    walls: &[crate::rooms::WallLine],
    others: &[(u64, Vec<Point>)],
    reach: f64,
) -> EdgeKind {
    let on_wall = walls
        .iter()
        .any(|w| follows_wall(edge, &[(w.start, w.end)], w.left.max(w.right) + reach));
    if on_wall {
        return EdgeKind::Wall;
    }
    others
        .iter()
        .find(|(_, points)| shares_edge(edge, points, reach))
        .map_or(EdgeKind::Free, |(other, _)| EdgeKind::Shared(*other))
}

impl Document {
    /// The kind of each edge of a room, in the order of its outline; `None` when the room has no outline.
    #[must_use]
    pub fn room_edge_kinds(&self, label: u64, reach: f64) -> Option<Vec<EdgeKind>> {
        let outline = self.room_outline(label)?;
        let object = self.state.objects.iter().find(|o| o.id == label)?;
        let level: Option<u64> = object
            .user_text
            .get(crate::room_spaces::ROOM_LEVEL_KEY)
            .filter(|t| !t.is_empty())
            .and_then(|t| t.parse().ok());
        let walls = crate::rooms::level_walls(self, level);
        let others: Vec<(u64, Vec<Point>)> = self
            .state
            .objects
            .iter()
            .filter(|o| o.id != label && o.user_text.contains_key(OUTLINE_KEY))
            .filter_map(|o| Some((o.id, self.room_outline(o.id)?)))
            .collect();
        let n = outline.len();
        Some(
            (0..n)
                .map(|i| edge_kind((outline[i], outline[(i + 1) % n]), &walls, &others, reach))
                .collect(),
        )
    }

    /// Makes a closed curve the outline of a room, as one undo step: its corners, without a repeated last point.
    /// Refused, with the reason, when the curve is not closed or its outline crosses itself.
    pub fn set_room_outline_from_curve(
        &mut self,
        label: u64,
        curve: u64,
    ) -> Result<(), OutlineRefusal> {
        let shape = self
            .state
            .objects
            .iter()
            .find(|o| o.id == curve)
            .map(|o| o.shape.clone())
            .ok_or(OutlineRefusal::NoOutline)?;
        let Some(c) = shape.curve() else {
            return Err(OutlineRefusal::NotClosed);
        };
        if !matches!(c.is_closed(), Ok(true)) {
            return Err(OutlineRefusal::NotClosed);
        }
        let mut points = c.sample().map_err(|_| OutlineRefusal::NotClosed)?;
        let reach = crate::follows_walls::reach_for(self.state.unit.millimetres());
        without_closing_point(&mut points, reach);
        // The room keeps the height it had: a curve drawn at another height is taken in plan.
        let height = self
            .room_outline(label)
            .and_then(|o| o.first().map(|p| p[2]))
            .unwrap_or(0.0);
        for p in &mut points {
            p[2] = height;
        }
        self.set_room_outline(label, points)
    }
}

impl Document {
    /// Moves a room's label to `to`, as one undo step. Once moved by hand the label keeps its offset from the room's
    /// centre, so the move holds when the room is drawn again. False when `label` is not a room's label.
    pub fn move_room_label(&mut self, label: u64, to: Point) -> bool {
        let Some(object) = self.state.objects.iter().find(|o| o.id == label) else {
            return false;
        };
        if !object.user_text.contains_key(OUTLINE_KEY) {
            return false;
        }
        let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
            return false;
        };
        let mut moved = text.clone();
        moved.origin = to;
        let before = self.state.clone();
        self.replace_shape(label, Shape::Annotation(Annotation::Text(moved)));
        self.refresh_history();
        self.record_change(before);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rectangle `w` by `h` at the origin, counter-clockwise, in model units.
    fn rect(w: f64, h: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]]
    }

    #[test]
    fn a_rectangle_4_by_3_metres_is_12_square_metres_in_both_units() {
        // In a millimetre model: 4000 by 3000 mm; in a metre model: 4 by 3.
        let mm = area(&rect(4000.0, 3000.0));
        assert!((crate::spaces::square_metres(mm, 1.0) - 12.0).abs() < 1e-9);
        let m = area(&rect(4.0, 3.0));
        assert!((crate::spaces::square_metres(m, 1000.0) - 12.0).abs() < 1e-9);
    }

    #[test]
    fn moving_a_free_edge_out_by_a_metre_adds_its_strip_in_both_units() {
        // The right edge of the 4 by 3 room moves out by 1 m: 5 by 3, which is 15 square metres.
        let mm = move_edge(&rect(4000.0, 3000.0), 1, [1000.0, 0.0, 0.0]).expect("an edge");
        assert!((crate::spaces::square_metres(area(&mm), 1.0) - 15.0).abs() < 1e-9);
        let m = move_edge(&rect(4.0, 3.0), 1, [1.0, 0.0, 0.0]).expect("an edge");
        assert!((crate::spaces::square_metres(area(&m), 1000.0) - 15.0).abs() < 1e-9);
    }

    #[test]
    fn a_hole_in_a_room_is_taken_from_its_area() {
        // A 4 by 3 room with a 1 by 1 hole is 11 square metres.
        let hole = rect(1000.0, 1000.0);
        let room = area_within(&rect(4000.0, 3000.0), &[hole]);
        assert!((crate::spaces::square_metres(room, 1.0) - 11.0).abs() < 1e-9);
    }

    #[test]
    fn a_corner_added_on_an_edge_keeps_the_area_and_a_corner_taken_away_takes_its_triangle() {
        let added = add_corner(&rect(4000.0, 3000.0), 0, [2000.0, 0.0, 0.0]).expect("an edge");
        assert_eq!(added.len(), 5);
        assert!((area(&added) - 12e6).abs() < 1e-6);
        // Taking away the bottom right corner leaves a triangle of half the room: 6 square metres.
        let triangle = remove_corner(&rect(4000.0, 3000.0), 1).expect("four corners");
        assert!((crate::spaces::square_metres(area(&triangle), 1.0) - 6.0).abs() < 1e-9);
        assert_eq!(remove_corner(&triangle, 0), Err(OutlineRefusal::TooFew));
    }

    #[test]
    fn a_bowtie_outline_is_refused_as_crossing_and_a_rectangle_is_not() {
        let bowtie = vec![
            [0.0, 0.0, 0.0],
            [4.0, 3.0, 0.0],
            [4.0, 0.0, 0.0],
            [0.0, 3.0, 0.0],
        ];
        assert!(crosses(&bowtie));
        assert!(!crosses(&rect(4.0, 3.0)));
    }

    #[test]
    fn an_edge_follows_a_wall_only_when_both_its_ends_lie_on_it() {
        let wall = [([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0])];
        let bottom = ([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let top = ([0.0, 3000.0, 0.0], [4000.0, 3000.0, 0.0]);
        assert!(follows_wall(bottom, &wall, 1.0));
        assert!(!follows_wall(top, &wall, 1.0));
    }

    #[test]
    fn a_boundary_two_rooms_share_is_found_in_either_direction() {
        let left = rect(4000.0, 3000.0);
        let right: Vec<Point> = vec![
            [4000.0, 0.0, 0.0],
            [8000.0, 0.0, 0.0],
            [8000.0, 3000.0, 0.0],
            [4000.0, 3000.0, 0.0],
        ];
        let shared = (left[1], left[2]);
        assert!(shares_edge(shared, &right, 1.0));
        assert!(!shares_edge((left[2], left[3]), &right, 1.0));
    }
}

#[cfg(test)]
mod wall_and_contour_tests {
    use super::*;
    use crate::rooms::WallLine;

    fn rect(w: f64, h: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]]
    }

    #[test]
    fn an_edge_on_a_wall_has_no_handle_and_a_free_edge_does() {
        // A wall along the bottom of a 4 by 3 metre room, 200 mm thick, centred on its edge.
        let bottom_wall = WallLine {
            start: [0.0, 0.0, 0.0],
            end: [4000.0, 0.0, 0.0],
            left: 100.0,
            right: 100.0,
        };
        let walls = [bottom_wall];
        let room = rect(4000.0, 3000.0);
        let bottom = (room[0], room[1]);
        let right = (room[1], room[2]);
        assert_eq!(edge_kind(bottom, &walls, &[], 1.0), EdgeKind::Wall);
        assert_eq!(edge_kind(right, &walls, &[], 1.0), EdgeKind::Free);
    }

    #[test]
    fn an_edge_another_room_shares_moves_that_room_too() {
        let room = rect(4000.0, 3000.0);
        let next: Vec<Point> = vec![
            [4000.0, 0.0, 0.0],
            [8000.0, 0.0, 0.0],
            [8000.0, 3000.0, 0.0],
            [4000.0, 3000.0, 0.0],
        ];
        let others = [(7, next)];
        let shared = (room[1], room[2]);
        assert_eq!(edge_kind(shared, &[], &others, 1.0), EdgeKind::Shared(7));
    }

    #[test]
    fn a_closed_curve_becomes_the_room_outline_and_undo_brings_the_old_one_back() {
        let mut doc = Document::default();
        let old = doc.add_shape(crate::Shape::Curve(
            curva_kernel::Curve::polyline(rect(4000.0, 3000.0), true).expect("a closed rectangle"),
        ));
        let label = doc.add_shape(crate::Shape::Curve(
            curva_kernel::Curve::polyline(rect(1.0, 1.0), true).expect("a closed square"),
        ));
        doc.set_user_text(&[label], OUTLINE_KEY, &old.to_string());
        let new = doc.add_shape(crate::Shape::Curve(
            curva_kernel::Curve::polyline(rect(5000.0, 3000.0), true).expect("a closed rectangle"),
        ));
        assert!(doc.set_room_outline_from_curve(label, new).is_ok());
        assert!((doc.room_area(label).expect("an outline") - 15e6).abs() < 1e-3);
        doc.undo();
        assert!((doc.room_area(label).expect("an outline") - 12e6).abs() < 1e-3);
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;
    use crate::annotation::{Text, TextAlign};

    #[test]
    fn a_room_label_moves_by_hand_and_undo_puts_it_back() {
        let mut doc = Document::default();
        let style = doc.current_annotation_style();
        let outline = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(
                vec![
                    [0.0, 0.0, 0.0],
                    [4.0, 0.0, 0.0],
                    [4.0, 3.0, 0.0],
                    [0.0, 3.0, 0.0],
                ],
                true,
            )
            .expect("a closed rectangle"),
        ));
        let label = doc.add_shape(Shape::Annotation(Annotation::Text(Text {
            content: "Room".to_owned(),
            origin: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 0.25,
            font: None,
            align: TextAlign::Left,
            style,
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
        })));
        doc.set_user_text(&[label], OUTLINE_KEY, &outline.to_string());
        assert!(doc.move_room_label(label, [0.5, 0.7, 0.0]));
        let origin_of = |doc: &Document| match &doc.state().object(label).expect("the label").shape
        {
            Shape::Annotation(Annotation::Text(text)) => text.origin,
            _ => panic!("the label is text"),
        };
        assert_eq!(origin_of(&doc), [0.5, 0.7, 0.0]);
        doc.undo();
        assert_eq!(origin_of(&doc), [0.0, 0.0, 0.0]);
    }
}

#[cfg(test)]
mod fit_tests {
    use super::*;
    use crate::spaces::hole_key;

    /// A rectangle from `(x0, y0)` to `(x1, y1)`, counter-clockwise, in model units.
    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]]
    }

    #[test]
    fn a_neighbour_sharing_only_part_of_an_edge_moves_its_corners_on_it() {
        // The left room is 4 by 3 metres; the room beside it shares only its upper 2 metres of right edge.
        // Moving that edge out by 1 m takes the left room to 5 by 3 (15 square metres) and the right room, now
        // 3 by 2 (6 square metres), with it.
        let left = rect(0.0, 0.0, 4000.0, 3000.0);
        let right = rect(4000.0, 1000.0, 8000.0, 3000.0);
        let seg = (left[1], left[2]);
        assert!(shares_edge(seg, &right, 1.0));
        assert_eq!(joined_vertices(seg, &right, 1.0), vec![0, 3]);
        let moved_right = move_points(&right, &[0, 3], [1000.0, 0.0, 0.0]);
        assert!((area(&moved_right) - 6e6).abs() < 1e-6);
        let moved_left = move_edge(&left, 1, [1000.0, 0.0, 0.0]).expect("an edge");
        assert!((area(&moved_left) - 15e6).abs() < 1e-6);
    }

    #[test]
    fn a_room_touching_only_a_corner_of_the_moved_edge_moves_that_corner() {
        // Three rooms meet at (4000, 0): the room below and right of it has its corner there and no edge along
        // the moved edge, so only that corner moves; a room far away is not joined at all.
        let left = rect(0.0, 0.0, 4000.0, 3000.0);
        let seg = (left[1], left[2]);
        let below = rect(4000.0, -2000.0, 8000.0, 0.0);
        assert!(!shares_edge(seg, &below, 1.0));
        assert_eq!(joined_vertices(seg, &below, 1.0), vec![3]);
        assert!(joined_vertices(seg, &rect(10000.0, 0.0, 12000.0, 3000.0), 1.0).is_empty());
    }

    #[test]
    fn a_hole_must_lie_inside_the_outline_to_be_kept() {
        // A 4 by 3 metre room. A hole inside it, or touching its right wall, fits; one that runs past the wall
        // does not.
        let room = rect(0.0, 0.0, 4000.0, 3000.0);
        assert!(holes_fit(&room, &[rect(2000.0, 1000.0, 3000.0, 2000.0)]));
        assert!(holes_fit(&room, &[rect(3000.0, 1000.0, 4000.0, 2000.0)]));
        assert!(!holes_fit(&room, &[rect(3500.0, 1000.0, 4500.0, 2000.0)]));
    }

    #[test]
    fn a_hand_edit_marks_the_room_by_hand_and_a_hole_past_its_wall_refuses_it() {
        // A 4 by 3 metre room with a 1 by 1 metre hole at (2, 1): 11 square metres.
        let mut doc = Document::default();
        let outline = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(rect(0.0, 0.0, 4000.0, 3000.0), true)
                .expect("a rectangle"),
        ));
        let hole = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(rect(2000.0, 1000.0, 3000.0, 2000.0), true)
                .expect("a rectangle"),
        ));
        let label = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(rect(0.0, 0.0, 1.0, 1.0), true).expect("a rectangle"),
        ));
        doc.set_user_text(&[label], OUTLINE_KEY, &outline.to_string());
        doc.set_user_text(&[label], &hole_key(0), &hole.to_string());
        assert!((doc.room_area(label).expect("an outline") - 11e6).abs() < 1e-3);
        // Cut to 2.5 m wide the hole would run past the wall: refused, and the room keeps its shape.
        assert_eq!(
            doc.set_room_outline(label, rect(0.0, 0.0, 2500.0, 3000.0)),
            Err(OutlineRefusal::HoleOut)
        );
        assert!((doc.room_area(label).expect("an outline") - 11e6).abs() < 1e-3);
        assert!(!doc.room_is_manual(label));
        // Cut to 3.5 m wide it fits: 10.5 less the hole, 9.5 square metres, and the room is now edited by hand.
        assert!(
            doc.set_room_outline(label, rect(0.0, 0.0, 3500.0, 3000.0))
                .is_ok()
        );
        assert!((doc.room_area(label).expect("an outline") - 9.5e6).abs() < 1e-3);
        assert!(doc.room_is_manual(label));
    }

    #[test]
    fn a_curve_on_another_height_becomes_the_outline_at_the_room_s_own_height() {
        // The room is a 4 by 3 metre rectangle on the floor (height 0); a 5 by 3 metre curve drawn at 3 m high
        // becomes its outline, and the outline stays on the floor: 15 square metres.
        let mut doc = Document::default();
        let old = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(rect(0.0, 0.0, 4000.0, 3000.0), true)
                .expect("a rectangle"),
        ));
        let label = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(rect(0.0, 0.0, 1.0, 1.0), true).expect("a rectangle"),
        ));
        doc.set_user_text(&[label], OUTLINE_KEY, &old.to_string());
        let high: Vec<Point> = rect(0.0, 0.0, 5000.0, 3000.0)
            .into_iter()
            .map(|p| [p[0], p[1], 3000.0])
            .collect();
        let new = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(high, true).expect("a rectangle"),
        ));
        assert!(doc.set_room_outline_from_curve(label, new).is_ok());
        let outline = doc.room_outline(label).expect("an outline");
        assert!(outline.iter().all(|p| p[2] == 0.0));
        assert!((doc.room_area(label).expect("an outline") - 15e6).abs() < 1e-3);
    }
}

#[cfg(test)]
mod corner_tests {
    use super::*;

    /// A rectangle from `(x0, y0)` to `(x1, y1)`, counter-clockwise, in model units.
    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]]
    }

    /// A room with an outline curve of its own, and its label.
    fn room(doc: &mut Document, outline: Vec<Point>) -> u64 {
        let curve = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(outline, true).expect("a rectangle"),
        ));
        let label = doc.add_shape(Shape::Curve(
            curva_kernel::Curve::polyline(rect(0.0, 0.0, 1.0, 1.0), true).expect("a rectangle"),
        ));
        doc.set_user_text(&[label], OUTLINE_KEY, &curve.to_string());
        label
    }

    #[test]
    fn a_corner_common_to_two_rooms_moves_in_both_when_one_of_them_is_moved() {
        // Two 4 by 3 metre rooms side by side share the line from (4, 0) to (4, 3). Moving the top right corner of
        // the left one to (5, 3) moves the right room's corner there with it: the left room is now 13.5 square
        // metres and the right room, which gave up the triangle at its top left, 10.5.
        let mut doc = Document::default();
        let left = room(&mut doc, rect(0.0, 0.0, 4000.0, 3000.0));
        let right = room(&mut doc, rect(4000.0, 0.0, 8000.0, 3000.0));
        doc.move_room_corner(left, 2, [5000.0, 3000.0, 0.0], 1.0)
            .expect("a corner that fits");
        assert!((doc.room_area(left).expect("an outline") - 13.5e6).abs() < 1e-3);
        assert!((doc.room_area(right).expect("an outline") - 10.5e6).abs() < 1e-3);
        assert!(doc.room_is_manual(left) && doc.room_is_manual(right));
    }
}

#[cfg(test)]
mod split_tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]]
    }

    #[test]
    fn an_edge_inside_a_longer_neighbour_edge_splits_it_and_both_rooms_move_together() {
        // The left room is 4 by 3 metres; its right edge (4,0)-(4,3) lies inside the long left edge of the room
        // beside it, which runs from (4,-1) up to (4,4). Splitting that edge at (4,3) and (4,0) lets both rooms
        // move the edge out by 1 m: the left room is 15 square metres and the right one, now with the notch of its
        // left side at x=5, 16 square metres (4 by 5 less the 4 square metres the notch takes).
        let left = rect(0.0, 0.0, 4000.0, 3000.0);
        let right = rect(4000.0, -1000.0, 8000.0, 4000.0);
        let seg = (left[1], left[2]);
        assert!(shares_edge(seg, &right, 1.0));
        let split = split_on(&right, seg, 1.0);
        assert_eq!(split.len(), 6);
        let joined = joined_vertices(seg, &split, 1.0);
        let moved_right = move_points(&split, &joined, [1000.0, 0.0, 0.0]);
        assert!((area(&moved_right) - 16e6).abs() < 1e-6);
        let moved_left = move_edge(&left, 1, [1000.0, 0.0, 0.0]).expect("an edge");
        assert!((area(&moved_left) - 15e6).abs() < 1e-6);
    }

    #[test]
    fn a_closing_point_that_repeats_the_first_within_the_files_reach_is_dropped() {
        // A millimetre file: a point half a millimetre from the first is the same point; 2 mm is not.
        let mm = crate::follows_walls::reach_for(1.0);
        let mut close = rect(0.0, 0.0, 4000.0, 3000.0);
        close.push([0.5, 0.0, 0.0]);
        without_closing_point(&mut close, mm);
        assert_eq!(close.len(), 4);
        let mut apart = rect(0.0, 0.0, 4000.0, 3000.0);
        apart.push([2.0, 0.0, 0.0]);
        without_closing_point(&mut apart, mm);
        assert_eq!(apart.len(), 5);
        // A metre model: the same 1 mm is 0.001 m, so 0.5 mm goes and 2 mm stays.
        let m = crate::follows_walls::reach_for(1000.0);
        let mut metres = rect(0.0, 0.0, 4.0, 3.0);
        metres.push([0.0005, 0.0, 0.0]);
        without_closing_point(&mut metres, m);
        assert_eq!(metres.len(), 4);
        let mut metres_apart = rect(0.0, 0.0, 4.0, 3.0);
        metres_apart.push([0.002, 0.0, 0.0]);
        without_closing_point(&mut metres_apart, m);
        assert_eq!(metres_apart.len(), 5);
        let mut open = rect(0.0, 0.0, 4000.0, 3000.0);
        without_closing_point(&mut open, mm);
        assert_eq!(open.len(), 4);
    }

    #[test]
    fn a_locked_room_is_refused_with_its_reason_and_keeps_its_shape() {
        let mut doc = Document::default();
        let outline = doc.add_shape(crate::Shape::Curve(
            curva_kernel::Curve::polyline(rect(0.0, 0.0, 4000.0, 3000.0), true)
                .expect("a rectangle"),
        ));
        let label = doc.add_shape(crate::Shape::Curve(
            curva_kernel::Curve::polyline(rect(0.0, 0.0, 1.0, 1.0), true).expect("a rectangle"),
        ));
        doc.set_user_text(&[label], OUTLINE_KEY, &outline.to_string());
        assert!(!doc.room_locked(label));
        doc.lock(&[label]);
        assert!(doc.room_locked(label));
        assert_eq!(
            doc.move_room_edge(label, 1, [1000.0, 0.0, 0.0], 1.0),
            Err(OutlineRefusal::Locked)
        );
        assert!((doc.room_area(label).expect("an outline") - 12e6).abs() < 1e-3);
    }
}
