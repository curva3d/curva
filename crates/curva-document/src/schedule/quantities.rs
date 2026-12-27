//! The quantities a schedule shows for an object and for a material: an area, a volume, a wall's
//! net face, a slab's footprint net of its holes, a roof's plan and sloped areas, and the take-off of
//! materials summed over walls and slabs. Split out of `schedule.rs` for its size.

use super::*;

/// The area in square metres of a closed outline as a slab or roof stores it: in the document's
/// units, which are `per_unit` millimetres each. A metre model's outline is in metres, a millimetre
/// model's in millimetres, so the area is scaled by the unit squared.
pub(super) fn stored_area_m2(points: &[Point], per_unit: f64) -> f64 {
    let count = points.len();
    if count < 3 {
        return 0.0;
    }
    let twice: f64 = (0..count)
        .map(|at| {
            let (a, b) = (points[at], points[(at + 1) % count]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let metres_per_unit = per_unit / 1000.0;
    twice.abs() / 2.0 * metres_per_unit * metres_per_unit
}

/// The area of a closed outline in square metres. `per_unit` is the document's unit in millimetres.
pub(super) fn area_m2(points: &[Point], per_unit: f64) -> f64 {
    let count = points.len();
    if count < 3 {
        return 0.0;
    }
    let twice: f64 = (0..count)
        .map(|at| {
            let (a, b) = (points[at], points[(at + 1) % count]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let metres_per_unit = per_unit / 1000.0;
    twice.abs() / 2.0 * metres_per_unit * metres_per_unit
}

/// The thickness of a wall or slab in metres: the sum of its layers' thicknesses.
pub(super) fn layers_thickness_m(values: &Map<String, Value>) -> Option<f64> {
    let layers = values.get("layers")?.as_array()?;
    Some(
        layers
            .iter()
            .filter_map(|layer| layer.get("thickness").and_then(Value::as_f64))
            .sum(),
    )
}

/// The area in square metres of the openings a wall hosts that have both sizes given.
pub fn openings_m2(doc: &Document, wall: u64) -> f64 {
    doc.hosted_by(wall)
        .into_iter()
        .filter_map(|id| doc.opo_object(id))
        .filter_map(|opening| {
            let width = first_number(&opening.values, &["nominal_width", "width"])?;
            let height = first_number(&opening.values, &["nominal_height", "height"])?;
            Some(width * height)
        })
        .sum()
}

/// The take-off of the materials of the layers of the walls and slabs given by type, on `level` (every
/// level when empty): each material's area and volume, summed. A wall's area is its net face area, and
/// a slab's its footprint net of its holes. A layer's volume is that area times its thickness.
pub fn layer_takeoff(
    doc: &Document,
    types: &[&str],
    per_unit: f64,
    level: &str,
) -> Vec<(String, f64, f64)> {
    let mut totals: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for object in &doc.state().objects {
        let Shape::Opo(opo) = &object.shape else {
            continue;
        };
        if !types.contains(&opo.opo_type.as_str()) {
            continue;
        }
        let on = level_name(doc, opo.level.as_ref().map(|found| found.id));
        if !level.is_empty() && on != level {
            continue;
        }
        let Some(area) = face_area_m2(doc, object.id, opo, per_unit) else {
            continue;
        };
        let Some(layers) = opo.values.get("layers").and_then(Value::as_array) else {
            continue;
        };
        for layer in layers {
            let Some(thickness) = layer.get("thickness").and_then(Value::as_f64) else {
                continue;
            };
            let material = layer
                .get("material")
                .and_then(Value::as_str)
                .or_else(|| layer.get("name").and_then(Value::as_str))
                .filter(|name| !name.is_empty())
                .unwrap_or(NOT_SET)
                .to_owned();
            let total = totals.entry(material).or_insert((0.0, 0.0));
            total.0 += area;
            total.1 += area * thickness;
        }
    }
    totals
        .into_iter()
        .map(|(material, (area, volume))| (material, area, volume))
        .collect()
}

/// The walls and slabs whose materials a take-off lists.
pub(super) const MATERIAL_TYPES: [&str; 2] = ["IfcWall", "IfcSlab"];

/// The material of a layer that has neither a material nor a name: one row for all of them.
pub(super) const NOT_SET: &str = "Not set";

/// One take-off row's cells, in the fields' order: the material, its area and its volume.
pub(super) fn material_cells(
    fields: &[&Field],
    material: String,
    area: f64,
    volume: f64,
) -> Vec<String> {
    fields
        .iter()
        .map(|field| match field.key {
            "material" => material.clone(),
            "area" => format!("{area:.2}"),
            "volume" => format!("{volume:.2}"),
            _ => String::new(),
        })
        .collect()
}

/// The area in square metres one face of an object covers: a wall's net face, or a slab's footprint
/// net of its holes. A wall without its height or path, or a slab without its outline, has none.
pub(super) fn face_area_m2(doc: &Document, id: u64, opo: &OpoObject, per_unit: f64) -> Option<f64> {
    if opo.opo_type == "IfcWall" {
        let height = first_number(&opo.values, &["unconnected_height"])?;
        let path = opo.inputs.get(PATH)?;
        let figures = wall_figures(path, height, per_unit, openings_m2(doc, id));
        Some(figures.net_m2)
    } else {
        let outline = opo.inputs.get(BOUNDARY)?;
        Some((stored_area_m2(outline, per_unit) - hole_areas_m2(opo, per_unit)).max(0.0))
    }
}

/// The cells every row shares: its name, number, level and count. None for a column that is
/// specific to the kind.
pub(super) fn common_cell(
    object: &crate::Object,
    kind: &str,
    level: &str,
    key: &str,
) -> Option<String> {
    let number = || {
        object
            .user_text
            .get(NUMBER_KEY)
            .cloned()
            .unwrap_or_default()
    };
    match key {
        "name" if object.name.is_empty() => Some(kind.to_owned()),
        "name" => Some(object.name.clone()),
        "number" => Some(number()),
        "level" => Some(level.to_owned()),
        "count" => Some("1".to_owned()),
        _ => None,
    }
}

/// One cell of a roof's row: its type, slope and areas. The sloped area is the plan area over the
/// cosine of the slope, which is exact when every slope has the same angle, as a roof's do.
pub(super) fn roof_cell(opo: &OpoObject, key: &str, per_unit: f64) -> String {
    let plan = opo
        .inputs
        .get(BOUNDARY)
        .map(|outline| stored_area_m2(outline, per_unit) - hole_areas_m2(opo, per_unit));
    let slope = opo.values.get("slope").and_then(Value::as_f64);
    match key {
        "form" => form_word(
            opo.values
                .get("form")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        )
        .to_owned(),
        "slope" => slope.map_or_else(String::new, |degrees| format!("{degrees:.1}")),
        "plan_area" => plan.map_or_else(String::new, |m2| format!("{m2:.2}")),
        "sloped_area" => plan
            .and_then(|m2| sloped_m2(opo, m2))
            .map_or_else(String::new, |m2| format!("{m2:.2}")),
        _ => String::new(),
    }
}

/// The English word for a roof's form, as the roof command offers it.
pub(super) fn form_word(form: &str) -> &'static str {
    match form {
        "shed" => "Shed",
        "flat" => "Flat",
        "gable" => "Gable",
        "hip" => "Hip",
        "by_edge" => "By edge",
        _ => "",
    }
}

/// A roof's sloped area from its plan area. A single slope divides by the cosine of its angle; a
/// flat roof's fall is its rise per metre of run, so that cosine is 1 / sqrt(1 + fall squared).
fn sloped_m2(opo: &OpoObject, plan: f64) -> Option<f64> {
    if opo.values.get("form").and_then(Value::as_str) == Some("flat") {
        let fall = opo.values.get("fall").and_then(Value::as_f64)?;
        return Some(plan * (1.0 + fall * fall).sqrt());
    }
    let degrees = opo.values.get("slope").and_then(Value::as_f64)?;
    single_slope(opo).then(|| plan / degrees.to_radians().cos())
}

/// Whether a roof has one slope for all its faces. A roof set by ridge height, or by edge, has a
/// slope per face, so its sloped area is not given here: the cell is left empty rather than guessed.
pub(super) fn single_slope(opo: &OpoObject) -> bool {
    let form = opo
        .values
        .get("form")
        .and_then(Value::as_str)
        .unwrap_or_default();
    matches!(form, "shed" | "gable" | "hip")
        && opo.values.get("slope_mode").and_then(Value::as_str) != Some("height")
}

/// The area in square metres of the holes a slab has, each kept as an input named `hole ...`, in metres.
pub(super) fn hole_areas_m2(opo: &OpoObject, per_unit: f64) -> f64 {
    opo.inputs
        .iter()
        .filter(|(key, _)| key.starts_with("hole "))
        .map(|(_, ring)| stored_area_m2(ring, per_unit))
        .sum()
}

/// One cell of an opening's row: its value for a column. The wall and rooms it stands among come
/// from the document; a value it does not have is left blank, never guessed.
pub(super) fn opening_cell(doc: &Document, opo: &OpoObject, key: &str) -> String {
    match key {
        "width" => millimetres_of(&opo.values, &["nominal_width", "width"]),
        "height" => millimetres_of(&opo.values, &["nominal_height", "height"]),
        "sill" => millimetres_of(&opo.values, &["sill_height"]),
        "area" => match (
            first_number(&opo.values, &["nominal_width", "width"]),
            first_number(&opo.values, &["nominal_height", "height"]),
        ) {
            (Some(width), Some(height)) => format!("{:.2}", width * height),
            _ => String::new(),
        },
        "hinge" => opo
            .host
            .as_ref()
            .map_or_else(String::new, |host| side_word(host.hinge_flipped)),
        "swing" => opo
            .host
            .as_ref()
            .map_or_else(String::new, |host| side_word(host.swing_flipped)),
        "wall" => host_wall(doc, opo)
            .and_then(|(wall, _)| common_cell(wall, "Wall", "", "name"))
            .unwrap_or_default(),
        "wall_thickness" => host_wall(doc, opo)
            .and_then(|(_, wall)| layers_thickness_m(&wall.values))
            .map_or_else(String::new, |m| format!("{:.0}", m * 1000.0)),
        "room_left" => room_beside(doc, opo, 1.0),
        "type" => opening_kind(opo),
        "glazing" => glazing_m2(opo).map_or_else(String::new, |m2| format!("{m2:.2}")),
        "room_right" => room_beside(doc, opo, -1.0),
        _ => String::new(),
    }
}

/// The frame width a window takes when it has none of its own, in metres: the window library's.
const WINDOW_FRAME_DEFAULT_M: f64 = 0.07;

/// What an opening is, in words: a door by its type's name (`door-single-swing` reads "Single
/// swing"), a window by how its first panel opens. Blank when neither says.
fn opening_kind(opo: &OpoObject) -> String {
    if opo.opo_type.starts_with("door") {
        let words = opo.opo_type.trim_start_matches("door-").replace('-', " ");
        let mut chars = words.chars();
        return chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        });
    }
    if !opo.opo_type.starts_with("window") {
        return String::new();
    }
    match opo.values.get("panel_1_operation").and_then(Value::as_str) {
        Some("fixed") => "Fixed",
        Some("side_left" | "side_right") => "Side hung",
        Some("tilt_turn_left" | "tilt_turn_right") => "Tilt and turn",
        Some(op) if op.starts_with("sliding") => "Sliding",
        _ => "",
    }
    .to_owned()
}

/// The glazing area of a plain rectangular window, in square metres: its width and height less the
/// frame all round. Blank for a window of another shape, and for anything that is not a window.
fn glazing_m2(opo: &OpoObject) -> Option<f64> {
    if !opo.opo_type.starts_with("window") {
        return None;
    }
    let plain = opo
        .values
        .get("outline_mode")
        .and_then(Value::as_str)
        .is_none_or(|shape| shape == "rectangle");
    if !plain {
        return None;
    }
    let width = first_number(&opo.values, &["nominal_width", "width"])?;
    let height = first_number(&opo.values, &["nominal_height", "height"])?;
    let frame = first_number(&opo.values, &["frame_width"]).unwrap_or(WINDOW_FRAME_DEFAULT_M);
    // A frame that leaves no glass shows no glazing, rather than a zero that reads as a window.
    let glass_w = width - 2.0 * frame;
    let glass_h = height - 2.0 * frame;
    (glass_w > 0.0 && glass_h > 0.0).then(|| glass_w * glass_h)
}

/// `Right` when the flag is set, else `Left`: a hinge or a swing, along the wall's path.
fn side_word(flipped: bool) -> String {
    if flipped { "Right" } else { "Left" }.to_owned()
}

/// The wall an opening is in: its object and its own OPO object.
fn host_wall<'a>(doc: &'a Document, opo: &OpoObject) -> Option<(&'a crate::Object, &'a OpoObject)> {
    let object = doc.state().object(opo.host.as_ref()?.wall)?.as_ref();
    match &object.shape {
        Shape::Opo(wall) => Some((object, wall)),
        _ => None,
    }
}

/// The name of the room on one side of an opening's wall: `sign` 1 for the left of the wall's path,
/// -1 for the right. The room is the one that holds the point half the wall's thickness and 50 mm
/// further out from the opening's place, along the wall's normal. Blank when no room holds it, or the
/// wall has no path or no thickness.
fn room_beside(doc: &Document, opo: &OpoObject, sign: f64) -> String {
    let Some((_, wall)) = host_wall(doc, opo) else {
        return String::new();
    };
    let (Some(path), Some(thickness)) = (wall.inputs.get(PATH), layers_thickness_m(&wall.values))
    else {
        return String::new();
    };
    let (Some(first), Some(last)) = (path.first(), path.last()) else {
        return String::new();
    };
    let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
    let length = dx.hypot(dy);
    if length < 1e-9 {
        return String::new();
    }
    // Model units per metre, the wall's thickness and the 50 mm beyond it.
    let per_metre = 1000.0 / doc.state().unit.millimetres();
    let reach = (thickness / 2.0 + 0.05) * per_metre * sign;
    let at = opo.placement[3];
    let point = [at[0] - dy / length * reach, at[1] + dx / length * reach];
    doc.state()
        .objects
        .iter()
        .find_map(|room| {
            if !room.user_text.contains_key(ROOM_KEY) {
                return None;
            }
            let outline: u64 = room.user_text.get(ROOM_OUTLINE_KEY)?.parse().ok()?;
            let Shape::Curve(curve) = &doc.state().object(outline)?.shape else {
                return None;
            };
            let corners = curve.control_points().ok()?;
            inside_outline(&corners, point).then(|| {
                room.user_text
                    .get(ROOM_NAME_KEY)
                    .cloned()
                    .unwrap_or_default()
            })
        })
        .unwrap_or_default()
}

/// Whether `p` lies inside the closed outline `poly`, in plan (even-odd rule).
fn inside_outline(poly: &[Point], p: Point) -> bool {
    let mut inside = false;
    let mut j = poly.len().saturating_sub(1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// One cell of a wall's row: its value for a column.
pub(super) fn wall_cell(
    doc: &Document,
    wall: u64,
    opo: &OpoObject,
    per_unit: f64,
    key: &str,
) -> String {
    let height = first_number(&opo.values, &["unconnected_height"]);
    let thickness = layers_thickness_m(&opo.values);
    let figures = opo
        .inputs
        .get(PATH)
        .zip(height)
        .map(|(path, height)| wall_figures(path, height, per_unit, openings_m2(doc, wall)));
    match key {
        "length" => figures.map_or_else(String::new, |f| format!("{:.3}", f.length_m)),
        "height" => height.map_or_else(String::new, |m| format!("{:.0}", m * 1000.0)),
        "thickness" => thickness.map_or_else(String::new, |m| format!("{:.0}", m * 1000.0)),
        "gross" => figures.map_or_else(String::new, |f| format!("{:.2}", f.gross_m2)),
        "net" => figures.map_or_else(String::new, |f| format!("{:.2}", f.net_m2)),
        "volume" => figures
            .zip(thickness)
            .map_or_else(String::new, |(f, m)| format!("{:.2}", f.net_m2 * m)),
        _ => String::new(),
    }
}

/// One cell of a slab's row: its value for a column. Its area is its footprint's, from its boundary.
pub(super) fn slab_cell(opo: &OpoObject, key: &str, per_unit: f64) -> String {
    let footprint = opo
        .inputs
        .get(BOUNDARY)
        .map(|outline| (stored_area_m2(outline, per_unit) - hole_areas_m2(opo, per_unit)).max(0.0));
    let thickness = layers_thickness_m(&opo.values);
    match key {
        "thickness" => thickness.map_or_else(String::new, |m| format!("{:.0}", m * 1000.0)),
        "area" => footprint.map_or_else(String::new, |m2| format!("{m2:.2}")),
        "volume" => footprint
            .zip(thickness)
            .map_or_else(String::new, |(m2, m)| format!("{:.2}", m2 * m)),
        _ => String::new(),
    }
}

#[cfg(test)]
mod roof_row_tests {
    use super::roof_cell;
    use crate::opo::{BOUNDARY, OpoObject};
    use serde_json::json;

    #[test]
    fn a_roof_row_gives_its_plan_and_sloped_area_from_its_outline_and_slope() {
        let outline = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 3.0, 0.0],
            [0.0, 3.0, 0.0],
        ];
        let mut roof = OpoObject::new("IfcRoof").with_input(BOUNDARY, outline);
        roof.values.insert("slope".to_owned(), json!(30.0));
        roof.values.insert("form".to_owned(), json!("hip"));
        assert_eq!(roof_cell(&roof, "plan_area", 1000.0), "12.00");
        assert_eq!(roof_cell(&roof, "sloped_area", 1000.0), "13.86");
        assert_eq!(roof_cell(&roof, "slope", 1000.0), "30.0");
        assert_eq!(roof_cell(&roof, "form", 1000.0), "Hip");
    }

    #[test]
    fn a_roof_with_a_slope_per_edge_leaves_its_sloped_area_empty() {
        let outline = vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0]];
        let mut roof = OpoObject::new("IfcRoof").with_input(BOUNDARY, outline);
        roof.values.insert("slope".to_owned(), json!(30.0));
        roof.values.insert("form".to_owned(), json!("by_edge"));
        assert_eq!(roof_cell(&roof, "form", 1000.0), "By edge");
        assert_eq!(roof_cell(&roof, "sloped_area", 1000.0), "");
    }

    #[test]
    fn a_flat_roof_row_leaves_its_holes_out_of_the_plan_and_takes_its_sloped_area_from_its_fall() {
        let outline = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 3.0, 0.0],
            [0.0, 3.0, 0.0],
        ];
        let hole = vec![
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
            [2.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
        ];
        let mut roof = OpoObject::new("IfcRoof")
            .with_input(BOUNDARY, outline)
            .with_input("hole 0", hole);
        roof.values.insert("form".to_owned(), json!("flat"));
        roof.values.insert("fall".to_owned(), json!(0.75));
        assert_eq!(roof_cell(&roof, "form", 1000.0), "Flat");
        assert_eq!(roof_cell(&roof, "plan_area", 1000.0), "11.00");
        // 11 m2 over the cosine of a fall of 0.75 per metre (36.87 degrees, cosine 0.8): 13.75 m2.
        assert_eq!(roof_cell(&roof, "sloped_area", 1000.0), "13.75");
        assert_eq!(roof_cell(&roof, "slope", 1000.0), "");
    }
}

