//! Rooms that find their walls: the closed room around a point, from the footprints of the walls on
//! its level. Openings are not walls here, so a door does not leak a room, and a column inside a
//! room is an island: a hole in its outline.

use crate::outline_join::{RegionError, regions};
use curva_kernel::{Curve, Point};

const X: Point = [1.0, 0.0, 0.0];
const Y: Point = [0.0, 1.0, 0.0];

/// A wall as the plan keeps it: its path's two points, at the height of the first, and its total
/// thickness, all in the model's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallLine {
    pub start: Point,
    pub end: Point,
    pub thickness: f64,
}

/// The room around a point.
#[derive(Clone, Debug, PartialEq)]
pub enum Room {
    /// A closed room: its outline, and the islands inside it as holes.
    Closed {
        outline: Vec<Point>,
        holes: Vec<Vec<Point>>,
    },
    /// The walls do not close the room. `gap` is the two points where the room's outline leaves
    /// the walls at its opening, when that can be found.
    Open { gap: Option<[Point; 2]> },
}

/// A wall's footprint: its thickness along its path, reaching half a thickness past each end so
/// that walls meeting at a corner fill it. None for a wall with no length.
fn footprint(wall: &WallLine) -> Option<Curve> {
    let d = [wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]];
    let len = d[0].hypot(d[1]);
    if len <= f64::EPSILON {
        return None;
    }
    let u = [d[0] / len, d[1] / len];
    let n = [-u[1], u[0]];
    let h = wall.thickness / 2.0;
    let z = wall.start[2];
    let a = [wall.start[0] - u[0] * h, wall.start[1] - u[1] * h];
    let b = [wall.end[0] + u[0] * h, wall.end[1] + u[1] * h];
    let at = |p: [f64; 2], side: f64| [p[0] + n[0] * side, p[1] + n[1] * side, z];
    Curve::polyline(vec![at(a, h), at(b, h), at(b, -h), at(a, -h)], true).ok()
}

/// The lowest and highest corners of the points, in the plane.
fn bounds(points: impl Iterator<Item = [f64; 2]>) -> Option<([f64; 2], [f64; 2])> {
    points.fold(None, |found, p| match found {
        None => Some((p, p)),
        Some((lo, hi)) => Some((
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )),
    })
}

/// Whether a plane point lies on the edge of the rectangle from `lo` to `hi`, within `eps`.
fn on_frame(p: Point, lo: [f64; 2], hi: [f64; 2], eps: f64) -> bool {
    let inside = (0..2).all(|i| p[i] >= lo[i] - eps && p[i] <= hi[i] + eps);
    let edge = (0..2).any(|i| (p[i] - lo[i]).abs() < eps || (p[i] - hi[i]).abs() < eps);
    inside && edge
}

/// The two points where a closed outline leaves the frame's edge on one run of its points: the
/// points just before and after the run, which lie on the walls at the opening.
fn gap_of(outline: &[Point], lo: [f64; 2], hi: [f64; 2], eps: f64) -> Option<[Point; 2]> {
    let n = outline.len();
    if n < 3 {
        return None;
    }
    let frame = |i: usize| on_frame(outline[i % n], lo, hi, eps);
    for start in 0..n {
        if !(frame(start) && !frame(start + n - 1)) {
            continue;
        }
        let mut end = start;
        while frame(end + 1) && end + 1 < start + n {
            end += 1;
        }
        return Some([outline[(start + n - 1) % n], outline[(end + 1) % n]]);
    }
    None
}

