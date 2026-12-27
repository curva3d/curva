//! The quantities a schedule shows for an object and for a material: an area, a volume, a wall's
//! net face, a slab's footprint net of its holes, a roof's plan and sloped areas, and the take-off of
//! materials summed over walls and slabs. Split out of `schedule.rs` for its size.

use super::*;

/// The area in square metres of a closed outline stored in metres, as slab and roof boundaries are:
/// OPO keeps those in metres, so no scale is applied.
pub(super) fn stored_area_m2(points: &[Point]) -> f64 {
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
    twice.abs() / 2.0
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

/// One take-off row, in the fields' order: the material, and the raw area and volume it sums.
pub(super) fn material_row(
    fields: &[&Field],
    material: String,
    area: f64,
    volume: f64,
) -> TableRow {
    let mut row = TableRow::default();
    for field in fields {
        let raw = match field.key {
            "area" => Some(area),
            "volume" => Some(volume),
            _ => None,
        };
        let text = match field.key {
            "material" => material.clone(),
            key => raw.map_or_else(String::new, |value| sum_text(key, value)),
        };
        row.cells.push(text);
        row.sums.push(raw);
    }
    row
}

/// Whether a column sums: its raw values are added for a group and for the totals line.
pub(super) fn is_summed(key: &str) -> bool {
    matches!(key, "length" | "area" | "volume" | "gross" | "net")
}

/// The text of a summed value, rounded to the places its column shows: lengths in metres to three
/// places, the rest to two. Every summed cell, group and totals line is rounded this way, and only
/// when shown.
pub(super) fn sum_text(key: &str, value: f64) -> String {
    let places = if key == "length" { 3 } else { 2 };
    format!("{value:.places$}")
}

/// The raw, unrounded value of an object's cell that sums, in its column's unit; `None` for a cell
/// that does not sum or that the object cannot give. Its row's text, its group and the totals all
/// read this one value.
pub(super) fn object_sum(
    doc: &Document,
    id: u64,
    opo: &OpoObject,
    schedule: &str,
    key: &str,
    per_unit: f64,
) -> Option<f64> {
    if !is_summed(key) {
        return None;
    }
    match schedule {
        "walls" => wall_sum(doc, id, opo, per_unit, key),
        "slabs" => slab_sum(opo, key),
        "columns" | "beams" => member_sum(opo, per_unit, key),
        "doors" | "windows" => opening_sum(opo, key),
        // A roof gives no sum here, and a name that is no schedule gives none either: it must not
        // fall through to the openings' cells (see schedule_fields::is_known).
        _ => None,
    }
}

/// A member's raw summed value: its length in metres along its path, or its volume in cubic
/// metres from its section. None for a member with no path, or whose section gives no volume.
fn member_sum(opo: &OpoObject, per_unit: f64, key: &str) -> Option<f64> {
    let path = opo.inputs.get(PATH)?;
    match key {
        "length" => Some(crate::quantities::members::path_length_units(path) * per_unit / 1000.0),
        "volume" => crate::quantities::members::member_volume_m3(&opo.values, path, per_unit),
        _ => None,
    }
}

/// One cell of a member's row that does not sum: its profile, with its size in millimetres, and
/// its material. Blank for a value the member does not have.
pub(super) fn member_cell(opo: &OpoObject, key: &str) -> String {
    match key {
        "profile" => {
            let kind = opo
                .values
                .get("profile_kind")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let size = |name: &str| {
                opo.values
                    .get(name)
                    .and_then(|v| v.as_f64())
                    .map(|metres| format!("{:.0}", metres * 1000.0))
            };
            let text = match (size("width"), size("depth")) {
                (Some(w), Some(d)) => format!("{kind} {w} × {d}"),
                (Some(w), None) => format!("{kind} {w}"),
                _ => kind.to_owned(),
            };
            text.trim().to_owned()
        }
        "material" => opo
            .values
            .get("material")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned(),
        _ => String::new(),
    }
}

/// A wall's raw summed value: its length in metres, its gross or net face in square metres, or its
/// net volume in cubic metres. None for a wall with no path or height.
fn wall_sum(doc: &Document, wall: u64, opo: &OpoObject, per_unit: f64, key: &str) -> Option<f64> {
    if !matches!(key, "length" | "gross" | "net" | "volume") {
        return None;
    }
    let height = first_number(&opo.values, &["unconnected_height"])?;
    let path = opo.inputs.get(PATH)?;
    let figures = wall_figures(path, height, per_unit, openings_m2(doc, wall));
    match key {
        "length" => Some(figures.length_m),
        "gross" => Some(figures.gross_m2),
        "net" => Some(figures.net_m2),
        _ => layers_thickness_m(&opo.values).map(|m| figures.net_m2 * m),
    }
}

/// A slab's raw summed value: its footprint's area in square metres, or its volume in cubic metres.
fn slab_sum(opo: &OpoObject, key: &str) -> Option<f64> {
    let footprint = opo
        .inputs
        .get(BOUNDARY)
        .map(|outline| (stored_area_m2(outline) - hole_areas_m2(opo)).max(0.0));
    match key {
        "area" => footprint,
        "volume" => footprint
            .zip(layers_thickness_m(&opo.values))
            .map(|(m2, m)| m2 * m),
        _ => None,
    }
}

/// An opening's raw summed value: its nominal width times its height, in square metres.
fn opening_sum(opo: &OpoObject, key: &str) -> Option<f64> {
    if key != "area" {
        return None;
    }
    let width = first_number(&opo.values, &["nominal_width", "width"])?;
    let height = first_number(&opo.values, &["nominal_height", "height"])?;
    Some(width * height)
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
        Some((stored_area_m2(outline) - hole_areas_m2(opo)).max(0.0))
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
pub(super) fn roof_cell(opo: &OpoObject, key: &str) -> String {
    let plan = opo
        .inputs
        .get(BOUNDARY)
        .map(|outline| stored_area_m2(outline) - hole_areas_m2(opo));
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
pub(super) fn hole_areas_m2(opo: &OpoObject) -> f64 {
    opo.inputs
        .iter()
        .filter(|(key, _)| key.starts_with("hole "))
        .map(|(_, ring)| stored_area_m2(ring))
        .sum()
}

/// One cell of an opening's row: its value for a column. The wall and rooms it stands among come
/// from the document; a value it does not have is left blank, never guessed.
pub(super) fn opening_cell(doc: &Document, opo: &OpoObject, key: &str) -> String {
    match key {
        "width" => millimetres_of(&opo.values, &["nominal_width", "width"]),
        "height" => millimetres_of(&opo.values, &["nominal_height", "height"]),
        "sill" => millimetres_of(&opo.values, &["sill_height"]),
        "area" => opening_sum(opo, key).map_or_else(String::new, |value| sum_text(key, value)),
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
    Some(((width - 2.0 * frame) * (height - 2.0 * frame)).max(0.0))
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
    let point = [at[0] - dy / length * reach, at[1] + dx / length * reach, at[2]];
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

/// One cell of a wall's row: its height or thickness. Its length, faces and volume are summed by
/// `object_sum`.
pub(super) fn wall_cell(opo: &OpoObject, key: &str) -> String {
    let height = first_number(&opo.values, &["unconnected_height"]);
    let thickness = layers_thickness_m(&opo.values);
    match key {
        "height" => height.map_or_else(String::new, |m| format!("{:.0}", m * 1000.0)),
        "thickness" => thickness.map_or_else(String::new, |m| format!("{:.0}", m * 1000.0)),
        _ => String::new(),
    }
}

/// One cell of a slab's row: its thickness. Its area and volume are summed by `object_sum`.
pub(super) fn slab_cell(opo: &OpoObject, key: &str) -> String {
    let thickness = layers_thickness_m(&opo.values);
    match key {
        "thickness" => thickness.map_or_else(String::new, |m| format!("{:.0}", m * 1000.0)),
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
        assert_eq!(roof_cell(&roof, "plan_area"), "12.00");
        assert_eq!(roof_cell(&roof, "sloped_area"), "13.86");
        assert_eq!(roof_cell(&roof, "slope"), "30.0");
        assert_eq!(roof_cell(&roof, "form"), "Hip");
    }

    #[test]
    fn a_roof_with_a_slope_per_edge_leaves_its_sloped_area_empty() {
        let outline = vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0]];
        let mut roof = OpoObject::new("IfcRoof").with_input(BOUNDARY, outline);
        roof.values.insert("slope".to_owned(), json!(30.0));
        roof.values.insert("form".to_owned(), json!("by_edge"));
        assert_eq!(roof_cell(&roof, "form"), "By edge");
        assert_eq!(roof_cell(&roof, "sloped_area"), "");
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
        assert_eq!(roof_cell(&roof, "form"), "Flat");
        assert_eq!(roof_cell(&roof, "plan_area"), "11.00");
        // 11 m2 over the cosine of a fall of 0.75 per metre (36.87 degrees, cosine 0.8): 13.75 m2.
        assert_eq!(roof_cell(&roof, "sloped_area"), "13.75");
        assert_eq!(roof_cell(&roof, "slope"), "");
    }
}

#[cfg(test)]
mod member_sum_tests {
    use super::*;
    use crate::opo::{COLUMN_TYPE, OpoObject, PATH};

    fn column(height_m: f64, width_m: f64) -> OpoObject {
        let mut column = OpoObject::new(COLUMN_TYPE)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, height_m * 1000.0]]);
        column.values.insert("profile_kind".into(), serde_json::json!("rectangle"));
        column.values.insert("width".into(), serde_json::json!(width_m));
        column.values.insert("depth".into(), serde_json::json!(width_m));
        column.values.insert("material".into(), serde_json::json!("Concrete"));
        column
    }

    #[test]
    fn a_column_sums_its_length_in_metres_and_its_volume_in_cubic_metres() {
        // A millimetre model: the path is 3000 units, so 3 m. 0.3 × 0.3 m² over 3 m is 0.27 m³.
        let doc = Document::default();
        let column = column(3.0, 0.3);
        let length = object_sum(&doc, 1, &column, "columns", "length", 1.0).expect("a length");
        assert!((length - 3.0).abs() < 1e-9, "got {length}");
        let volume = object_sum(&doc, 1, &column, "columns", "volume", 1.0).expect("a volume");
        assert!((volume - 0.27).abs() < 1e-9, "got {volume}");
    }

    #[test]
    fn a_name_that_is_no_schedule_gives_no_sum_and_is_not_a_schedule() {
        let doc = Document::default();
        let column = column(3.0, 0.3);
        assert_eq!(object_sum(&doc, 1, &column, "bogus", "length", 1.0), None);
        assert!(!crate::schedule_fields::is_known("bogus"));
        assert!(crate::schedule_fields::is_known("beams"));
    }

    #[test]
    fn a_column_row_shows_its_profile_in_millimetres_and_its_material() {
        let column = column(3.0, 0.3);
        assert_eq!(member_cell(&column, "profile"), "rectangle 300 × 300");
        assert_eq!(member_cell(&column, "material"), "Concrete");
    }

    #[test]
    fn a_column_table_shows_its_default_columns_in_order() {
        let keys: Vec<&str> = crate::schedule_fields::chosen(
            "columns",
            crate::schedule_fields::default_fields("columns"),
        )
        .iter()
        .map(|field| field.key)
        .collect();
        assert_eq!(
            keys,
            ["number", "level", "profile", "material", "length", "volume", "count"]
        );
    }
}
