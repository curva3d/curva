//! Interior elevations, by position: a room's wall sides in the order they are lettered, clockwise
//! from north, with the direction each looks into the room, the depth a view sees and the crop it
//! shows. The views and their mark are made from these; nothing here touches the model.

use crate::section_line::{ARROW_MM, CIRCLE_MM, reference_name};
use curva_kernel::Point;

/// One wall side of a room, as an interior elevation sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct InteriorSide {
    /// The letter the side is known by on the plan.
    pub reference: String,
    /// The side's two ends in plan (z is 0).
    pub start: Point,
    /// The side's other end.
    pub end: Point,
    /// The unit direction from the side into the room, in plan (z is 0).
    pub inward: Point,
    /// The compass bearing the wall faces, in degrees clockwise from north: 0 north, 90 east.
    pub facing: f64,
}

impl InteriorSide {
    /// The side's length, in the model's unit.
    #[must_use]
    pub fn length(&self) -> f64 {
        (self.end[0] - self.start[0]).hypot(self.end[1] - self.start[1])
    }

    /// The middle of the side, in plan.
    #[must_use]
    pub fn middle(&self) -> Point {
        [
            (self.start[0] + self.end[0]) / 2.0,
            (self.start[1] + self.end[1]) / 2.0,
            0.0,
        ]
    }
}

