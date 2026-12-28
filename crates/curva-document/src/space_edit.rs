//! Rooms edited by hand: a room's outline is a closed curve, and an edit to it is refused, with its
//! reason, when it would cross itself, leave a hole outside, or change a locked room. A room edited
//! so stops following its walls (spec `visualarq-documentation.md` §2). The handles and the other
//! edits wait for their own slices.

use crate::Document;
use crate::Shape;
use crate::room_spaces::ROOM_MANUAL_KEY;
use crate::annotation::Annotation;
use crate::spaces::{OUTLINE_KEY, area_within, holes_of};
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

impl Document {
    /// The outline points of a room, read from its label's outline curve.
    #[must_use]
    pub fn room_outline(&self, label: u64) -> Option<Vec<Point>> {
        let object = self.state.objects.iter().find(|o| o.id == label)?;
        let id: u64 = object.user_text.get(OUTLINE_KEY)?.parse().ok()?;
        let curve = self.state.objects.iter().find(|o| o.id == id)?;
        curve.shape.curve()?.sample().ok()
    }

    /// The holes of a room, read from its label, as the outlines they are drawn with.
    #[must_use]
    pub fn holes_of_room(&self, label: u64) -> Vec<Vec<Point>> {
        match self.state.objects.iter().find(|o| o.id == label) {
            Some(object) => holes_of(&self.state.objects, &object.user_text),
            None => Vec::new(),
        }
    }

    /// Replaces a room's outline as one undo step. Refused, with the reason, when the outline crosses
    /// itself, has fewer than three corners, or the room has no outline.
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
    /// that a change leaves outside it goes to the room's centre. Refused, writing nothing, when a room is locked
    /// or a hole of one would fall outside it.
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
            self.replace_shape(id, Shape::Curve(curve));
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

    /// Makes a closed curve the outline of a room, as one undo step: its corners, without a repeated last point.
    /// The room keeps its height. Refused, with the reason, when the curve is not closed or its outline crosses
    /// itself.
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
    /// The area of a room, less its holes, in the model's units squared.
    #[must_use]
    pub fn room_area(&self, label: u64) -> Option<f64> {
        let outline = self.room_outline(label)?;
        let object = self.state.objects.iter().find(|o| o.id == label)?;
        let holes = holes_of(&self.state.objects, &object.user_text);
        Some(area_within(&outline, &holes))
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
}

impl Document {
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

    /// Moves the corner of room `label` that is at `from` to `to`, as one undo step; false when no corner is there or
    /// the change is refused. The corner drag of a room uses this, as it does a slab's corner.
    pub fn move_room_corner_from(
        &mut self,
        label: u64,
        from: Point,
        to: Point,
    ) -> Result<(), OutlineRefusal> {
        let index = self
            .room_outline(label)
            .and_then(|o| o.iter().position(|p| *p == from))
            .ok_or(OutlineRefusal::NoOutline)?;
        let reach = crate::follows_walls::reach_for(self.state.unit.millimetres());
        self.move_room_corner(label, index, to, reach)
    }

    /// Adds a corner at `at` on edge `edge` of room `label`, as one undo step. Refused when the outline would cross
    /// itself.
    pub fn add_room_corner(&mut self, label: u64, edge: usize, at: Point) -> Result<(), OutlineRefusal> {
        let outline = self.room_outline(label).ok_or(OutlineRefusal::NoOutline)?;
        let next = add_corner(&outline, edge, at).ok_or(OutlineRefusal::TooFew)?;
        self.set_room_outline(label, next)
    }

    /// Removes corner `index` of room `label`, as one undo step. A room keeps at least three corners, so a triangle
    /// is refused.
    pub fn remove_room_corner(&mut self, label: u64, index: usize) -> Result<(), OutlineRefusal> {
        let outline = self.room_outline(label).ok_or(OutlineRefusal::NoOutline)?;
        let next = remove_corner(&outline, index)?;
        self.set_room_outline(label, next)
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
