//! Rooms that find their walls: the closed room around a point, from the footprints of the walls on
//! its level. A wall with an opening in it leaves its room open, and the room's outline runs out
//! through that opening. A column inside a room is an island: a hole in its outline.

use crate::outline_join::{RegionError, inside_ring, region_of};
use crate::rooms::WallLine;
use curva_kernel::{Curve, Point};

const X: Point = [1.0, 0.0, 0.0];
const Y: Point = [0.0, 1.0, 0.0];
/// The most pairs of wall corners tried as the opening of an open room.
const MAX_OPENINGS: usize = 400;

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
        /// The two corners of the walls at the opening, when that can be found.
        gap: Option<[Point; 2]>,
    },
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

/// A rectangle around the walls, so that a room open through an opening reaches its edge and is
/// seen to be open.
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

/// The outlines of the face around `point`, in world coordinates.
fn outlines_at(curves: &[Curve], point: Point) -> Result<Vec<Vec<Point>>, RegionError> {
    let found = region_of(curves, point, [X, Y])?;
    Ok(found.iter().filter_map(|c| c.sample().ok()).collect())
}

/// Whether any point of the outlines lies on the frame's edge: the room runs out of the walls.
fn reaches_frame(outlines: &[Vec<Point>], frame: &Frame, eps: f64) -> bool {
    outlines
        .iter()
        .any(|o| o.iter().any(|p| on_frame(*p, frame.lo, frame.hi, eps)))
}

/// A thin closed strip along the straight line from `a` to `b`, as a curve on their height.
fn door_curve(a: Point, b: Point, half: f64) -> Option<Curve> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0].hypot(d[1]);
    if len <= 0.0 {
        return None;
    }
    let n = [-d[1] / len * half, d[0] / len * half];
    let at = |p: Point, s: f64| [p[0] + n[0] * s, p[1] + n[1] * s, p[2]];
    Curve::polyline(vec![at(a, 1.0), at(b, 1.0), at(b, -1.0), at(a, -1.0)], true).ok()
}

/// The two corners of the walls that close an open room's opening: the shortest pair whose line,
/// set down as a door, shuts the room off from the frame. Only the corners of the walls around the
/// room are tried, and at most [`MAX_OPENINGS`] pairs.
fn opening_of(
    outlines: &[Vec<Point>],
    curves: &[Curve],
    frame: &Frame,
    footprints: &[Curve],
    point: Point,
    eps: f64,
) -> Option<[Point; 2]> {
    let corners: Vec<Point> = outlines
        .iter()
        .filter(|o| !reaches_frame(std::slice::from_ref(o), frame, eps))
        .flatten()
        .copied()
        .collect();
    let mut pairs: Vec<(f64, Point, Point)> = Vec::new();
    for (i, a) in corners.iter().enumerate() {
        for b in &corners[i + 1..] {
            let d = [b[0] - a[0], b[1] - a[1]];
            let len = d[0].hypot(d[1]);
            if len > eps {
                pairs.push((len, *a, *b));
            }
        }
    }
    pairs.sort_by(|p, q| p.0.total_cmp(&q.0));
    let half = frame.margin * 1e-5;
    pairs.into_iter().take(MAX_OPENINGS).find_map(|(_, a, b)| {
        let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
        if footprints.iter().any(|f| inside_footprint(middle, f)) {
            return None;
        }
        let mut shut = curves.to_vec();
        shut.push(door_curve(a, b, half)?);
        let outlines = outlines_at(&shut, point).ok()?;
        (!reaches_frame(&outlines, frame, eps)).then_some([a, b])
    })
}

/// The room around `point`, given the walls on its level and the columns in it (closed curves).
/// None when there are no walls, or when `point` is in a wall, or in no room the walls could make.
#[must_use]
pub fn room_at(walls: &[WallLine], columns: &[Curve], point: Point) -> Option<Room> {
    let footprints: Vec<Curve> = walls.iter().filter_map(footprint).collect();
    if footprints.is_empty() || footprints.iter().any(|f| inside_footprint(point, f)) {
        return None;
    }
    let frame = frame_around(&footprints, point[2])?;
    let mut curves = vec![frame.curve.clone()];
    curves.extend(footprints.iter().cloned());
    curves.extend(columns.iter().cloned());
    let outlines = outlines_at(&curves, point).ok()?;
    let eps = frame.margin * 1e-6;
    if reaches_frame(&outlines, &frame, eps) {
        let gap = opening_of(&outlines, &curves, &frame, &footprints, point, eps);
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
    use super::{Room, WallLine, room_at};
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

    /// A box of `w` by `h` with walls `t` thick, from `(0, 0)`, without the wall `skip` names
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
                crate::rooms::wall_lines(&opo_wall(path, line), 1.0)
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
}

#[cfg(test)]
mod region_tests {
    use crate::outline_join::{RegionError, region_of};
    use curva_kernel::{Curve, Point};

    const X: Point = [1.0, 0.0, 0.0];
    const Y: Point = [0.0, 1.0, 0.0];

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Curve {
        Curve::polyline(
            vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]],
            true,
        )
        .expect("a square")
    }

    fn pick(x: f64, y: f64) -> Point {
        [x, y, 0.0]
    }

    #[test]
    fn a_curve_apart_from_the_pick_is_not_in_its_region() {
        let a = square(0.0, 0.0, 10.0, 10.0);
        let b = square(20.0, 0.0, 30.0, 10.0);
        let found = region_of(&[a, b], pick(5.0, 5.0), [X, Y]).expect("a region");
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn touching_curves_make_their_own_regions_only() {
        let a = square(0.0, 0.0, 10.0, 10.0);
        let b = square(10.0, 0.0, 20.0, 10.0);
        let found = region_of(&[a, b], pick(5.0, 5.0), [X, Y]).expect("a region");
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn crossing_curves_make_their_overlap_as_one_outline() {
        let a = square(0.0, 0.0, 10.0, 10.0);
        let b = square(5.0, 5.0, 15.0, 15.0);
        let found = region_of(&[a, b], pick(7.0, 7.0), [X, Y]).expect("a region");
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn a_curve_inside_another_leaves_a_region_with_a_hole() {
        let outer = square(0.0, 0.0, 10.0, 10.0);
        let inner = square(3.0, 3.0, 7.0, 7.0);
        let found = region_of(&[outer, inner], pick(1.0, 1.0), [X, Y]).expect("a region");
        assert_eq!(found.len(), 2, "an outer outline and its hole");
    }

    #[test]
    fn a_strip_across_a_square_cuts_it_in_two_for_each_pick() {
        let outer = square(0.0, 0.0, 10.0, 10.0);
        let strip = square(4.0, -1.0, 6.0, 11.0);
        let curves = [outer, strip];
        let left = region_of(&curves, pick(2.0, 5.0), [X, Y]).expect("the left face");
        let right = region_of(&curves, pick(8.0, 5.0), [X, Y]).expect("the right face");
        assert_eq!((left.len(), right.len()), (1, 1));
    }

    #[test]
    fn a_pick_outside_every_curve_is_an_error() {
        let a = square(0.0, 0.0, 10.0, 10.0);
        assert!(matches!(
            region_of(&[a], pick(50.0, 50.0), [X, Y]),
            Err(RegionError::Outside)
        ));
    }
}
