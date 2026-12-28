//! The quantities of columns and beams: a straight member's volume, from its section's area and
//! its path's length. Shown by Properties and the schedules alike.

use curva_kernel::Point;

/// The length of a path in the document's units: the sum of its segments.
pub fn path_length_units(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            (b[0] - a[0], b[1] - a[1], b[2] - a[2])
        })
        .map(|(dx, dy, dz)| (dx * dx + dy * dy + dz * dz).sqrt())
        .sum()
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
    let length_m = path_length_units(path) * (millimetres / 1000.0);
    Some(profile_area_m2(values)? * length_m)
}

/// A member's volume in cubic metres from its built solid: the solid the viewport and the IFC
/// write, so an extended or cut end counts as it is drawn. `millimetres` is the model's unit in
/// millimetres. `None` when the member has no built solid yet.
#[must_use]
pub fn built_volume_m3(doc: &crate::Document, id: u64, millimetres: f64) -> Option<f64> {
    let opo = doc.opo_object(id)?;
    let copy = doc
        .state()
        .blocks
        .iter()
        .find(|d| Some(d.id) == opo.built)?;
    let model: f64 = copy
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            crate::Shape::Body(body) => body.volume().ok(),
            _ => None,
        })
        .sum();
    Some(model * (millimetres / 1000.0).powi(3))
}

/// A member's volume in cubic metres when its profile is one the designer drew: the profile's area
/// in square millimetres, times its path's length. `millimetres` is the model's unit in millimetres.
#[must_use]
pub fn own_member_volume_m3(profile: &crate::OwnProfile, path: &[Point], millimetres: f64) -> f64 {
    let area_m2 = profile.area_mm2() / 1.0e6;
    area_m2 * path_length_units(path) * (millimetres / 1000.0)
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
        // 200 by 300 mm, flanges 20 mm, web 10 mm: 2*0.2*0.02 + 0.26*0.01 = 0.008 + 0.0026 = 0.0106 m2.
        let mut values = member("i_section", 0.2, 0.3);
        values.insert("flange_thickness".into(), json!(0.02));
        values.insert("web_thickness".into(), json!(0.01));
        let area = profile_area_m2(&values).expect("an area");
        assert!((area - 0.0106).abs() < 1e-12, "got {area}");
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

    #[test]
    fn a_sloped_member_is_as_long_as_it_is_not_as_long_as_its_plan() {
        // Three metres across the plan and four up: five metres long. A 0.3 by 0.2 m section gives
        // 0.06 m2 times 5 m = 0.3 m3; the plan length would give 0.18 m3.
        let path = [[0.0, 0.0, 0.0], [3000.0, 0.0, 4000.0]];
        let values = member("rectangle", 0.3, 0.2);
        let volume = member_volume_m3(&values, &path, 1.0).expect("a volume");
        assert!((volume - 0.3).abs() < 1e-9, "got {volume}");
    }
}

#[cfg(test)]
mod own_profile_quantity_tests {
    use super::own_member_volume_m3;
    use crate::OwnProfile;

    /// The L of the worked example: 27 500 mm² (300 × 50 + 250 × 50), over a 3 000 mm column,
    /// is 0.0825 m³ in a millimetre model and the same in a metre model (where the path is 3 m).
    fn l_profile() -> OwnProfile {
        OwnProfile {
            id: 1,
            name: "L".to_owned(),
            outline: crate::ProfileCurve::from_points(
                &[
                    [0.0, 0.0],
                    [300.0, 0.0],
                    [300.0, 50.0],
                    [50.0, 50.0],
                    [50.0, 300.0],
                    [0.0, 300.0],
                ],
                true,
            )
            .expect("an L is a polyline"),
            holes: Vec::new(),
            base: [150.0, 150.0],
        }
    }

    #[test]
    fn an_l_column_in_millimetres_is_its_area_times_its_height() {
        assert!((l_profile().area_mm2() - 27_500.0).abs() < 1e-6);
        let path = [[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]];
        assert!((own_member_volume_m3(&l_profile(), &path, 1.0) - 0.0825).abs() < 1e-9);
    }

    #[test]
    fn the_same_column_in_a_metre_model_is_the_same_volume() {
        let path = [[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]];
        assert!((own_member_volume_m3(&l_profile(), &path, 1000.0) - 0.0825).abs() < 1e-9);
    }
}
