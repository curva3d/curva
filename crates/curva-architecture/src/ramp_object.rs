//! A ramp as an object. Its plan path and its rise are stored; the run is the path's length and the
//! slope is worked out from them. Typing a slope changes the rise. Each straight piece of the path
//! is a flight that takes its share of the rise; the corners are level landings with no run. The
//! type is `curva-ramp`, so it cannot be taken for a library type, and an older Curva that does not
//! know it still opens the file. Lengths are in millimetres.

use curva_kernel::{Body, KernelError, Point};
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

/// The run of a ramp's path: the length of its plan pieces. The corners add no run.
#[must_use]
pub fn run(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum()
}

/// The slope a ramp makes, worked out from its rise and its run: a ratio. `None` for no run.
#[must_use]
pub fn slope(values: &Values, path: &[Point]) -> Option<f64> {
    let rise = number(values, "rise")?;
    let run = run(path);
    (run > 0.0).then(|| rise / run)
}

/// The rise a slope gives over a path's run, for typing a slope in place of a rise.
#[must_use]
pub fn rise_for_slope(slope: f64, path: &[Point]) -> f64 {
    slope * run(path)
}

/// The flights of a ramp with these values along its path, one for each piece. Each takes its
/// share of the rise, in proportion to its length, so the flights meet level at the landings.
/// `None` when a setting is missing or the path has no run.
#[must_use]
pub fn flights_of(values: &Values, path: &[Point]) -> Option<Result<Vec<Body>, KernelError>> {
    let width = number(values, "width")?;
    let thickness = number(values, "thickness")?;
    let rise = number(values, "rise")?;
    let total = run(path);
    if total <= 0.0 {
        return None;
    }
    let mut height = path.first().map_or(0.0, |p| p[2]);
    let mut flights = Vec::new();
    for pair in path.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let length = (to[0] - from[0]).hypot(to[1] - from[1]);
        if length <= 0.0 {
            continue;
        }
        let share = rise * length / total;
        let direction = [(to[0] - from[0]) / length, (to[1] - from[1]) / length, 0.0];
        let start = [from[0], from[1], height];
        match ramps::flight(start, direction, length, share, width, thickness) {
            Ok(body) => flights.push(body),
            Err(error) => return Some(Err(error)),
        }
        height += share;
    }
    Some(Ok(flights))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(length: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]
    }

    fn total_m3(flights: &[Body]) -> f64 {
        flights
            .iter()
            .map(|b| b.volume().expect("a volume"))
            .sum::<f64>()
            / 1e9
    }

    #[test]
    fn a_straight_ramp_of_1200_by_150_rising_3000_over_50000_has_the_hand_worked_volume() {
        let values = new_values(1200.0, 150.0, 3000.0);
        let flights = flights_of(&values, &straight(50000.0))
            .expect("the values are there")
            .expect("the flight builds");
        assert!((total_m3(&flights) - 9.016186).abs() < 1e-4);
    }

    #[test]
    fn the_slope_is_worked_out_from_the_rise_and_the_run() {
        let values = new_values(1200.0, 150.0, 3000.0);
        assert!((slope(&values, &straight(50000.0)).unwrap() - 0.06).abs() < 1e-12);
        assert!((rise_for_slope(0.06, &straight(50000.0)) - 3000.0).abs() < 1e-9);
    }

    #[test]
    fn a_landing_at_a_corner_adds_no_run() {
        // Two 25000 mm flights with a level landing between them: the run is 50000, not more.
        let path = vec![
            [0.0, 0.0, 0.0],
            [25000.0, 0.0, 0.0],
            [25000.0, 25000.0, 0.0],
        ];
        assert!((run(&path) - 50000.0).abs() < 1e-9);
        let values = new_values(1200.0, 150.0, 3000.0);
        let flights = flights_of(&values, &path).unwrap().unwrap();
        assert_eq!(flights.len(), 2);
        // Each flight rises 1500 over 25000, so the top of the second meets the first at 1500.
        let (_, hi) = flights[1].bounds().unwrap();
        assert!((hi[2] - 3000.0).abs() < 1e-6, "{}", hi[2]);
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
