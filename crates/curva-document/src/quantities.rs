//! Quantities that Properties and the schedules both show, worked out in one place so that a number
//! reads the same in both.

use curva_kernel::Point;

/// A wall's length in metres, and its gross and net areas in square metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallFigures {
    /// The length of its path, in metres.
    pub length_m: f64,
    /// Its length times its height, in square metres.
    pub gross_m2: f64,
    /// Its gross area less the openings in it, in square metres, never below zero.
    pub net_m2: f64,
}

/// The length of a path in the document's units: the sum of its segments.
#[must_use]
pub fn path_length_units(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum()
}

/// A wall's length, gross area and net area. `height_m` is the wall's height in metres,
/// `openings_m2` the area of the openings in it, and `millimetres` the document's unit in
/// millimetres.
#[must_use]
pub fn wall_figures(
    path: &[Point],
    height_m: f64,
    millimetres: f64,
    openings_m2: f64,
) -> WallFigures {
    let length_m = crate::spaces::metres(path_length_units(path), millimetres);
    let gross_m2 = length_m * height_m;
    WallFigures {
        length_m,
        gross_m2,
        net_m2: (gross_m2 - openings_m2).max(0.0),
    }
}

/// The area of a roof's sloped surface in square metres, from its plan area and its slope in
/// degrees. `None` when the slope is not a usable angle.
#[must_use]
pub fn sloped_area_m2(plan_m2: f64, slope_degrees: f64) -> Option<f64> {
    (slope_degrees > 0.0 && slope_degrees < 90.0)
        .then(|| plan_m2 / slope_degrees.to_radians().cos())
}

/// A straight member's volume in cubic metres: its profile's area times its length. The profile
/// and its sizes are read from the member's own values, in metres. Returns `None` when the member
/// has no width or depth.
#[must_use]
pub fn member_volume_m3(
    values: &serde_json::Map<String, serde_json::Value>,
    path: &[Point],
    millimetres: f64,
) -> Option<f64> {
    let length_m = crate::spaces::metres(path_length_units(path), millimetres);
    Some(profile_area_m2(values)? * length_m)
}

/// The area of a member's profile in square metres, from its values: a rectangle, a circle, an
/// I section, a rectangular or a circular hollow. Circles are exact; the others are the areas
/// their outlines enclose. `None` when the width or depth is missing.
#[must_use]
pub fn profile_area_m2(values: &serde_json::Map<String, serde_json::Value>) -> Option<f64> {
    let number = |key: &str| values.get(key).and_then(serde_json::Value::as_f64);
    let (w, d) = (number("width")?, number("depth")?);
    let profile = values
        .get("profile_kind")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("rectangle");
    let web = number("web_thickness").unwrap_or(0.0);
    let flange = number("flange_thickness").unwrap_or(0.0);
    let wall = number("wall_thickness").unwrap_or(0.0);
    let area = match profile {
        "circle" => std::f64::consts::PI * (w / 2.0) * (w / 2.0),
        "circ_hollow" => {
            let inner = (w - 2.0 * wall).max(0.0) / 2.0;
            std::f64::consts::PI * ((w / 2.0).powi(2) - inner * inner)
        }
        "rect_hollow" => w * d - (w - 2.0 * wall).max(0.0) * (d - 2.0 * wall).max(0.0),
        "i_section" => 2.0 * w * flange + (d - 2.0 * flange).max(0.0) * web,
        _ => w * d,
    };
    Some(area)
}

#[cfg(test)]
mod tests {
    use super::{sloped_area_m2, wall_figures};

    #[test]
    fn a_metre_wall_of_four_metres_three_high_with_two_square_metres_of_openings() {
        let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let figures = wall_figures(&path, 3.0, 1.0, 2.0);
        assert!((figures.length_m - 4.0).abs() < 1e-9);
        assert!((figures.gross_m2 - 12.0).abs() < 1e-9);
        assert!((figures.net_m2 - 10.0).abs() < 1e-9);
    }

    #[test]
    fn a_roof_is_larger_than_its_plan_by_one_over_the_cosine_of_its_slope() {
        let sloped = sloped_area_m2(10.0, 60.0).expect("a usable slope");
        assert!((sloped - 20.0).abs() < 1e-9, "{sloped}");
        assert_eq!(
            sloped_area_m2(10.0, 0.0),
            None,
            "a flat slope has no sloped area"
        );
    }
}

#[cfg(test)]
mod member_tests {
    use super::{member_volume_m3, profile_area_m2};
    use serde_json::{Map, Value, json};

    fn member(profile: &str, width: f64, depth: f64) -> Map<String, Value> {
        let mut values = Map::new();
        values.insert("profile_kind".into(), json!(profile));
        values.insert("width".into(), json!(width));
        values.insert("depth".into(), json!(depth));
        values
    }

    #[test]
    fn a_rectangular_member_is_its_profile_times_its_length() {
        // 0.3 m by 0.2 m, three metres long: 0.18 m3.
        let path = [[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]];
        let values = member("rectangle", 0.3, 0.2);
        let volume = member_volume_m3(&values, &path, 1.0).expect("a volume");
        assert!((volume - 0.18).abs() < 1e-9, "got {volume}");
    }

    #[test]
    fn a_metre_model_reads_its_lengths_in_metres() {
        let path = [[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]];
        let values = member("rectangle", 0.3, 0.2);
        let volume = member_volume_m3(&values, &path, 1000.0).expect("a volume");
        assert!((volume - 0.18).abs() < 1e-9, "got {volume}");
    }

    #[test]
    fn a_circle_is_exact() {
        // 0.2 m across: pi times 0.1 squared.
        let area = profile_area_m2(&member("circle", 0.2, 0.2)).expect("an area");
        assert!((area - std::f64::consts::PI * 0.01).abs() < 1e-12);
    }

    #[test]
    fn an_i_section_is_its_two_flanges_and_its_web() {
        // 200 by 300 mm, flanges 20 mm, web 10 mm: 2*0.2*0.02 + 0.26*0.01 = 0.0066 m2.
        let mut values = member("i_section", 0.2, 0.3);
        values.insert("flange_thickness".into(), json!(0.02));
        values.insert("web_thickness".into(), json!(0.01));
        let area = profile_area_m2(&values).expect("an area");
        assert!((area - 0.0066).abs() < 1e-12, "got {area}");
    }

    #[test]
    fn a_hollow_rectangle_is_its_outside_less_its_inside() {
        // 100 by 60 mm with 5 mm walls: 0.006 - 0.09*0.05 = 0.0015 m2.
        let mut values = member("rect_hollow", 0.1, 0.06);
        values.insert("wall_thickness".into(), json!(0.005));
        let area = profile_area_m2(&values).expect("an area");
        assert!((area - 0.0015).abs() < 1e-12, "got {area}");
    }

    #[test]
    fn a_member_with_no_size_has_no_volume() {
        let path = [[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]];
        assert_eq!(member_volume_m3(&Map::new(), &path, 1.0), None);
    }
}