#[cfg(test)]
mod glazing_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_frame_that_leaves_no_glass_shows_no_glazing_area() {
        let mut thin = OpoObject::new("window-casement");
        thin.values.insert("width".to_owned(), json!(0.1));
        thin.values.insert("height".to_owned(), json!(1.0));
        assert_eq!(
            glazing_m2(&thin),
            None,
            "0.1 m wide less a 0.07 m frame each side has no glass"
        );
        let mut plain = OpoObject::new("window-casement");
        plain.values.insert("width".to_owned(), json!(1.2));
        plain.values.insert("height".to_owned(), json!(1.35));
        assert!((glazing_m2(&plain).unwrap() - 1.2826).abs() < 1e-3);
    }
}

#[cfg(test)]
mod unit_area_tests {
    use super::{roof_cell, slab_cell};
    use crate::opo::{BOUNDARY, OpoObject};

    fn box_outline(side_x: f64, side_y: f64) -> Vec<[f64; 3]> {
        vec![
            [0.0, 0.0, 0.0],
            [side_x, 0.0, 0.0],
            [side_x, side_y, 0.0],
            [0.0, side_y, 0.0],
        ]
    }

    #[test]
    fn a_slab_in_millimetres_and_in_metres_has_the_same_area() {
        // 8000 x 6000 mm is 48 m²; 8 x 6 m is 48 m². The outline is kept in the model's own unit.
        let in_mm = OpoObject::new("IfcSlab").with_input(BOUNDARY, box_outline(8000.0, 6000.0));
        let in_m = OpoObject::new("IfcSlab").with_input(BOUNDARY, box_outline(8.0, 6.0));
        assert_eq!(slab_cell(&in_mm, "area", 1.0), "48.00");
        assert_eq!(slab_cell(&in_m, "area", 1000.0), "48.00");
    }

    #[test]
    fn a_roof_in_millimetres_has_the_same_plan_area_as_in_metres() {
        // 4000 x 3000 mm is 12 m².
        let in_mm = OpoObject::new("IfcRoof").with_input(BOUNDARY, box_outline(4000.0, 3000.0));
        assert_eq!(roof_cell(&in_mm, "plan_area", 1.0), "12.00");
    }
}
