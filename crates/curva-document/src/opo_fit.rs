//! The fit of an opening along its wall: how far its distance moves so that it stays whole inside
//! the straight run of wall it stands on. Lengths are in the units of the path, and `unit_mm` is
//! millimetres to a unit of it.

use crate::opo::OpoObject;
use curva_kernel::Point;

fn metres_of(values: &serde_json::Map<String, serde_json::Value>, names: &[&str]) -> Option<f64> {
    names.iter().find_map(|name| values.get(*name)?.as_f64())
}

/// An opening's width along its wall, in the units of `unit_mm` millimetres to a unit.
fn width_units(opening: &OpoObject, unit_mm: f64) -> Option<f64> {
    metres_of(&opening.values, &["nominal_width", "width"]).map(|m| m * 1000.0 / unit_mm)
}

/// The distance along its wall that keeps an opening whole inside the straight run it stands on: its
/// centre held at least half its width from each end of that run, so at a corner it slides away from
/// the corner, on its own run. `distance` is kept when the opening is wider than its run, or has no
/// width of its own. Lengths are in the units of `path`, and `unit_mm` is millimetres to a unit of it.
pub fn fitted_distance(path: &[Point], opening: &OpoObject, unit_mm: f64, distance: f64) -> f64 {
    let Some(width) = width_units(opening, unit_mm) else {
        return distance;
    };
    let half = width / 2.0;
    let Some((start, end)) = run_at(path, distance) else {
        return distance;
    };
    if 2.0 * half > end - start {
        return distance;
    }
    distance.clamp(start + half, end - half)
}

/// The start and end, along the path, of the straight run `distance` falls on: the run that
/// `point_along` places it on.
fn run_at(path: &[Point], distance: f64) -> Option<(f64, f64)> {
    let mut runs: Vec<(f64, f64)> = Vec::new();
    let mut start = 0.0;
    for pair in path.windows(2) {
        let d: Point = std::array::from_fn(|k| pair[1][k] - pair[0][k]);
        let length = curva_kernel::dot(d, d).sqrt();
        if length > f64::EPSILON {
            runs.push((start, start + length));
            start += length;
        }
    }
    let last = runs.len().checked_sub(1)?;
    runs.iter()
        .enumerate()
        .find(|(i, (_, end))| distance <= *end || *i == last)
        .map(|(_, run)| *run)
}

/// The distance along its wall that keeps an opening whole inside its run once its width has
/// changed, or `None` when the new width is wider than the run it stands on, so it cannot fit at
/// all. The same rule as [`fitted_distance`], but refusing rather than keeping a distance that
/// would overhang. `distance` is kept when the opening has no width of its own.
pub fn slide_for_width(
    path: &[Point],
    opening: &OpoObject,
    unit_mm: f64,
    distance: f64,
) -> Option<f64> {
    let Some(width) = width_units(opening, unit_mm) else {
        return Some(distance);
    };
    let half = width / 2.0;
    let Some((start, end)) = run_at(path, distance) else {
        return Some(distance);
    };
    if 2.0 * half > end - start {
        return None;
    }
    Some(distance.clamp(start + half, end - half))
}

#[cfg(test)]
mod slide_tests {
    use super::*;

    fn door(metres: f64) -> OpoObject {
        let mut opo = OpoObject::new("door-single-swing");
        opo.values
            .insert("nominal_width".to_owned(), serde_json::json!(metres));
        opo
    }

    #[test]
    fn a_wider_door_slides_just_far_enough_to_stay_whole_in_its_run() {
        // A 5000 mm wall, a 1200 mm door at 500 from its start: its centre must be 600 from each end.
        let path = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        assert_eq!(slide_for_width(&path, &door(1.2), 1.0, 500.0), Some(600.0));
    }

    #[test]
    fn a_width_that_does_not_fit_the_run_is_refused() {
        let path = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        assert_eq!(slide_for_width(&path, &door(6.0), 1.0, 2500.0), None);
    }

    #[test]
    fn in_a_metre_model_the_same_slide_holds() {
        // A 5 m wall in a metre model (1000 mm to the unit): a 1.2 m door at 0.5 m slides to 0.6 m.
        let path = [[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]];
        let slid = slide_for_width(&path, &door(1.2), 1000.0, 0.5).expect("it fits");
        assert!((slid - 0.6).abs() < 1e-9);
    }
}
