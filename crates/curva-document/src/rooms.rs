//! Rooms that find their walls: the closed room around a point, from the footprints of the walls on
//! its level. Openings are not walls here, so a door does not leak a room, and a column inside a
//! room is an island: a hole in its outline.

use crate::Document;
use crate::Shape;
use crate::opo::{OpoObject, PATH};
use crate::outline_join::{RegionError, face_picks, inside_ring, regions};
use crate::wall_faces::{front_offset, total_thickness_mm};
use curva_kernel::{Curve, Point};
use std::hash::{Hash, Hasher};

const X: Point = [1.0, 0.0, 0.0];
const Y: Point = [0.0, 1.0, 0.0];

/// The thickness a wall is taken to have when its object keeps no layers, in millimetres.
const DEFAULT_THICKNESS_MM: f64 = 200.0;

/// A wall's footprint in plan: the path's segment, with the wall reaching `left` to its left and
/// `right` to its right, in the model's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallLine {
    /// The segment's start.
    pub start: Point,
    /// The segment's end.
    pub end: Point,
    /// How far the wall reaches to the left of the segment.
    pub left: f64,
    /// How far the wall reaches to the right of the segment.
    pub right: f64,
}

/// The room around a point.
#[derive(Clone, Debug, PartialEq)]
pub enum Room {
    /// A closed room: its outline, and the islands inside it as holes.
    Closed {
        /// The outer outline, closed.
        outline: Vec<Point>,
        /// Each island inside the outline, as its own closed outline.
        holes: Vec<Vec<Point>>,
    },
    /// The walls do not close the room.
    Open {
        /// The two points where the room's outline leaves the walls at its opening, when that can
        /// be found.
        gap: Option<[Point; 2]>,
    },
}

/// The walls on a level, as footprints: each segment of each wall's path, with the thickness its
/// layers give and the side of the path the wall lies on, from its location line. `None` is the
/// level of walls that are on no level.
#[must_use]
pub fn level_walls(doc: &Document, level: Option<u64>) -> Vec<WallLine> {
    let per_unit = doc.state().unit.millimetres();
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(x) if x.level.as_ref().map(|l| l.id) == level => Some(x),
            _ => None,
        })
        .flat_map(|x| wall_lines(x, per_unit))
        .collect()
}

/// The footprints of one wall object: none unless it has a path.
fn wall_lines(object: &OpoObject, per_unit: f64) -> Vec<WallLine> {
    let Some(path) = object.inputs.get(PATH) else {
        return Vec::new();
    };
    // The faces are the ones the IFC export gives the same wall (`wall_faces`). The path is OPO's
    // path as built, so a flipped wall's is already reversed. A line with no place for its face
    // is taken as the wall's centre.
    let total = total_thickness_mm(&object.values)
        .filter(|t| *t > 0.0)
        .unwrap_or(DEFAULT_THICKNESS_MM);
    let front = front_offset(&object.values, total).unwrap_or(total / 2.0);
    let (left, right) = (front / per_unit, (total - front) / per_unit);
    path.windows(2)
        .map(|pair| WallLine {
            start: pair[0],
            end: pair[1],
            left,
            right,
        })
        .collect()
}

/// A number that changes when any wall on the level changes, so that a room is found again only
/// then.
#[must_use]
pub fn level_signature(walls: &[WallLine]) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for wall in walls {
        for p in [wall.start, wall.end] {
            for c in p {
                c.to_bits().hash(&mut hash);
            }
        }
        wall.left.to_bits().hash(&mut hash);
        wall.right.to_bits().hash(&mut hash);
    }
    hash.finish()
}

/// A wall's footprint: the segment with its thickness each side of it, reaching the larger side
/// past each end so that walls meeting at a corner fill it. None for a segment with no length.
fn footprint(wall: &WallLine) -> Option<Curve> {
    let d = [wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]];
    let len = d[0].hypot(d[1]);
    if len <= f64::EPSILON {
        return None;
    }
    let u = [d[0] / len, d[1] / len];
    let n = [-u[1], u[0]];
    let reach = wall.left.max(wall.right);
    let z = wall.start[2];
    let a = [wall.start[0] - u[0] * reach, wall.start[1] - u[1] * reach];
    let b = [wall.end[0] + u[0] * reach, wall.end[1] + u[1] * reach];
    let at = |p: [f64; 2], side: f64| [p[0] + n[0] * side, p[1] + n[1] * side, z];
    Curve::polyline(
        vec![
            at(a, wall.left),
            at(b, wall.left),
            at(b, -wall.right),
            at(a, -wall.right),
        ],
        true,
    )
    .ok()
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

