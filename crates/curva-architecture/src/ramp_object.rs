//! A ramp as an object: its type name, its settings and the flight built from them. The type is
//! `curva-ramp`, so it cannot be taken for a library type, and an older Curva that does not know it
//! still opens the file. Lengths are in millimetres.

use curva_kernel::{Body, KernelError, Point};
use serde_json::{Map, Value, json};

use crate::ramps;

/// The type name of a ramp object. Not a library type: an OPO ramp can take this name later.
pub const RAMP_TYPE: &str = "curva-ramp";

/// A ramp's own settings, as an object's values.
pub type Values = Map<String, Value>;

/// The settings of a new ramp: the width, the thickness, the rise and the slope it starts at.
#[must_use]
pub fn new_values(width: f64, thickness: f64, rise: f64, slope: f64) -> Values {
    let mut values = Map::new();
    values.insert("width".to_owned(), json!(width));
    values.insert("thickness".to_owned(), json!(thickness));
    values.insert("rise".to_owned(), json!(rise));
    values.insert("slope".to_owned(), json!(slope));
    values
}

/// A number from a ramp's values, or `None` when it is not there.
#[must_use]
pub fn number(values: &Values, key: &str) -> Option<f64> {
    values.get(key)?.as_f64()
}

/// The flight of a ramp with these values, from `start` along the horizontal unit `direction`.
/// The length follows from the rise and the slope. `None` when a setting is missing or the slope
/// is not positive.
#[must_use]
pub fn flight_of(
    values: &Values,
    start: Point,
    direction: Point,
) -> Option<Result<Body, KernelError>> {
    let width = number(values, "width")?;
    let thickness = number(values, "thickness")?;
    let rise = number(values, "rise")?;
    let slope = number(values, "slope")?;
    if slope <= 0.0 {
        return None;
    }
    let length = ramps::length_for(rise, slope);
    Some(ramps::flight(
        start, direction, length, rise, width, thickness,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramp_of_1200_by_150_rising_3000_at_six_percent_has_the_hand_worked_volume() {
        let values = new_values(1200.0, 150.0, 3000.0, ramps::DEFAULT_SLOPE);
        let body = flight_of(&values, [0.0; 3], [1.0, 0.0, 0.0])
            .expect("the values are there")
            .expect("the flight builds");
        let m3 = body.volume().expect("a volume") / 1e9;
        assert!((m3 - 9.016186).abs() < 1e-4, "{m3}");
    }

    #[test]
    fn a_zero_slope_or_a_missing_setting_builds_no_flight() {
        let zero = new_values(1200.0, 150.0, 3000.0, 0.0);
        assert!(flight_of(&zero, [0.0; 3], [1.0, 0.0, 0.0]).is_none());
        let mut missing = new_values(1200.0, 150.0, 3000.0, 0.06);
        missing.remove("width");
        assert!(flight_of(&missing, [0.0; 3], [1.0, 0.0, 0.0]).is_none());
    }
}
