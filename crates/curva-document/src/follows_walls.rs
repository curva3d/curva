//! Things that follow walls: a roof or a slab whose outline is the walls' outline, measured to a
//! face and pushed out by an offset. Nothing here is roof-specific. A follower keeps a
//! [`FollowsWalls`] record; when a wall changes, the outline is worked out again from the walls
//! with [`outline_again`]. Lengths are in the model's units.

use crate::floor_area::{Measure, measured_outline, offset_loop};
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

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

/// Where the walls stop meeting: the index of the wall after which the next one does not start.
/// The last index is the walls' last end not meeting the first wall's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap(pub usize);

fn near(a: Point, b: Point, tolerance: f64) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= tolerance
}

/// The walls' centre paths chained into one closed loop, each wall taken in the direction that
/// continues from the one before. `tolerance` is how far apart two ends may be and still meet.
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

/// The outline a follower has now: the walls' centre loop measured to its face and pushed out by
/// the offset. Walls `thickness` thick, in the model's units. The loop is counter-clockwise, as
/// [`measured_outline`] takes it.
#[must_use]
pub fn outline_again(centre: &[Point], thickness: f64, record: &FollowsWalls) -> Vec<Point> {
    let base = measured_outline(centre, thickness, record.measure);
    if record.offset == 0.0 {
        return base;
    }
    // A positive offset of a counter-clockwise loop is inward, so the overhang is negative.
    offset_loop(&base, -record.offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Vec<Point>> {
        // Counter-clockwise, 8000 by 6000, as four walls that meet at their ends.
        vec![
            vec![[0.0, 0.0, 0.0], [8000.0, 0.0, 0.0]],
            vec![[8000.0, 0.0, 0.0], [8000.0, 6000.0, 0.0]],
            vec![[8000.0, 6000.0, 0.0], [0.0, 6000.0, 0.0]],
            vec![[0.0, 6000.0, 0.0], [0.0, 0.0, 0.0]],
        ]
    }

    fn extent(loop_: &[Point]) -> (f64, f64) {
        let xs = loop_.iter().map(|p| p[0]);
        let ys = loop_.iter().map(|p| p[1]);
        let width = xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min);
        let height = ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min);
        (width, height)
    }

    #[test]
    fn four_walls_chain_into_one_closed_loop() {
        let loop_ = chain(&square(), 1.0).expect("they close");
        assert_eq!(loop_.len(), 4);
    }

    #[test]
    fn a_wall_that_does_not_meet_its_neighbour_is_a_gap() {
        let mut walls = square();
        walls[2] = vec![[8100.0, 6000.0, 0.0], [0.0, 6000.0, 0.0]];
        assert_eq!(chain(&walls, 1.0), Err(Gap(1)));
    }

    #[test]
    fn the_outer_face_of_300_mm_walls_with_a_500_overhang_is_9300_by_7300() {
        let centre = chain(&square(), 1.0).unwrap();
        let record = FollowsWalls {
            walls: vec![1, 2, 3, 4],
            measure: Measure::Outer,
            offset: 500.0,
        };
        // The outer face is 150 out, and the overhang 500 more: 8000 + 2 x 650 by 6000 + 2 x 650.
        let (width, height) = extent(&outline_again(&centre, 300.0, &record));
        assert!((width - 9300.0).abs() < 1e-6, "{width}");
        assert!((height - 7300.0).abs() < 1e-6, "{height}");
    }
}