/// The signed area of an outline in plan: positive when it runs counter-clockwise seen from above.
fn signed_area(room: &[Point]) -> f64 {
    let n = room.len();
    (0..n)
        .map(|i| {
            let (a, b) = (room[i], room[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// The room's sides, lettered from A clockwise from north: the side facing north most is A, then
/// the others in the order a compass turns. Sides of no length are left out; an outline of fewer
/// than three points has none. The outline may run either way round.
#[must_use]
pub fn sides_clockwise(room: &[Point]) -> Vec<InteriorSide> {
    if room.len() < 3 {
        return Vec::new();
    }
    // Seen from above, an edge's outward side is its right when the outline runs counter-clockwise,
    // and its left when it runs clockwise.
    let turn = if signed_area(room) >= 0.0 { 1.0 } else { -1.0 };
    let n = room.len();
    let mut sides: Vec<InteriorSide> = (0..n)
        .filter_map(|i| {
            let (a, b) = (room[i], room[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dy);
            if length <= 0.0 {
                return None;
            }
            let outward = [turn * dy / length, -turn * dx / length];
            let facing = outward[0].atan2(outward[1]).to_degrees().rem_euclid(360.0);
            Some(InteriorSide {
                reference: String::new(),
                start: a,
                end: b,
                inward: [-outward[0], -outward[1], 0.0],
                facing,
            })
        })
        .collect();
    sides.sort_by(|p, q| p.facing.total_cmp(&q.facing));
    // Start with the side nearest north, then go round clockwise from it.
    let from_north = |f: f64| f.min(360.0 - f);
    let first = (0..sides.len())
        .min_by(|&p, &q| from_north(sides[p].facing).total_cmp(&from_north(sides[q].facing)))
        .unwrap_or(0);
    sides.rotate_left(first);
    for (n, side) in sides.iter_mut().enumerate() {
        side.reference = reference_name(n);
    }
    sides
}

/// The distance from the middle of `side`, straight into the room, to the nearest other side of
/// `room`. None when nothing lies in front of it.
#[must_use]
pub fn distance_to_opposite(room: &[Point], side: &InteriorSide) -> Option<f64> {
    let origin = side.middle();
    let d = side.inward;
    let n = room.len();
    (0..n)
        .filter_map(|i| ray_distance(origin, d, room[i], room[(i + 1) % n]))
        .reduce(f64::min)
}

/// Where the ray from `origin` along `d` meets the segment `a` to `b`, as a distance along the ray.
fn ray_distance(origin: Point, d: Point, a: Point, b: Point) -> Option<f64> {
    let e = [b[0] - a[0], b[1] - a[1]];
    let w = [a[0] - origin[0], a[1] - origin[1]];
    let denom = cross([d[0], d[1]], e);
    if denom.abs() < 1e-12 {
        return None;
    }
    let t = cross(w, e) / denom;
    let s = cross(w, [d[0], d[1]]) / denom;
    (t > 1e-6 && (-1e-9..=1.0 + 1e-9).contains(&s)).then_some(t)
}

fn cross(u: [f64; 2], v: [f64; 2]) -> f64 {
    u[0] * v[1] - u[1] * v[0]
}

/// The depth an elevation of a wall sees by default: across the room to the wall behind the
/// opposite one, so nothing behind that wall shows. `distance` is to the opposite wall's near face
/// and `thickness` is that wall's thickness, both in the model's unit.
#[must_use]
pub fn default_depth(distance: f64, thickness: f64) -> f64 {
    distance + thickness
}

/// The crop an elevation shows: the side's length across and the wall's height up, in the model's
/// unit.
#[must_use]
pub fn crop(side: &InteriorSide, wall_height: f64) -> [f64; 2] {
    [side.length(), wall_height]
}

/// The arrow a single mark draws toward `side`: from the edge of the mark's circle toward the
/// middle of the side, `ARROW_MM` long on paper. `unit` is the model's units per millimetre of a
/// mark, as `mark_unit` gives it. Returns the arrow's tail and tip, in plan (z is 0).
#[must_use]
pub fn mark_arrow(mark: Point, side: &InteriorSide, unit: f64) -> [Point; 2] {
    let m = side.middle();
    let (dx, dy) = (m[0] - mark[0], m[1] - mark[1]);
    let length = dx.hypot(dy);
    let (ux, uy) = if length > 0.0 {
        (dx / length, dy / length)
    } else {
        (side.inward[0], side.inward[1])
    };
    let tail_at = CIRCLE_MM / 2.0 * unit;
    let tip_at = tail_at + ARROW_MM * unit;
    let at = |k: f64| [mark[0] + ux * k, mark[1] + uy * k, 0.0];
    [at(tail_at), at(tip_at)]
}

/// Whether `point` lies inside `outline` in plan (a closed ring of points, either way round).
#[must_use]
pub fn inside_outline(outline: &[Point], point: Point) -> bool {
    let n = outline.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let x = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if point[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// The section cut of one side: looking into the room from its wall, reaching `depth` across it.
/// The keep side of a cut is its left, so the cut flips when the room lies on the right.
#[must_use]
pub fn side_cut(side: &InteriorSide, depth: f64) -> Option<crate::section_view::SectionCut> {
    let (dx, dy) = (side.end[0] - side.start[0], side.end[1] - side.start[1]);
    let len = dx.hypot(dy);
    if len <= 0.0 {
        return None;
    }
    let left = [-dy / len, dx / len];
    let flip = left[0] * side.inward[0] + left[1] * side.inward[1] < 0.0;
    crate::section_view::SectionCut::of(&[side.start, side.end], flip, depth, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4000 by 3000 room, counter-clockwise, scaled by `k` (1 for millimetres, 0.001 for metres).
    fn room(k: f64) -> Vec<Point> {
        [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]]
            .iter()
            .map(|p| [p[0] * k, p[1] * k, 0.0])
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn sides_are_lettered_clockwise_from_the_one_facing_north_most() {
        let sides = sides_clockwise(&room(1.0));
        let names: Vec<&str> = sides.iter().map(|s| s.reference.as_str()).collect();
        assert_eq!(names, ["A", "B", "C", "D"]);
        let facing: Vec<f64> = sides.iter().map(|s| s.facing.round()).collect();
        assert_eq!(facing, [0.0, 90.0, 180.0, 270.0]);
        assert!(close(sides[0].length(), 4000.0), "A is the north wall");
        assert!(close(sides[1].length(), 3000.0), "B is the east wall");
    }

    #[test]
    fn a_clockwise_outline_gives_the_same_letters() {
        let mut clockwise = room(1.0);
        clockwise.reverse();
        let sides = sides_clockwise(&clockwise);
        assert_eq!(sides[0].facing.round(), 0.0);
        assert!(close(sides[0].length(), 4000.0));
        assert_eq!(sides[1].facing.round(), 90.0);
    }

    #[test]
    fn a_side_looks_into_the_room() {
        let sides = sides_clockwise(&room(1.0));
        // The north wall looks south, the east wall looks west.
        assert!(close(sides[0].inward[1], -1.0));
        assert!(close(sides[1].inward[0], -1.0));
    }

    #[test]
    fn the_depth_reaches_the_opposite_wall_and_its_thickness() {
        let outline = room(1.0);
        let sides = sides_clockwise(&outline);
        assert!(close(
            distance_to_opposite(&outline, &sides[0]).unwrap(),
            3000.0
        ));
        assert!(close(
            distance_to_opposite(&outline, &sides[1]).unwrap(),
            4000.0
        ));
        assert!(close(default_depth(3000.0, 200.0), 3200.0));
    }

    #[test]
    fn the_crop_is_the_room_width_and_the_wall_height_in_both_units() {
        // In millimetres the walls are 2700 high; in metres, 2.7.
        for k in [1.0, 0.001] {
            let outline = room(k);
            let sides = sides_clockwise(&outline);
            let height = 2700.0 * k;
            let north = crop(&sides[0], height);
            let east = crop(&sides[1], height);
            assert!(close(north[0] / k, 4000.0), "north crop width at scale {k}");
            assert!(
                close(north[1] / k, 2700.0),
                "north crop height at scale {k}"
            );
            assert!(close(east[0] / k, 3000.0), "east crop width at scale {k}");
            assert!(close(east[1] / k, 2700.0), "east crop height at scale {k}");
        }
    }

    #[test]
    fn a_mark_points_its_arrow_at_the_side() {
        let sides = sides_clockwise(&room(1.0));
        // A mark at the room's middle, with 1 unit per mm: the north wall's arrow starts at the
        // circle's edge, 5 mm up, and is 3 mm long.
        let [tail, tip] = mark_arrow([2000.0, 1500.0, 0.0], &sides[0], 1.0);
        assert!(close(tail[0], 2000.0) && close(tail[1], 1505.0));
        assert!(close(tip[1], 1508.0));
    }

    #[test]
    fn a_point_is_inside_its_room_and_not_outside() {
        let outline = room(1.0);
        assert!(inside_outline(&outline, [2000.0, 1500.0, 0.0]));
        assert!(!inside_outline(&outline, [5000.0, 1500.0, 0.0]));
        assert!(!inside_outline(&outline, [2000.0, -10.0, 0.0]));
    }

    #[test]
    fn an_outline_of_fewer_than_three_points_has_no_sides() {
        assert!(sides_clockwise(&[[0.0; 3], [1.0, 0.0, 0.0]]).is_empty());
    }
}