/// The room around `point`, given the walls on its level and the columns in it (closed curves).
/// None when there are no walls, or when `point` is in a wall or a column, or in none of the
/// rooms the walls could make.
#[must_use]
pub fn room_at(walls: &[WallLine], columns: &[Curve], point: Point) -> Option<Room> {
    let footprints: Vec<Curve> = walls.iter().filter_map(footprint).collect();
    if footprints.is_empty() {
        return None;
    }
    let all = footprints
        .iter()
        .filter_map(|c| c.sample().ok())
        .flatten()
        .map(|p| [p[0], p[1]]);
    let (low, high) = bounds(all)?;
    // A frame around the walls, so that a room open through a gap reaches it and is seen to.
    let margin = (high[0] - low[0]).max(high[1] - low[1]) * 0.25 + 1.0;
    let lo = [low[0] - margin, low[1] - margin];
    let hi = [high[0] + margin, high[1] + margin];
    let z = point[2];
    let frame = Curve::polyline(
        vec![
            [lo[0], lo[1], z],
            [hi[0], lo[1], z],
            [hi[0], hi[1], z],
            [lo[0], hi[1], z],
        ],
        true,
    )
    .ok()?;
    let mut curves = vec![frame];
    curves.extend(footprints);
    curves.extend(columns.iter().cloned());
    let found = match regions(&curves, &[point], [X, Y], false) {
        Ok(found) => found,
        Err(RegionError::Outside | RegionError::Join(_)) => return None,
    };
    let edges = found.into_iter().next()?;
    let outlines: Vec<Vec<Point>> = edges.iter().filter_map(|c| c.sample().ok()).collect();
    let eps = margin * 1e-6;
    let open = outlines
        .iter()
        .any(|o| o.iter().any(|p| on_frame(*p, lo, hi, eps)));
    if open {
        let gap = outlines.iter().find_map(|o| gap_of(o, lo, hi, eps));
        return Some(Room::Open { gap });
    }
    // The outer outline is the one with the largest extent; the rest are islands.
    let extent = |o: &Vec<Point>| {
        let (a, b) = bounds(o.iter().map(|p| [p[0], p[1]])).unwrap_or(([0.0; 2], [0.0; 2]));
        (b[0] - a[0]) * (b[1] - a[1])
    };
    let outer = (0..outlines.len())
        .max_by(|&i, &j| extent(&outlines[i]).total_cmp(&extent(&outlines[j])))?;
    let holes = outlines
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != outer)
        .map(|(_, o)| o.clone())
        .collect();
    Some(Room::Closed {
        outline: outlines[outer].clone(),
        holes,
    })
}

#[cfg(test)]
mod tests {
    use super::{Room, WallLine, room_at};
    use curva_kernel::{Curve, Point};

    fn wall(start: [f64; 2], end: [f64; 2], thickness: f64) -> WallLine {
        WallLine {
            start: [start[0], start[1], 0.0],
            end: [end[0], end[1], 0.0],
            thickness,
        }
    }

