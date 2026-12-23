//! Where the sun is, for the Sunlit look and for shadows (spec `live-plans.md` §11): a compass
//! and a height, as the style sets them, turned by the document's north angle.

use curva_kernel::Point;

/// The direction the light travels for a sun at `compass` degrees clockwise from north (north is +y,
/// east +x) and `height` degrees above the horizon. Its z is negative for any sun above the horizon.
#[must_use]
pub fn sun_travel(compass: f64, height: f64) -> Point {
    let (c, h) = (compass.to_radians(), height.to_radians());
    [-h.cos() * c.sin(), -h.cos() * c.cos(), -h.sin()]
}

/// The direction the light comes from, for a sun at `compass` degrees clockwise from the model's
/// north, which is itself turned `north` degrees clockwise from +y. The light is the reverse of
/// [`sun_travel`], which is how the renderer sets its sun.
#[must_use]
pub fn sun_from(compass: f64, height: f64, north: f64) -> Point {
    let travel = sun_travel(compass + north, height);
    [-travel[0], -travel[1], -travel[2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::style::ViewStyle;

    #[test]
    fn the_sun_travels_away_from_where_it_is() {
        let overhead = sun_travel(0.0, 90.0);
        assert!(overhead[0].abs() < 1e-9 && overhead[1].abs() < 1e-9);
        assert!((overhead[2] + 1.0).abs() < 1e-9);
        let east = sun_travel(90.0, 45.0);
        assert!(east[0] < 0.0 && east[2] < 0.0, "{east:?}");
        let north = sun_travel(0.0, 45.0);
        assert!(north[1] < 0.0 && north[2] < 0.0, "{north:?}");
        for travel in [overhead, east, north] {
            let length = (travel[0].powi(2) + travel[1].powi(2) + travel[2].powi(2)).sqrt();
            assert!((length - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn the_default_sun_is_the_south_west_sun_the_renderer_used_to_fix() {
        let style = ViewStyle::shaded();
        let from = sun_from(
            f64::from(style.sun.compass),
            f64::from(style.sun.height),
            0.0,
        );
        // The renderer's old fixed sun: south-west, 40 degrees up.
        for (got, old) in from.iter().zip([-0.54, -0.54, 0.64]) {
            assert!((got - old).abs() < 0.005, "{from:?}");
        }
    }

    #[test]
    fn the_north_angle_turns_the_sun_with_north() {
        let turned = sun_from(0.0, 45.0, 90.0);
        let by_compass = sun_from(90.0, 45.0, 0.0);
        for (a, b) in turned.iter().zip(by_compass) {
            assert!((a - b).abs() < 1e-9, "{turned:?} {by_compass:?}");
        }
    }
}
