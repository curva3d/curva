//! A ramp as an object. Its plan path and its rise are stored; the run is the path's length, less
//! the part each corner takes, and the slope is worked out from them. Typing a slope changes the
//! rise. Each straight piece of the path is a flight that takes its share of the rise, in proportion
//! to its run. At a corner the flights stop where their inner edges meet, and a level landing fills
//! the gap. The type is `curva-ramp`, so it cannot be taken for a library type, and an older Curva
//! that does not know it still opens the file. Lengths are in millimetres.

use curva_kernel::{Body, Curve, KernelError, Point};
use serde_json::{Map, Value, json};

use crate::ramps;

/// The type name of a ramp object. Not a library type: an OPO ramp can take this name later.
pub const RAMP_TYPE: &str = "curva-ramp";

/// A ramp's own settings, as an object's values.
pub type Values = Map<String, Value>;

/// The settings of a new ramp: its width, its thickness and its rise. The path is stored apart.
#[must_use]
pub fn new_values(width: f64, thickness: f64, rise: f64) -> Values {
    let mut values = Map::new();
    values.insert("width".to_owned(), json!(width));
    values.insert("thickness".to_owned(), json!(thickness));
    values.insert("rise".to_owned(), json!(rise));
    values
}

/// A number from a ramp's values, or `None` when it is not there.
#[must_use]
pub fn number(values: &Values, key: &str) -> Option<f64> {
    values.get(key)?.as_f64()
}

/// The unit direction and the length of the piece from `from` to `to`, in plan. `None` if they meet.
fn piece(from: Point, to: Point) -> Option<(Point, f64)> {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx.hypot(dy);
    (length > 0.0).then(|| ([dx / length, dy / length, 0.0], length))
}

/// How far back from a corner each of its two flights stops: half the width times the tangent of
/// half the turn. A right-angle corner takes half the width from each piece.
fn trim_at(width: f64, before: Point, after: Point) -> f64 {
    let turn = before[0] * after[0] + before[1] * after[1];
    let angle = turn.clamp(-1.0, 1.0).acos();
    width / 2.0 * (angle / 2.0).tan()
}

/// The flights of a path: each piece's start and end along its centreline, after the corner trims,
/// and its run. Pieces with no run are left out.
fn pieces_of(path: &[Point], width: f64) -> Vec<(Point, Point, f64)> {
    let legs: Vec<(Point, f64)> = path
        .windows(2)
        .filter_map(|pair| piece(pair[0], pair[1]))
        .collect();
    let mut out = Vec::new();
    for (i, (direction, length)) in legs.iter().enumerate() {
        let start_trim = if i > 0 {
            trim_at(width, legs[i - 1].0, *direction)
        } else {
            0.0
        };
        let end_trim = if i + 1 < legs.len() {
            trim_at(width, *direction, legs[i + 1].0)
        } else {
            0.0
        };
        let run = length - start_trim - end_trim;
        if run <= 0.0 {
            continue;
        }
        let from = path[i];
        let start = [
            from[0] + direction[0] * start_trim,
            from[1] + direction[1] * start_trim,
            0.0,
        ];
        out.push((start, *direction, run));
    }
    out
}

/// The run of a ramp's path: the length its flights cover, less the corners.
#[must_use]
pub fn run(path: &[Point], width: f64) -> f64 {
    pieces_of(path, width).iter().map(|(_, _, run)| run).sum()
}

/// The slope a ramp makes, worked out from its rise and its run: a ratio. `None` for no run.
#[must_use]
pub fn slope(values: &Values, path: &[Point]) -> Option<f64> {
    let rise = number(values, "rise")?;
    let width = number(values, "width")?;
    let run = run(path, width);
    (run > 0.0).then(|| rise / run)
}

/// The rise a slope gives over a path's run, for typing a slope in place of a rise.
#[must_use]
pub fn rise_for_slope(slope: f64, values: &Values, path: &[Point]) -> Option<f64> {
    let width = number(values, "width")?;
    Some(slope * run(path, width))
}

/// The flights and landings of a ramp with these values along its path. Each flight takes its share
/// of the rise, in proportion to its run, so the flights meet level at the landings. `None` when a
/// setting is missing or the path has no run.
#[must_use]
pub fn flights_of(values: &Values, path: &[Point]) -> Option<Result<Vec<Body>, KernelError>> {
    let width = number(values, "width")?;
    let thickness = number(values, "thickness")?;
    let rise = number(values, "rise")?;
    let pieces = pieces_of(path, width);
    let total: f64 = pieces.iter().map(|(_, _, run)| run).sum();
    if total <= 0.0 {
        return None;
    }
    let mut height = path.first().map_or(0.0, |p| p[2]);
    let mut bodies = Vec::new();
    for (start, direction, run) in pieces {
        let share = rise * run / total;
        let start = [start[0], start[1], height];
        match ramps::flight(start, direction, run, share, width, thickness) {
            Ok(body) => bodies.push(body),
            Err(error) => return Some(Err(error)),
        }
        height += share;
    }
    Some(Ok(bodies))
}