/// A rectangle around the walls, so that a room open through a gap reaches its edge and is seen to
/// be open.
struct Frame {
    lo: [f64; 2],
    hi: [f64; 2],
    margin: f64,
    curve: Curve,
}

/// The frame around the footprints, at the height `z`.
fn frame_around(footprints: &[Curve], z: f64) -> Option<Frame> {
    let all = footprints
        .iter()
        .filter_map(|c| c.sample().ok())
        .flatten()
        .map(|p| [p[0], p[1]]);
    let (low, high) = bounds(all)?;
    let margin = (high[0] - low[0]).max(high[1] - low[1]) * 0.25 + 1.0;
    let lo = [low[0] - margin, low[1] - margin];
    let hi = [high[0] + margin, high[1] + margin];
    let curve = Curve::polyline(
        vec![
            [lo[0], lo[1], z],
            [hi[0], lo[1], z],
            [hi[0], hi[1], z],
            [lo[0], hi[1], z],
        ],
        true,
    )
    .ok()?;
    Some(Frame {
        lo,
        hi,
        margin,
        curve,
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
    if footprints.is_empty() || footprints.iter().any(|f| inside_footprint(point, f)) {
        return None;
    }
    let frame = frame_around(&footprints, point[2])?;
    let (lo, hi, margin) = (frame.lo, frame.hi, frame.margin);
    let mut curves = vec![frame.curve];
    curves.extend(footprints);
    curves.extend(columns.iter().cloned());
    let found = match regions(&curves, &[point], [X, Y], false) {
        Ok(found) => found,
        Err(RegionError::Outside | RegionError::Join) => return None,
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

/// Every closed room the walls make, each with a point inside it, and its outline. A room is
/// found once, however many of its faces the picks reach. Columns are not taken here yet, as
/// [`room_at`] takes them: their footprints are not built in this crate (see the pull request).
#[must_use]
pub fn all_rooms(walls: &[WallLine]) -> Vec<(Point, Vec<Point>)> {
    let footprints: Vec<Curve> = walls.iter().filter_map(footprint).collect();
    let Some(frame) = frame_around(&footprints, 0.0) else {
        return Vec::new();
    };
    let size = frame
        .lo
        .iter()
        .chain(frame.hi.iter())
        .fold(0.0_f64, |m, v| m.max(v.abs()))
        .max(1.0);
    let mut curves = vec![frame.curve];
    curves.extend(footprints);
    let mut rooms: Vec<(Point, Vec<Point>)> = Vec::new();
    for pick in face_picks(&curves, size * 1e-5) {
        let inside_found = rooms.iter().any(|(_, outline)| {
            let ring: Vec<[f64; 2]> = outline.iter().map(|p| [p[0], p[1]]).collect();
            inside_ring([pick[0], pick[1]], &ring)
        });
        if inside_found {
            continue;
        }
        if let Some(Room::Closed { outline, .. }) = room_at(walls, &[], pick) {
            rooms.push((pick, outline));
        }
    }
    rooms
}

/// The area a Built room takes beyond its usable outline, in the model's units squared: the layer
/// of each wall along the stretch that borders the room. Where another closed room lies across the
/// wall, the room takes half the thickness (the middle of the wall); where none does, it takes the
/// whole thickness (the outer face of an outside wall, as the finder cannot tell better yet). A
/// stretch with the room on both faces or neither gives nothing.
#[must_use]
pub fn built_extra(walls: &[WallLine], rooms: &[(Point, Vec<Point>)], outline: &[Point]) -> f64 {
    let mine = ring_2d(outline);
    let others: Vec<Vec<[f64; 2]>> = rooms
        .iter()
        .map(|(_, room)| ring_2d(room))
        .filter(|ring| *ring != mine)
        .collect();
    walls
        .iter()
        .map(|wall| wall_share(wall, &mine, &others))
        .sum()
}

/// The area one wall gives a room whose ring is `mine`, with `others` the other closed rooms.
fn wall_share(wall: &WallLine, mine: &[[f64; 2]], others: &[Vec<[f64; 2]>]) -> f64 {
    let start = [wall.start[0], wall.start[1]];
    let d = [wall.end[0] - start[0], wall.end[1] - start[1]];
    let length = d[0].hypot(d[1]);
    let thickness = wall.left + wall.right;
    if length <= 0.0 || thickness <= 0.0 {
        return 0.0;
    }
    let n = [-d[1] / length, d[0] / length];
    let nudge = thickness * 1e-3;
    let (near_left, near_right) = (wall.left + nudge, -(wall.right + nudge));
    let mut cuts = vec![0.0, 1.0];
    let rings = std::iter::once(mine).chain(others.iter().map(Vec::as_slice));
    for ring in rings {
        for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            for off in [near_left, near_right] {
                cuts.extend(probe_cut(start, d, n, off, *a, *b));
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.windows(2)
        .filter(|pair| pair[1] - pair[0] > 1e-12)
        .map(|pair| {
            let t = (pair[0] + pair[1]) / 2.0;
            let p = [start[0] + t * d[0], start[1] + t * d[1]];
            let left = [p[0] + n[0] * near_left, p[1] + n[1] * near_left];
            let right = [p[0] + n[0] * near_right, p[1] + n[1] * near_right];
            let (on_left, on_right) = (inside_ring(left, mine), inside_ring(right, mine));
            if on_left == on_right {
                return 0.0;
            }
            let far = if on_left { right } else { left };
            let shared = others.iter().any(|ring| inside_ring(far, ring));
            let share = if shared { 0.5 } else { 1.0 };
            (pair[1] - pair[0]) * length * thickness * share
        })
        .sum()
}

/// Where the wall's face line (the wall's path moved by `off` along `n`, as a fraction `t` of its
/// length) crosses one edge `a`-`b` of a room, if it does.
fn probe_cut(
    start: [f64; 2],
    d: [f64; 2],
    n: [f64; 2],
    off: f64,
    a: [f64; 2],
    b: [f64; 2],
) -> Option<f64> {
    let e = [b[0] - a[0], b[1] - a[1]];
    let r = [a[0] - start[0] - off * n[0], a[1] - start[1] - off * n[1]];
    let det = e[0] * d[1] - d[0] * e[1];
    if det.abs() < 1e-12 {
        return None;
    }
    let t = (e[0] * r[1] - r[0] * e[1]) / det;
    let u = (d[0] * r[1] - r[0] * d[1]) / det;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// A room's outline as plan points.
/// Whether `point` lies in a wall's footprint: a point in a wall is in no room.
fn inside_footprint(point: Point, footprint: &Curve) -> bool {
    footprint
        .sample()
        .is_ok_and(|points| inside_ring([point[0], point[1]], &ring_2d(&points)))
}

fn ring_2d(room: &[Point]) -> Vec<[f64; 2]> {
    room.iter().map(|q| [q[0], q[1]]).collect()
}

#[cfg(test)]
mod tests {
    use super::{Room, WallLine, all_rooms, built_extra, room_at};

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]]
    }

    #[test]
    fn a_built_room_takes_only_the_stretch_of_a_long_wall_that_borders_it() {
        // One long wall, 6000 long and 200 thick, with two rooms on its same side: each borders
        // half of it, so each takes half of the wall's area, not all of it.
        let wall = WallLine {
            start: [0.0, 0.0, 0.0],
            end: [6000.0, 0.0, 0.0],
            left: 100.0,
            right: 100.0,
        };
        let left = rect(0.0, 100.0, 3000.0, 3000.0);
        let right = rect(3000.0, 100.0, 6000.0, 3000.0);
        let rooms = vec![(left[0], left.clone()), (right[0], right.clone())];
        let each = 3000.0 * 200.0;
        let a = built_extra(&[wall], &rooms, &left);
        let b = built_extra(&[wall], &rooms, &right);
        assert!((a - each).abs() < 1.0, "{a}");
        assert!((b - each).abs() < 1.0, "{b}");
    }

    #[test]
    fn a_built_room_takes_the_outside_wall_whole_and_a_shared_wall_half() {
        // One 200 mm wall along x, 6000 long; the room lies above it, on its left.
        let wall = WallLine {
            start: [0.0, 0.0, 0.0],
            end: [6000.0, 0.0, 0.0],
            left: 100.0,
            right: 100.0,
        };
        let room = rect(0.0, 100.0, 6000.0, 3000.0);
        let outside = built_extra(&[wall], &[(room[0], room.clone())], &room);
        assert!((outside - 6000.0 * 200.0).abs() < 1.0, "{outside}");
        let below = rect(0.0, -3000.0, 6000.0, -100.0);
        let rooms = vec![(room[0], room.clone()), (below[0], below)];
        let shared = built_extra(&[wall], &rooms, &room);
        assert!((shared - 6000.0 * 200.0 / 2.0).abs() < 1.0, "{shared}");
    }
    use curva_kernel::{Curve, Point};

    /// A wall centred on its line, `thickness` thick.
    fn wall(start: [f64; 2], end: [f64; 2], thickness: f64) -> WallLine {
        WallLine {
            start: [start[0], start[1], 0.0],
            end: [end[0], end[1], 0.0],
            left: thickness / 2.0,
            right: thickness / 2.0,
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

    #[test]
    fn a_wall_on_the_finished_side_reaches_its_whole_thickness_one_way() {
        // Its path is its left face and it lies to the right, so the room starts at the path itself.
        let walls = vec![
            WallLine {
                start: [0.0, 0.0, 0.0],
                end: [4000.0, 0.0, 0.0],
                left: 0.0,
                right: 200.0,
            },
            wall([4000.0, 0.0], [4000.0, 3000.0], 200.0),
            wall([4000.0, 3000.0], [0.0, 3000.0], 200.0),
            wall([0.0, 3000.0], [0.0, 0.0], 200.0),
        ];
        let (outline, _) = closed(room_at(&walls, &[], [2000.0, 1500.0, 0.0]));
        let (lo, _) = bbox(&outline);
        assert!(close(lo, [100.0, 0.0], 1.0), "{lo:?}");
    }

    /// The usable areas of the closed rooms of `walls`, in square metres, smallest first, in a
    /// millimetre model.
    fn usable_m2(walls: &[WallLine]) -> Vec<f64> {
        let mut areas: Vec<f64> = all_rooms(walls)
            .iter()
            .map(|(_, outline)| crate::spaces::area(outline) / 1.0e6)
            .collect();
        areas.sort_by(f64::total_cmp);
        areas
    }

    fn assert_m2(got: &[f64], want: &[f64]) {
        assert_eq!(got.len(), want.len(), "{got:?} against {want:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-6, "{got:?} against {want:?}");
        }
    }

    #[test]
    fn a_5000_by_4000_room_in_200_walls_is_20_m2() {
        // The walls' centre lines are 5200 by 4200, 200 thick: the room inside is 5000 by 4000.
        let walls = walls_of_box(5200.0, 4200.0, 200.0, None);
        assert_m2(&usable_m2(&walls), &[20.0]);
    }

    #[test]
    fn a_100_wall_across_it_splits_it_into_two_rooms_of_9_8_m2() {
        // Each side is 2450 by 4000 once the 100 wall takes its 50 on each side: 9.8 m² each.
        let mut walls = walls_of_box(5200.0, 4200.0, 200.0, None);
        walls.push(wall([2600.0, 0.0], [2600.0, 4200.0], 100.0));
        assert_m2(&usable_m2(&walls), &[9.8, 9.8]);
    }

    #[test]
    fn moving_the_east_wall_500_takes_the_east_room_to_11_8_m2() {
        // The east side moves 500 out, with its two corners: the east room is 2950 by 4000.
        let mut walls = walls_of_box(5200.0, 4200.0, 200.0, None);
        walls.push(wall([2600.0, 0.0], [2600.0, 4200.0], 100.0));
        walls[0] = wall([0.0, 0.0], [5700.0, 0.0], 200.0);
        walls[1] = wall([5700.0, 0.0], [5700.0, 4200.0], 200.0);
        walls[2] = wall([5700.0, 4200.0], [0.0, 4200.0], 200.0);
        assert_m2(&usable_m2(&walls), &[9.8, 11.8]);
    }

    /// The same three rooms in a metre model: the usable areas of the closed rooms, in square metres.
    fn usable_m2_metres(walls: &[WallLine]) -> Vec<f64> {
        let mut areas: Vec<f64> = all_rooms(walls)
            .iter()
            .map(|(_, outline)| crate::spaces::area(outline))
            .collect();
        areas.sort_by(f64::total_cmp);
        areas
    }

    #[test]
    fn the_wall_tests_give_the_same_areas_in_a_metre_model() {
        // 5.2 by 4.2 metres of centre lines, 0.2 thick: the room is 5 by 4, 20 m².
        let mut walls = walls_of_box(5.2, 4.2, 0.2, None);
        assert_m2(&usable_m2_metres(&walls), &[20.0]);
        // A 0.1 wall across it: two rooms of 2.45 by 4 = 9.8 m².
        walls.push(wall([2.6, 0.0], [2.6, 4.2], 0.1));
        assert_m2(&usable_m2_metres(&walls), &[9.8, 9.8]);
        // The east side 0.5 out with its corners: the east room is 2.95 by 4 = 11.8 m².
        walls[0] = wall([0.0, 0.0], [5.7, 0.0], 0.2);
        walls[1] = wall([5.7, 0.0], [5.7, 4.2], 0.2);
        walls[2] = wall([5.7, 4.2], [0.0, 4.2], 0.2);
        assert_m2(&usable_m2_metres(&walls), &[9.8, 11.8]);
    }

    #[test]
    fn a_moved_wall_moves_its_room_by_itself_and_one_undo_brings_both_back() {
        use crate::annotation::{Annotation, Text, TextAlign};
        use crate::room_spaces::{ROOM_KEY, ROOM_LEVEL_KEY, level_text, point_text};
        use crate::spaces::{OUTLINE_KEY, area};
        let mut doc = crate::Document::default();
        // Four walls of 250 mm, aligned on their centre lines, round a 5200 by 4200 box.
        let corners = [[0.0, 0.0], [5200.0, 0.0], [5200.0, 4200.0], [0.0, 4200.0]];
        let walls: Vec<u64> = (0..4)
            .map(|i| doc.add_opo(opo_wall([corners[i], corners[(i + 1) % 4]], "centre")))
            .collect();
        // The room's outline (a placeholder until the walls find it), and its label with the point
        // inside the room.
        let outline = doc.add(
            curva_kernel::Curve::polyline(
                vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
                true,
            )
            .expect("a placeholder"),
        );
        let at = [2600.0, 2100.0, 0.0];
        let label = doc.add_annotation(Annotation::Text(Text {
            heading_rows: 0,
            total_rows: 0,
            content: String::new(),
            origin: at,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0,
            font: None,
            align: TextAlign::Centre,
            style: doc.current_annotation_style(),
        }));
        doc.add_user_text(
            label,
            &[
                (ROOM_KEY.to_owned(), point_text(at)),
                (OUTLINE_KEY.to_owned(), outline.to_string()),
                (ROOM_LEVEL_KEY.to_owned(), level_text(None)),
            ],
        );
        let outline_m2 = |doc: &crate::Document| -> f64 {
            let object = doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == outline)
                .expect("the outline");
            let crate::Shape::Curve(curve) = &object.shape else {
                panic!("the outline is not a curve");
            };
            area(&curve.control_points().expect("points")) / 1.0e6
        };
        doc.refresh_history();
        // Inside the centre lines, less 125 mm each side: 4950 by 3950 mm, 19.5525 m².
        assert!((outline_m2(&doc) - 19.5525).abs() < 1e-6, "{}", outline_m2(&doc));
        // Move the east side 500 out, with its two corners; no Update is called.
        let before = doc.state().clone();
        doc.edit_opo(walls[0], |o| {
            o.inputs.insert(crate::opo::PATH.to_owned(), vec![[0.0, 0.0, 0.0], [5700.0, 0.0, 0.0]]);
        });
        doc.edit_opo(walls[1], |o| {
            o.inputs.insert(crate::opo::PATH.to_owned(), vec![[5700.0, 0.0, 0.0], [5700.0, 4200.0, 0.0]]);
        });
        doc.edit_opo(walls[2], |o| {
            o.inputs.insert(crate::opo::PATH.to_owned(), vec![[5700.0, 4200.0, 0.0], [0.0, 4200.0, 0.0]]);
        });
        doc.refresh_history();
        doc.record_change(before);
        // Inside the moved centre lines: 5450 by 3950 mm, 21.5275 m².
        assert!((outline_m2(&doc) - 21.5275).abs() < 1e-6, "{}", outline_m2(&doc));
        assert!(doc.undo());
        assert!((outline_m2(&doc) - 19.5525).abs() < 1e-6, "{}", outline_m2(&doc));
    }

    #[test]
    fn every_closed_room_of_a_level_is_found_once() {
        let mut walls = walls_of_box(8000.0, 3000.0, 200.0, None);
        walls.push(wall([4000.0, 0.0], [4000.0, 3000.0], 200.0));
        let rooms = all_rooms(&walls);
        assert_eq!(rooms.len(), 2, "{rooms:?}");
    }

    #[test]
    fn an_open_room_is_not_among_the_closed_rooms() {
        let walls = walls_of_box(4000.0, 3000.0, 200.0, Some(0));
        assert!(all_rooms(&walls).is_empty());
    }

    /// A wall object along `path` with 250 mm of layers, a 20 mm finish, a 200 mm core and a 30 mm
    /// finish, aligned as `line` says.
    fn opo_wall(path: [[f64; 2]; 2], line: &str) -> crate::opo::OpoObject {
        let points = path.iter().map(|p| [p[0], p[1], 0.0]).collect();
        let mut object = crate::opo::OpoObject::new("IfcWall").with_input(crate::opo::PATH, points);
        object
            .values
            .insert("location_line".into(), serde_json::json!(line));
        object.values.insert(
            "layers".into(),
            serde_json::json!([
                {"thickness": 0.02},
                {"thickness": 0.2, "core": true},
                {"thickness": 0.03}
            ]),
        );
        object
    }

    /// The footprints of a box of four walls, each path as the box goes round, with `line` as the
    /// alignment of every wall.
    fn opo_box(corners: [[f64; 2]; 4], line: &str) -> Vec<WallLine> {
        (0..4)
            .flat_map(|i| {
                let path = [corners[i], corners[(i + 1) % 4]];
                super::wall_lines(&opo_wall(path, line), 1.0)
            })
            .collect()
    }

    #[test]
    fn a_flipped_wall_gives_the_room_of_its_mirror_drawn_the_other_way() {
        // Counter-clockwise with the finish on the right, and clockwise with it on the left, put
        // the same faces on the same side of the room.
        let ccw = [[0.0, 0.0], [6000.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]];
        let cw = [[0.0, 0.0], [0.0, 4000.0], [6000.0, 4000.0], [6000.0, 0.0]];
        let (a, _) = closed(room_at(
            &opo_box(ccw, "finish_right"),
            &[],
            [3000.0, 2000.0, 0.0],
        ));
        let (b, _) = closed(room_at(
            &opo_box(cw, "finish_left"),
            &[],
            [3000.0, 2000.0, 0.0],
        ));
        let (lo_a, hi_a) = bbox(&a);
        let (lo_b, hi_b) = bbox(&b);
        assert!(
            close(lo_a, [250.0, 250.0], 1.0) && close(hi_a, [5750.0, 3750.0], 1.0),
            "{lo_a:?}"
        );
        assert!(
            close(lo_a, lo_b, 1.0) && close(hi_a, hi_b, 1.0),
            "{lo_b:?} {hi_b:?}"
        );
    }

    #[test]
    fn a_core_aligned_wall_leaves_the_room_at_the_face_the_build_puts_it() {
        // The core's left face is 20 mm from the front, so the room starts 20 mm in from each wall's
        // path on its inside.
        let ccw = [[0.0, 0.0], [6000.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]];
        let (room, _) = closed(room_at(
            &opo_box(ccw, "core_left"),
            &[],
            [3000.0, 2000.0, 0.0],
        ));
        let (lo, hi) = bbox(&room);
        assert!(
            close(lo, [20.0, 20.0], 1.0) && close(hi, [5980.0, 3980.0], 1.0),
            "{lo:?} {hi:?}"
        );
    }
}
