//! Rooms by hand: the edits a room's handles make to its outline. An edge that follows a wall has no handle; a
//! free edge moves across; a boundary that another room shares, with no wall, moves both rooms at once; a corner is
//! added to an edge or taken away; an outline may be replaced by a closed curve. An outline that crosses itself, or
//! that would have fewer than three corners, is refused with its reason. Each edit is one undo step, and the label's
//! area follows the outline.

use crate::Document;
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

/// Whether another outline has the same edge, in either direction, within `reach`.
#[must_use]
pub fn shares_edge(edge: (Point, Point), other: &[Point], reach: f64) -> bool {
    let near = |p: Point, q: Point| distance(p, q) <= reach;
    other
        .iter()
        .zip(other.iter().cycle().skip(1))
        .any(|(&p, &q)| {
            (near(p, edge.0) && near(q, edge.1)) || (near(p, edge.1) && near(q, edge.0))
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
        let id: u64 = self
            .state
            .objects
            .iter()
            .find(|o| o.id == label)
            .and_then(|o| o.user_text.get(OUTLINE_KEY))
            .and_then(|t| t.parse().ok())
            .ok_or(OutlineRefusal::NoOutline)?;
        let curve =
            curva_kernel::Curve::polyline(outline, true).map_err(|_| OutlineRefusal::NotClosed)?;
        let before = self.state.clone();
        self.replace_shape(id, crate::Shape::Curve(curve));
        self.refresh_history();
        self.record_change(before);
        Ok(())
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

    /// Moves the edge `edge` of room `label` by `delta`, and the same edge of every other room that shares it
    /// (with no wall between), as one undo step. Refused when any of the outlines would cross itself.
    pub fn move_room_edge(
        &mut self,
        label: u64,
        edge: usize,
        delta: Point,
        reach: f64,
    ) -> Result<(), OutlineRefusal> {
        let outline = self.room_outline(label).ok_or(OutlineRefusal::NoOutline)?;
        let n = outline.len();
        if n < 3 || edge >= n {
            return Err(OutlineRefusal::TooFew);
        }
        let shared_edge = (outline[edge], outline[(edge + 1) % n]);
        let others: Vec<(u64, Vec<Point>)> = self
            .state
            .objects
            .iter()
            .filter(|o| o.id != label && o.user_text.contains_key(OUTLINE_KEY))
            .filter_map(|o| Some((o.id, self.room_outline(o.id)?)))
            .filter(|(_, points)| shares_edge(shared_edge, points, reach))
            .collect();
        let moved = move_edge(&outline, edge, delta).ok_or(OutlineRefusal::TooFew)?;
        if crosses(&moved) {
            return Err(OutlineRefusal::Crosses);
        }
        let mut plans = vec![(label, moved)];
        for (other, points) in others {
            let m = points.len();
            let Some(index) = (0..m)
                .find(|&i| shares_edge(shared_edge, &[points[i], points[(i + 1) % m]], reach))
            else {
                continue;
            };
            let next = move_edge(&points, index, delta).ok_or(OutlineRefusal::TooFew)?;
            if crosses(&next) {
                return Err(OutlineRefusal::Crosses);
            }
            plans.push((other, next));
        }
        let before = self.state.clone();
        for (room, points) in plans {
            let id: u64 = self
                .state
                .objects
                .iter()
                .find(|o| o.id == room)
                .and_then(|o| o.user_text.get(OUTLINE_KEY))
                .and_then(|t| t.parse().ok())
                .ok_or(OutlineRefusal::NoOutline)?;
            let curve = curva_kernel::Curve::polyline(points, true)
                .map_err(|_| OutlineRefusal::NotClosed)?;
            self.replace_shape(id, crate::Shape::Curve(curve));
        }
        self.refresh_history();
        self.record_change(before);
        Ok(())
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