/// The height where the flight after the first corner begins: the rise of the flights before it.
#[must_use]
pub fn height_after_first(values: &Values, path: &[Point]) -> Option<f64> {
    let width = number(values, "width")?;
    let rise = number(values, "rise")?;
    let pieces = pieces_of(path, width);
    let total: f64 = pieces.iter().map(|(_, _, run)| run).sum();
    let first = pieces.first()?.2;
    (total > 0.0).then(|| rise * first / total)
}

/// The level landing at the corner between two flights: a flat slab of the width across the corner,
/// with its top at `height`. Built from the two flights' ends, so it fills the gap exactly.
pub fn landing(
    width: f64,
    thickness: f64,
    corner: Point,
    before: Point,
    after: Point,
    height: f64,
) -> Result<Body, KernelError> {
    let trim = trim_at(width, before, after);
    let back = [corner[0] - before[0] * trim, corner[1] - before[1] * trim];
    let fwd = [corner[0] + after[0] * trim, corner[1] + after[1] * trim];
    let half = width / 2.0;
    let across = [-before[1], before[0]];
    let quad = [
        [
            back[0] + across[0] * half,
            back[1] + across[1] * half,
            height,
        ],
        [
            back[0] - across[0] * half,
            back[1] - across[1] * half,
            height,
        ],
        [fwd[0] - across[0] * half, fwd[1] - across[1] * half, height],
        [fwd[0] + across[0] * half, fwd[1] + across[1] * half, height],
    ];
    let curve = Curve::polyline(quad.to_vec(), true)?;
    Body::extruded(&[curve], [0.0, 0.0, -1.0], thickness, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(length: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]
    }

    fn total_m3(bodies: &[Body]) -> f64 {
        bodies
            .iter()
            .map(|b| b.volume().expect("a volume"))
            .sum::<f64>()
            / 1e9
    }

    #[test]
    fn a_straight_ramp_of_1200_by_150_rising_3000_over_50000_has_the_hand_worked_volume() {
        let values = new_values(1200.0, 150.0, 3000.0);
        let bodies = flights_of(&values, &straight(50000.0))
            .expect("the values are there")
            .expect("the flight builds");
        assert!((total_m3(&bodies) - 9.016186).abs() < 1e-4);
    }

    #[test]
    fn the_slope_is_worked_out_from_the_rise_and_the_run() {
        let values = new_values(1200.0, 150.0, 3000.0);
        assert!((slope(&values, &straight(50000.0)).unwrap() - 0.06).abs() < 1e-9);
        assert!((rise_for_slope(0.06, &values, &straight(50000.0)).unwrap() - 3000.0).abs() < 1e-9);
    }

    #[test]
    fn a_right_angle_corner_takes_half_the_width_from_each_piece() {
        // 10000 then 8000 with a right angle, width 1200: runs 9400 and 7400, 16800 in all.
        let path = vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0], [10000.0, 8000.0, 0.0]];
        assert!((run(&path, 1200.0) - 16800.0).abs() < 1e-6);
        // The first flight takes 900 x 9400 / 16800 = 503.57 mm of the rise.
        let values = new_values(1200.0, 150.0, 900.0);
        let first = height_after_first(&values, &path).unwrap();
        assert!((first - 503.5714).abs() < 1e-3, "{first}");
    }

    #[test]
    fn the_landing_at_a_right_angle_is_1200_square_at_the_corner_height() {
        let before = [1.0, 0.0, 0.0];
        let after = [0.0, 1.0, 0.0];
        let body = landing(1200.0, 150.0, [10000.0, 0.0, 0.0], before, after, 503.5714).unwrap();
        let (lo, hi) = body.bounds().unwrap();
        assert!((hi[2] - 503.5714).abs() < 1e-3, "top {}", hi[2]);
        assert!(((hi[0] - lo[0]) - 1200.0).abs() < 1e-3 || ((hi[1] - lo[1]) - 1200.0).abs() < 1e-3);
    }

    #[test]
    fn a_path_with_no_run_or_a_missing_setting_builds_nothing() {
        let values = new_values(1200.0, 150.0, 3000.0);
        assert!(flights_of(&values, &[[0.0; 3]]).is_none());
        let mut missing = new_values(1200.0, 150.0, 3000.0);
        missing.remove("width");
        assert!(flights_of(&missing, &straight(50000.0)).is_none());
    }
}
