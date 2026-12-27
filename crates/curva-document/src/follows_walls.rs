//! Things that follow walls: a roof or a slab whose outline is the walls' outline, measured to a
//! face and pushed out by an offset. Nothing here is roof-specific. A follower keeps a
//! [`FollowsWalls`] record. The outline is worked out from the walls' plan outlines: their union's
//! outer loop, measured to the record's face, then pushed out by the overhang. The walls' centre
//! paths are used only to name the gap where nothing closes. Lengths are in the model's units.

use crate::floor_area::{Measure, footprints_from_outlines, measure_outline, offset_loop};
use crate::outline_join;
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// The file's reach: a millimetre, in the model's units, converted once from its millimetres per unit.
#[must_use]
pub fn reach_for(millimetres_per_unit: f64) -> f64 {
    1.0 / millimetres_per_unit
}

/// The key a follower's record is kept under in its values, so the file keeps it with them.
pub const FOLLOWS_KEY: &str = "follows_walls";

/// The walls a follower was made from, and how its outline is measured from them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FollowsWalls {
    /// The walls, by id, in order around the outline.
    pub walls: Vec<u64>,
    /// The face the outline is measured to.
    pub measure: Measure,
    /// How far the outline lies outside the measured face: an overhang. Zero for none.
    pub offset: f64,
}

/// Whether a plan point lies inside a closed loop of points.
#[must_use]
pub fn loop_holds(loop_: &[Point], point: Point) -> bool {
    let ring: Vec<[f64; 2]> = loop_.iter().map(|p| [p[0], p[1]]).collect();
    outline_join::inside_ring([point[0], point[1]], &ring)
}

/// The area of a closed loop of points, in the model's units squared.
#[must_use]
pub fn loop_area(loop_: &[Point]) -> f64 {
    signed_area(loop_).abs()
}

/// The key a follower keeps its courtyards under in its values, beside its walls' record.
pub const COURTYARDS_KEY: &str = "follows_courtyards";

/// A courtyard a follower leaves open: a point in it, and the walls round it, which its hole is found from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Courtyard {
    /// A point in the courtyard, in plan.
    pub point: Point,
    /// The walls round it, in the file's ids.
    pub walls: Vec<u64>,
}

/// The inner face of the walls round a courtyard, as a closed loop: the hole it leaves in a slab or roof.
/// `wall_picks` are points on those walls' centre lines, and `point` is a point in the courtyard. The hole is
/// the one of the walls' regions that holds `point`.
///
/// # Errors
/// A message when the walls do not join into closed loops, or no hole holds the point.
pub fn courtyard_hole(
    outlines: &[Curve],
    wall_picks: &[Point],
    point: Point,
) -> Result<Vec<Point>, String> {
    let lists = outline_join::regions(outlines, wall_picks, PLAN, false)
        .map_err(|_| "the walls' outlines do not join into closed loops".to_owned())?;
    let err = |e: curva_kernel::KernelError| format!("{e:?}");
    for list in &lists {
        for hole in list.iter().skip(1) {
            let points = hole.sample().map_err(err)?;
            let ring: Vec<[f64; 2]> = points.iter().map(|p| [p[0], p[1]]).collect();
            if outline_join::inside_ring([point[0], point[1]], &ring) {
                return Ok(points);
            }
        }
    }
    Err("no courtyard holds the point".to_owned())
}

/// The hole as the eaves over it leave it: its edges moved into the courtyard by `overhang`, so that eaves
/// going out over a courtyard shrink it. A zero overhang keeps it as it is.
#[must_use]
pub fn hole_after_overhang(hole: &[Point], overhang: f64) -> Vec<Point> {
    if overhang == 0.0 {
        return hole.to_vec();
    }
    // offset_loop moves a counter-clockwise loop's edges inward for a positive distance, a clockwise one's outward.
    let sign = if signed_area(hole) >= 0.0 { 1.0 } else { -1.0 };
    offset_loop(hole, sign * overhang)
}

/// Where the walls stop meeting: the index of the wall after which the next one does not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap(pub usize);

fn near(a: Point, b: Point, tolerance: f64) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= tolerance
}