    /// A box of `w` by `h` with walls `t` thick, from `(0, 0)`, without the walls `skip` names
    /// (0 south, 1 east, 2 north, 3 west).
    fn walls_of_box(w: f64, h: f64, t: f64, skip: Option<usize>) -> Vec<WallLine> {
        let all = [
            wall([0.0, 0.0], [w, 0.0], t),
            wall([w, 0.0], [w, h], t),
            wall([w, h], [0.0, h], t),
            wall([0.0, h], [0.0, 0.0], t),
        ];
        all.into_iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != skip)
            .map(|(_, w)| w)
            .collect()
    }

    fn bbox(points: &[Point]) -> ([f64; 2], [f64; 2]) {
        let mut lo = [f64::MAX; 2];
        let mut hi = [f64::MIN; 2];
        for p in points {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        (lo, hi)
    }

    fn close(a: [f64; 2], b: [f64; 2], tol: f64) -> bool {
        (a[0] - b[0]).abs() < tol && (a[1] - b[1]).abs() < tol
    }

    fn closed(room: Option<Room>) -> (Vec<Point>, Vec<Vec<Point>>) {
        match room {
            Some(Room::Closed { outline, holes }) => (outline, holes),
            other => panic!("a closed room, not {other:?}"),
        }
    }

    #[test]
    fn one_room_is_the_space_inside_its_walls() {
        let walls = walls_of_box(4000.0, 3000.0, 200.0, None);
        let (outline, holes) = closed(room_at(&walls, &[], [2000.0, 1500.0, 0.0]));
        let (lo, hi) = bbox(&outline);
        // The walls' centre lines are at the edges, so the room is in from each by half 200.
        assert!(close(lo, [100.0, 100.0], 1.0), "{lo:?}");
        assert!(close(hi, [3900.0, 2900.0], 1.0), "{hi:?}");
        assert!(holes.is_empty());
    }

    #[test]
    fn two_rooms_sharing_a_wall_are_two_rooms() {
        let mut walls = walls_of_box(8000.0, 3000.0, 200.0, None);
        walls.push(wall([4000.0, 0.0], [4000.0, 3000.0], 200.0));
        let (left, _) = closed(room_at(&walls, &[], [1000.0, 1500.0, 0.0]));
        let (right, _) = closed(room_at(&walls, &[], [6000.0, 1500.0, 0.0]));
        let (l_lo, l_hi) = bbox(&left);
        let (r_lo, r_hi) = bbox(&right);
        assert!(close(l_lo, [100.0, 100.0], 1.0) && close(l_hi, [3900.0, 2900.0], 1.0));
        assert!(close(r_lo, [4100.0, 100.0], 1.0) && close(r_hi, [7900.0, 2900.0], 1.0));
    }

    #[test]
    fn an_l_shaped_room_is_one_closed_room() {
        let walls = vec![
            wall([0.0, 0.0], [4000.0, 0.0], 200.0),
            wall([4000.0, 0.0], [4000.0, 2000.0], 200.0),
            wall([4000.0, 2000.0], [2000.0, 2000.0], 200.0),
            wall([2000.0, 2000.0], [2000.0, 4000.0], 200.0),
            wall([2000.0, 4000.0], [0.0, 4000.0], 200.0),
            wall([0.0, 4000.0], [0.0, 0.0], 200.0),
        ];
        let (outline, holes) = closed(room_at(&walls, &[], [1000.0, 1000.0, 0.0]));
        let (lo, hi) = bbox(&outline);
        assert!(close(lo, [100.0, 100.0], 1.0), "{lo:?}");
        assert!(close(hi, [3900.0, 3900.0], 1.0), "{hi:?}");
        assert!(holes.is_empty());
    }

    #[test]
    fn a_free_column_inside_a_room_is_a_hole_in_it() {
        let walls = walls_of_box(4000.0, 3000.0, 200.0, None);
        let column = Curve::polyline(
            vec![
                [1900.0, 1400.0, 0.0],
                [2100.0, 1400.0, 0.0],
                [2100.0, 1600.0, 0.0],
                [1900.0, 1600.0, 0.0],
            ],
            true,
        )
        .expect("a column");
        let (_, holes) = closed(room_at(&walls, &[column], [1000.0, 1500.0, 0.0]));
        assert_eq!(holes.len(), 1);
    }

    #[test]
    fn a_room_with_a_gap_is_open_and_the_gap_is_at_its_opening() {
        let walls = walls_of_box(4000.0, 3000.0, 200.0, Some(0));
        match room_at(&walls, &[], [2000.0, 1500.0, 0.0]) {
            Some(Room::Open { gap: Some([a, b]) }) => {
                assert!(a[1] < 500.0 && b[1] < 500.0, "{a:?} {b:?}");
            }
            other => panic!("an open room with its gap, not {other:?}"),
        }
    }

    #[test]
    fn a_point_in_a_wall_is_in_no_room() {
        let walls = walls_of_box(4000.0, 3000.0, 200.0, None);
        assert_eq!(room_at(&walls, &[], [0.0, 1500.0, 0.0]), None);
    }

    #[test]
    fn a_room_in_a_metre_model_is_the_same_room() {
        let walls = walls_of_box(4.0, 3.0, 0.2, None);
        let (outline, _) = closed(room_at(&walls, &[], [2.0, 1.5, 0.0]));
        let (lo, hi) = bbox(&outline);
        assert!(close(lo, [0.1, 0.1], 1e-3), "{lo:?}");
        assert!(close(hi, [3.9, 2.9], 1e-3), "{hi:?}");
    }
}
