//! The arithmetic of a ramp, in millimetres: the length a rise needs at a slope, the slope a rise
//! and a length give, the steepest slope a ramp may have, and the volume of a sloped slab. A ramp
//! has no steps, so its length follows from its rise and its slope: rise over slope.

use curva_kernel::{Body, Curve, KernelError, Point};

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

/// One straight flight as a solid: a slab that starts at `start` on the floor, runs `length` along the
/// horizontal unit `direction`, and rises `rise` at its far end. Its ends are cut vertically, and its
/// thickness is taken across the slope, so the vertical thickness is `thickness` over the cosine of
/// the slope. It is `width` wide, across the direction. All in the points' own unit.
pub fn flight(
    start: Point,
    direction: Point,
    length: f64,
    rise: f64,
    width: f64,
    thickness: f64,
) -> Result<Body, KernelError> {
    let slope_length = length.hypot(rise);
    let vertical = thickness * slope_length / length;
    let along = |s: Point, dz: f64| [s[0], s[1], s[2] + dz];
    let far = [
        start[0] + direction[0] * length,
        start[1] + direction[1] * length,
        start[2] + rise,
    ];
    let profile = [
        along(start, 0.0),
        far,
        along(far, -vertical),
        along(start, -vertical),
    ];
    let across = [-direction[1], direction[0], 0.0];
    let curve = Curve::polyline(profile.to_vec(), true)?;
    Body::extruded(&[curve], across, width, true)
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
    #[test]
    fn a_flight_of_1200_by_150_over_fifty_metres_has_the_sloped_volume() {
        let body = flight([0.0; 3], [1.0, 0.0, 0.0], 50000.0, 3000.0, 1200.0, 150.0).unwrap();
        let m3 = body.volume().unwrap() / 1e9;
        assert!((m3 - 9.016186).abs() < 1e-4, "{m3}");
    }

    #[test]
    fn a_flight_runs_from_the_floor_at_its_start_to_its_rise_at_its_far_end() {
        let body = flight([0.0; 3], [1.0, 0.0, 0.0], 50000.0, 3000.0, 1200.0, 150.0).unwrap();
        let (lo, hi) = body.bounds().unwrap();
        assert!(
            lo[0].abs() < 1e-6 && (hi[0] - 50000.0).abs() < 1e-6,
            "{lo:?} {hi:?}"
        );
        assert!((hi[2] - 3000.0).abs() < 1e-6, "top {}", hi[2]);
        let vertical = 150.0 * 50000f64.hypot(3000.0) / 50000.0;
        assert!((lo[2] + vertical).abs() < 1e-6, "bottom {}", lo[2]);
    }

    fn a_sloped_slab_of_1200_by_150_over_fifty_metres_rising_three_metres() {
        // The slope length is sqrt(50000^2 + 3000^2) = 50089.92 mm, so the volume is
        // 1200 x 150 x 50089.92 = 9.016186e9 mm3, which is 9.016186 m3.
        let v = sloped_volume(1200.0, 150.0, 50000.0, 3000.0) / 1e9;
        assert!((v - 9.016186).abs() < 1e-5, "{v}");
    }
}