/// The walls' centre paths chained into one closed loop, each wall taken in the direction that
/// continues from the one before. Used to name the gap where the walls do not close.
///
/// # Errors
/// The [`Gap`] where the walls do not meet.
pub fn chain(paths: &[Vec<Point>], tolerance: f64) -> Result<Vec<Point>, Gap> {
    let mut loop_: Vec<Point> = Vec::new();
    for (i, path) in paths.iter().enumerate() {
        let (Some(&first), Some(&last)) = (path.first(), path.last()) else {
            return Err(Gap(i));
        };
        if loop_.is_empty() {
            loop_.extend_from_slice(path);
            continue;
        }
        let end = *loop_.last().expect("the loop has a point");
        if near(end, first, tolerance) {
            loop_.extend_from_slice(&path[1..]);
        } else if near(end, last, tolerance) {
            loop_.extend(path.iter().rev().skip(1));
        } else {
            return Err(Gap(i.saturating_sub(1)));
        }
    }
    let (Some(&start), Some(&end)) = (loop_.first(), loop_.last()) else {
        return Err(Gap(0));
    };
    if !near(start, end, tolerance) {
        return Err(Gap(paths.len().saturating_sub(1)));
    }
    loop_.pop();
    Ok(loop_)
}

/// The outline a follower has now: the outer loop of the building the `pick` point lies in, from
/// the walls' plan outlines, measured to the record's face and pushed out by its overhang. The
/// outlines are closed plan curves, one for each wall, in `mm_per_unit` millimetres to a unit.
///
/// # Errors
/// A message when the pick lies in no wall, or the walls' outlines do not join into a loop.
pub fn outline_again(
    outlines: &[Curve],
    pick: Point,
    mm_per_unit: f64,
    record: &FollowsWalls,
) -> Result<Vec<Point>, String> {
    let footprints = footprints_from_outlines(outlines, &[pick], &[], &[], mm_per_unit)?;
    let outer = footprints
        .first()
        .map(|footprint| footprint.outline.clone())
        .ok_or_else(|| "no building at the pick".to_owned())?;
    let measured = measure_outline(outlines, &outer, record.measure)?;
    if record.offset == 0.0 {
        return Ok(measured);
    }
    // A positive offset is inward for a counter-clockwise loop, so the overhang is negative then.
    let sign = if signed_area(&measured) >= 0.0 {
        -1.0
    } else {
        1.0
    };
    Ok(offset_loop(&measured, sign * record.offset))
}

