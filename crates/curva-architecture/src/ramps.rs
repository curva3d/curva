//! The arithmetic of a ramp, in millimetres: the length a rise needs at a slope, the slope a rise
//! and a length give, the steepest slope a ramp may have, and the volume of a sloped slab. A ramp
//! has no steps, so its length follows from its rise and its slope: rise over slope.

/// The slope a ramp starts at, as a ratio: 6 percent.
pub const DEFAULT_SLOPE: f64 = 0.06;

/// The steepest slope a ramp may have, as a ratio: 12 percent.
pub const MAX_SLOPE: f64 = 0.12;

/// The horizontal length a rise needs at a slope.
#[must_use]
pub fn length_for(rise: f64, slope: f64) -> f64 {
    rise / slope
}

/// The slope a rise makes over a horizontal length, or `None` when the length is not positive.
#[must_use]
pub fn slope_for(rise: f64, length: f64) -> Option<f64> {
    (length > 0.0).then(|| rise / length)
}

/// Whether a ramp of this slope is within the steepest allowed.
#[must_use]
pub fn within_slope(slope: f64) -> bool {
    slope <= MAX_SLOPE
}

/// The shortest horizontal length that a rise can have within the steepest slope allowed.
#[must_use]
pub fn shortest_length(rise: f64) -> f64 {
    length_for(rise, MAX_SLOPE)
}

/// The volume of a sloped slab of this width, thickness and horizontal length, rising by `rise`:
/// its length along the slope times its width and thickness, with the thickness taken across
/// the slope.
#[must_use]
pub fn sloped_volume(width: f64, thickness: f64, length: f64, rise: f64) -> f64 {
    width * thickness * length.hypot(rise)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_metres_at_six_percent_needs_fifty_metres() {
        assert!((length_for(3000.0, DEFAULT_SLOPE) - 50000.0).abs() < 1e-9);
    }

    #[test]
    fn the_slope_a_rise_makes_over_its_length() {
        assert!((slope_for(3000.0, 50000.0).unwrap() - 0.06).abs() < 1e-12);
        assert_eq!(slope_for(3000.0, 0.0), None);
    }

    #[test]
    fn three_metres_at_twelve_percent_is_at_least_twenty_five_metres() {
        assert!((shortest_length(3000.0) - 25000.0).abs() < 1e-9);
        assert!(within_slope(0.12));
        assert!(!within_slope(0.13));
    }

    #[test]
    fn a_sloped_slab_of_1200_by_150_over_fifty_metres_rising_three_metres() {
        // The slope length is sqrt(50000^2 + 3000^2) = 50089.92 mm, so the volume is
        // 1200 x 150 x 50089.92 = 9.016186e9 mm3, which is 9.016186 m3.
        let v = sloped_volume(1200.0, 150.0, 50000.0, 3000.0) / 1e9;
        assert!((v - 9.016186).abs() < 1e-5, "{v}");
    }
}
