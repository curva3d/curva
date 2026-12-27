//! The fit of an opening along its wall: how far its distance moves so that it stays whole inside
//! the straight run of wall it stands on. Lengths are in the units of the path, and `unit_mm` is
//! millimetres to a unit of it.

use crate::opo::OpoObject;
use curva_kernel::Point;

fn metres_of(values: &serde_json::Map<String, serde_json::Value>, names: &[&str]) -> Option<f64> {
    names.iter().find_map(|name| values.get(*name)?.as_f64())
}

impl OpoObject {
    /// The wall's total thickness in the model's unit: its layers' thicknesses, else its own
    /// `thickness`, else none. Both are kept in metres, so `per_metre` is how many model units
    /// make a metre.
    #[must_use]
    pub fn thickness(&self, per_metre: f64) -> f64 {
        let layers = self
            .values
            .get("layers")
            .and_then(serde_json::Value::as_array)
            .filter(|layers| !layers.is_empty())
            .map(|layers| {
                layers
                    .iter()
                    .filter_map(|layer| layer.get("thickness").and_then(serde_json::Value::as_f64))
                    .sum::<f64>()
            });
        let metres = layers
            .or_else(|| {
                self.values
                    .get("thickness")
                    .and_then(serde_json::Value::as_f64)
            })
            .unwrap_or(0.0);
        metres * per_metre
    }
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