/// The loop's signed area (positive when it runs counter-clockwise).
fn signed_area(loop_: &[Point]) -> f64 {
    loop_
        .iter()
        .zip(loop_.iter().cycle().skip(1))
        .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
        .sum::<f64>()
        / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall of `thickness` along the centre line from `a` to `b`, as a closed plan curve. Its
    /// ends run half a thickness past the centre line so that walls meeting at a corner join.
    fn wall(a: Point, b: Point, thickness: f64) -> Curve {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        let (u, n) = ([dx / length, dy / length], [-dy / length, dx / length]);
        let h = thickness / 2.0;
        let at = |p: Point, along: f64, across: f64| {
            [
                p[0] + u[0] * along + n[0] * across,
                p[1] + u[1] * along + n[1] * across,
                0.0,
            ]
        };
        let corners = [at(a, -h, h), at(b, h, h), at(b, h, -h), at(a, -h, -h)];
        Curve::polyline(corners.to_vec(), true).expect("a closed wall")
    }

    /// The house: four outer walls of 300 mm around an 8000 by 6000 mm plan, scaled to the model.
    fn house(scale: f64) -> Vec<Curve> {
        let p = |x: f64, y: f64| [x * scale, y * scale, 0.0];
        vec![
            wall(p(0.0, 0.0), p(8000.0, 0.0), 300.0 * scale),
            wall(p(8000.0, 0.0), p(8000.0, 6000.0), 300.0 * scale),
            wall(p(8000.0, 6000.0), p(0.0, 6000.0), 300.0 * scale),
            wall(p(0.0, 6000.0), p(0.0, 0.0), 300.0 * scale),
        ]
    }

    fn extent(loop_: &[Point]) -> (f64, f64) {
        let xs = loop_.iter().map(|p| p[0]);
        let ys = loop_.iter().map(|p| p[1]);
        let width = xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min);
        let height = ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min);
        (width, height)
    }

    fn record(offset: f64) -> FollowsWalls {
        FollowsWalls {
            walls: vec![1, 2, 3, 4],
            measure: Measure::Outer,
            offset,
        }
    }

    #[test]
    fn the_outer_face_of_300_mm_walls_with_a_500_overhang_is_9300_by_7300() {
        let outline = outline_again(&house(1.0), [4000.0, 0.0, 0.0], 1.0, &record(500.0)).unwrap();
        let (width, height) = extent(&outline);
        assert!((width - 9300.0).abs() < 1e-6, "{width}");
        assert!((height - 7300.0).abs() < 1e-6, "{height}");
    }

    #[test]
    fn an_inner_wall_changes_nothing() {
        let mut walls = house(1.0);
        walls.push(wall([4000.0, 0.0, 0.0], [4000.0, 6000.0, 0.0], 100.0));
        let before = outline_again(&house(1.0), [4000.0, 0.0, 0.0], 1.0, &record(500.0)).unwrap();
        let after = outline_again(&walls, [4000.0, 0.0, 0.0], 1.0, &record(500.0)).unwrap();
        assert_eq!(extent(&before), extent(&after));
    }

    #[test]
    fn walls_of_300_and_200_mm_give_their_own_faces() {
        // The south wall is 300 thick and the others 200: the west face is 100 out, the north and
        // east faces 100 out, and the south 150. With a 500 overhang: 9200 by 7250.
        let p = |x: f64, y: f64| [x, y, 0.0];
        let walls = vec![
            wall(p(0.0, 0.0), p(8000.0, 0.0), 300.0),
            wall(p(8000.0, 0.0), p(8000.0, 6000.0), 200.0),
            wall(p(8000.0, 6000.0), p(0.0, 6000.0), 200.0),
            wall(p(0.0, 6000.0), p(0.0, 0.0), 200.0),
        ];
        let (width, height) =
            extent(&outline_again(&walls, p(4000.0, 0.0), 1.0, &record(500.0)).unwrap());
        assert!((width - 9200.0).abs() < 1e-6, "{width}");
        assert!((height - 7250.0).abs() < 1e-6, "{height}");
    }

    #[test]
    fn a_wall_drawn_the_other_way_round_gives_the_same_outline() {
        let mut walls = house(1.0);
        walls[0] = wall([8000.0, 0.0, 0.0], [0.0, 0.0, 0.0], 300.0);
        let before = outline_again(&house(1.0), [4000.0, 0.0, 0.0], 1.0, &record(500.0)).unwrap();
        let after = outline_again(&walls, [4000.0, 0.0, 0.0], 1.0, &record(500.0)).unwrap();
        assert_eq!(extent(&before), extent(&after));
    }

    #[test]
    fn a_metre_model_gives_the_same_outline_as_a_millimetre_one() {
        let outline =
            outline_again(&house(0.001), [4.0, 0.0, 0.0], 1000.0, &record(500.0)).unwrap();
        let (width, height) = extent(&outline);
        assert!((width - 9.3).abs() < 1e-6, "{width}");
        assert!((height - 7.3).abs() < 1e-6, "{height}");
    }

    #[test]
    fn four_centre_paths_chain_and_a_missing_one_names_its_gap() {
        let p = |x: f64, y: f64| [x, y, 0.0];
        let centres = vec![
            vec![p(0.0, 0.0), p(8000.0, 0.0)],
            vec![p(8000.0, 0.0), p(8000.0, 6000.0)],
            vec![p(8000.0, 6000.0), p(0.0, 6000.0)],
            vec![p(0.0, 6000.0), p(0.0, 0.0)],
        ];
        assert_eq!(chain(&centres, 1.0).unwrap().len(), 4);
        let mut open = centres;
        open[2] = vec![p(8100.0, 6000.0), p(0.0, 6000.0)];
        assert_eq!(chain(&open, 1.0), Err(Gap(1)));
    }

    /// The walls of an L-shaped house of 300 mm walls, centre lines 8000 by 3000 at the foot and 4000 by 3000 above,
    /// whose outer face is the outline: its top right corner is cut away.
    fn l_house() -> Vec<Curve> {
        let p = |x: f64, y: f64| [x, y, 0.0];
        vec![
            wall(p(0.0, 0.0), p(8000.0, 0.0), 300.0),
            wall(p(8000.0, 0.0), p(8000.0, 3000.0), 300.0),
            wall(p(8000.0, 3000.0), p(4000.0, 3000.0), 300.0),
            wall(p(4000.0, 3000.0), p(4000.0, 6000.0), 300.0),
            wall(p(4000.0, 6000.0), p(0.0, 6000.0), 300.0),
            wall(p(0.0, 6000.0), p(0.0, 0.0), 300.0),
        ]
    }

    /// The area of a loop, in its own units squared (absolute).
    fn area_of(loop_: &[Point]) -> f64 {
        signed_area(loop_).abs()
    }

    #[test]
    fn the_outer_face_of_an_l_shaped_house_is_an_l_of_40_29_square_metres() {
        // Outer faces lie 150 mm out: the foot is 8300 by 3300 (27.39 m2) and the arm above it 4300 by 3000
        // (12.9 m2), 40.29 m2 in all. The pick sits in the foot.
        let outline = outline_again(&l_house(), [2000.0, 1500.0, 0.0], 1.0, &record(0.0)).unwrap();
        assert!(
            (area_of(&outline) - 40.29e6).abs() < 1.0,
            "{}",
            area_of(&outline)
        );
    }

    #[test]
    fn a_house_far_from_the_origin_is_the_same_house_in_its_place() {
        // The 8000 by 6000 house of the tests above, moved to (1000 m, 2000 m): 9300 by 7300 with the overhang,
        // and its outline sits where the walls are, not at the origin.
        let shift = |p: Point| [p[0] + 1_000_000.0, p[1] + 2_000_000.0, 0.0];
        let walls: Vec<Curve> = house(1.0)
            .into_iter()
            .map(|c| {
                let pts = c.sample().expect("a closed wall");
                Curve::polyline(pts.into_iter().map(shift).collect(), true).expect("a closed wall")
            })
            .collect();
        let outline =
            outline_again(&walls, shift([4000.0, 0.0, 0.0]), 1.0, &record(500.0)).unwrap();
        let (width, height) = extent(&outline);
        assert!((width - 9300.0).abs() < 1e-3, "{width}");
        assert!((height - 7300.0).abs() < 1e-3, "{height}");
        let min_x = outline.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        assert!(
            (min_x - (1_000_000.0 - 150.0 - 500.0)).abs() < 1e-3,
            "{min_x}"
        );
    }

    #[test]
    fn a_courtyard_is_the_inner_face_of_its_walls_and_leaves_the_outline_alone() {
        let p = |x: f64, y: f64| [x, y, 0.0];
        let mut walls = house(1.0);
        walls.push(wall(p(3000.0, 2000.0), p(5000.0, 2000.0), 200.0));
        walls.push(wall(p(5000.0, 2000.0), p(5000.0, 4000.0), 200.0));
        walls.push(wall(p(5000.0, 4000.0), p(3000.0, 4000.0), 200.0));
        walls.push(wall(p(3000.0, 4000.0), p(3000.0, 2000.0), 200.0));
        // The outline is still the house's outer face: the courtyard's walls do not change it.
        let outline = outline_again(&walls, p(4000.0, 0.0), 1.0, &record(0.0)).unwrap();
        assert_eq!(extent(&outline), (8300.0, 6300.0));
        // The courtyard's hole is its inner face, 1800 by 1800 mm, found from one of its walls.
        let hole = courtyard_hole(&walls, &[p(4000.0, 2000.0)], p(4000.0, 3000.0)).unwrap();
        assert!(
            (signed_area(&hole).abs() - 3.24e6).abs() < 1.0,
            "{}",
            signed_area(&hole)
        );
        // Eaves that go 500 mm out over it leave an 800 by 800 mm hole.
        let eaves = hole_after_overhang(&hole, 500.0);
        assert!(
            (signed_area(&eaves).abs() - 0.64e6).abs() < 1.0,
            "{}",
            signed_area(&eaves)
        );
    }
}
