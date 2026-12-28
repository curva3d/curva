//! Rooms edited by hand: a room's outline is a closed curve, and an edit to it is refused, with its
//! reason, when it would cross itself, leave a hole outside, or change a locked room. A room edited
//! so stops following its walls (spec `visualarq-documentation.md` §2). The handles and the other
//! edits wait for their own slices.

use crate::Document;
use crate::Shape;
use crate::room_spaces::ROOM_MANUAL_KEY;
use crate::spaces::{OUTLINE_KEY, holes_of};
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
