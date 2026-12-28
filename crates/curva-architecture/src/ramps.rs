//! One flight of a ramp as a solid, and the steepest a ramp may be.

use curva_kernel::{Body, Curve, KernelError, Point};

/// The steepest slope a ramp may have, as a ratio: 12 percent.
pub const MAX_SLOPE: f64 = 0.12;

/// One straight flight as a solid: a slab whose low end has its middle at `start`, runs `length` along the
/// horizontal unit `direction`, and rises `rise` at its far end. Its ends are cut vertically, and its
/// thickness is taken across the slope, so the vertical thickness is `thickness` over the cosine of
/// the slope. It is `width` wide, across the direction. All in the points' own unit.
///
/// # Errors
/// The kernel's reason when the solid cannot be made.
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
    let side = |p: Point| {
        let half = width / 2.0;
        [p[0] - across[0] * half, p[1] - across[1] * half, p[2]]
    };
    let curve = Curve::polyline(profile.map(side).to_vec(), true)?;
    Body::extruded(&[curve], across, width, true)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // Its middle is on the path: half the width to each side.
        assert!((lo[1] + 600.0).abs() < 1e-6 && (hi[1] - 600.0).abs() < 1e-6);
        let vertical = 150.0 * 50000f64.hypot(3000.0) / 50000.0;
        assert!((lo[2] + vertical).abs() < 1e-6, "bottom {}", lo[2]);
    }
}
