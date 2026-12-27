//! Schedules: a table that lists one kind of object, one row each, with the columns chosen for it:
//! its name, its number, its level, its sizes, its area and a count. A schedule's text is laid out
//! as a summary's is, one line a row and tabs between the cells, so the screen, sheet, print and
//! file export draw it the same way. The kind's object types are kept with the table, so a
//! refresh needs nothing from the commands.
//!
//! Cut down for the tables branch: doors, windows, walls and slabs only. Styles, members, roofs
//! and spaces are not here; spaces come back once they are on main.

use crate::annotation::{Annotation, Column, TextAlign};
use crate::opo::{BOUNDARY, OpoObject, PATH};
use crate::quantities::walls::wall_figures;
use crate::{Document, Shape};
use curva_kernel::{Point, font_bytes};
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use std::sync::Arc;

pub use crate::schedule_fields::*;

/// The user text key an object keeps its number under: a typed number, blank until one is given.
/// A schedule's Number option gives numbers to the listed objects that have none; it never changes
/// a number that is there.
pub const NUMBER_KEY: &str = ".curva.va.number";
/// The user text key a schedule keeps the level it lists under, by name; empty for every level.
pub const LEVEL_FILTER_KEY: &str = ".curva.va.table.level";
/// The user text key a schedule keeps the column its rows are sorted by under, `""` for none.
pub const SORT_KEY: &str = ".curva.va.table.sort";
/// Set to `1` when the table's rows are sorted from the largest down.
pub const SORT_DESC_KEY: &str = ".curva.va.table.sort.descending";

/// What a schedule shows of its rows: the level it lists, and the column they are sorted by.
#[derive(Clone, Copy, Debug, Default)]
pub struct View<'a> {
    /// The level listed, by name; empty for every level.
    pub level: &'a str,
    /// The column the rows are sorted by; empty for none.
    pub sort: &'a str,
    /// Whether the rows are sorted from the largest down, rather than from the smallest up.
    pub descending: bool,
    /// Whether objects of the same size and level share one row, with their count and their
    /// numbers listed. Off by default: each object then has its own row.
    pub group: bool,
}

/// The first of a value's names that holds a number.
fn first_number(values: &Map<String, Value>, names: &[&str]) -> Option<f64> {
    names
        .iter()
        .find_map(|name| values.get(*name).and_then(Value::as_f64))
}

/// The first of a value's names that holds a number, in millimetres, with no decimals: a value kept
/// in metres reads `900`.
fn millimetres_of(values: &Map<String, Value>, names: &[&str]) -> String {
    first_number(values, names).map_or_else(String::new, |metres| format!("{:.0}", metres * 1000.0))
}

/// The name of a level, or nothing when there is none.
fn level_name(doc: &Document, level: Option<u64>) -> String {
    level
        .and_then(|id| doc.state().levels.get(id))
        .map_or_else(String::new, |found| found.name.clone())
}

/// The label a schedule gives its objects when they have no name of their own.
fn kind_label(schedule: &str) -> &'static str {
    match schedule {
        "doors" => "Door",
        "windows" => "Window",
        "walls" => "Wall",
        "rooms" => "Room",
        "roofs" => "Roof",
        _ => "Slab",
    }
}

/// The area in square metres of a closed outline stored in metres, as slab and roof boundaries are:
/// OPO keeps those in metres, so no scale is applied.
fn stored_area_m2(points: &[Point]) -> f64 {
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
fn area_m2(points: &[Point], per_unit: f64) -> f64 {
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
fn layers_thickness_m(values: &Map<String, Value>) -> Option<f64> {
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
const MATERIAL_TYPES: [&str; 2] = ["IfcWall", "IfcSlab"];

/// The material of a layer that has neither a material nor a name: one row for all of them.
const NOT_SET: &str = "Not set";

/// One take-off row's cells, in the fields' order: the material, its area and its volume.
fn material_cells(fields: &[&Field], material: String, area: f64, volume: f64) -> Vec<String> {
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
fn face_area_m2(doc: &Document, id: u64, opo: &OpoObject, per_unit: f64) -> Option<f64> {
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
fn common_cell(object: &crate::Object, kind: &str, level: &str, key: &str) -> Option<String> {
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
fn roof_cell(opo: &OpoObject, key: &str) -> String {
    let plan = opo
        .inputs
        .get(BOUNDARY)
        .map(|outline| stored_area_m2(outline));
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
            .zip(slope)
            .filter(|_| single_slope(opo))
            .map_or_else(String::new, |(m2, degrees)| {
                format!("{:.2}", m2 / degrees.to_radians().cos())
            }),
        _ => String::new(),
    }
}

/// The English word for a roof's form, as the roof command offers it.
fn form_word(form: &str) -> &'static str {
    match form {
        "shed" => "Shed",
        "gable" => "Gable",
        "hip" => "Hip",
        "by_edge" => "By edge",
        _ => "",
    }
}

/// Whether a roof has one slope for all its faces. A roof set by ridge height, or by edge, has a
/// slope per face, so its sloped area is not given here: the cell is left empty rather than guessed.
fn single_slope(opo: &OpoObject) -> bool {
    let form = opo
        .values
        .get("form")
        .and_then(Value::as_str)
        .unwrap_or_default();
    matches!(form, "shed" | "gable" | "hip")
        && opo.values.get("slope_mode").and_then(Value::as_str) != Some("height")
}

/// The area in square metres of the holes a slab has, each kept as an input named `hole ...`, in metres.
fn hole_areas_m2(opo: &OpoObject) -> f64 {
    opo.inputs
        .iter()
        .filter(|(key, _)| key.starts_with("hole "))
        .map(|(_, ring)| stored_area_m2(ring))
        .sum()
}

/// One cell of an opening's row: its value for a column.
fn opening_cell(opo: &OpoObject, key: &str) -> String {
    match key {
        "width" => millimetres_of(&opo.values, &["nominal_width", "width"]),
        "height" => millimetres_of(&opo.values, &["nominal_height", "height"]),
        "sill" => millimetres_of(&opo.values, &["sill_height"]),
        _ => String::new(),
    }
}

/// One cell of a wall's row: its value for a column.
fn wall_cell(doc: &Document, wall: u64, opo: &OpoObject, per_unit: f64, key: &str) -> String {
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
fn slab_cell(opo: &OpoObject, key: &str) -> String {
    let footprint = opo
        .inputs
        .get(BOUNDARY)
        .map(|outline| (stored_area_m2(outline) - hole_areas_m2(opo)).max(0.0));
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

/// The cells of one object's row, in the fields' order, for a schedule of `schedule`'s kind.
fn object_cells(
    doc: &Document,
    object: &crate::Object,
    opo: &OpoObject,
    schedule: &str,
    fields: &[&Field],
    per_unit: f64,
) -> Vec<String> {
    let level = level_name(doc, opo.level.as_ref().map(|on| on.id));
    let kind = kind_label(schedule);
    fields
        .iter()
        .map(|field| {
            common_cell(object, kind, &level, field.key).unwrap_or_else(|| match schedule {
                "walls" => wall_cell(doc, object.id, opo, per_unit, field.key),
                "slabs" => slab_cell(opo, field.key),
                "roofs" => roof_cell(opo, field.key),
                _ => opening_cell(opo, field.key),
            })
        })
        .collect()
}

/// The rows of a schedule: one per object of its types, on the view's level, in the document's
/// order. Each row is one object, so a number stays with its object.
#[must_use]
pub fn rows(
    doc: &Document,
    types: &[String],
    schedule: &str,
    fields: &[&Field],
    view: &View<'_>,
) -> Vec<Vec<String>> {
    let per_unit = doc.state().unit.millimetres();
    if schedule == "rooms" {
        return finish_rows(room_rows(doc, fields, view, per_unit), fields, view);
    }
    if schedule == "materials" {
        let takeoff = layer_takeoff(doc, &MATERIAL_TYPES, per_unit, view.level);
        let cells = takeoff
            .into_iter()
            .map(|(material, area, volume)| material_cells(fields, material, area, volume))
            .collect();
        return finish_rows(cells, fields, view);
    }
    let rows: Vec<Vec<String>> = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if types.iter().any(|kind| *kind == opo.opo_type) => {
                let cells = object_cells(doc, object, opo, schedule, fields, per_unit);
                let level_at = fields.iter().position(|field| field.key == "level");
                let on_view =
                    view.level.is_empty() || level_at.is_some_and(|at| cells[at] == view.level);
                on_view.then_some(cells)
            }
            _ => None,
        })
        .collect();
    finish_rows(rows, fields, view)
}

/// The keys a room carries, as the Space command writes them: the room marker, its name, its
/// outline's id, its height in the document's units and its level's name. The schedule keeps
/// them as text so it does not depend on the Space command.
const ROOM_KEY: &str = ".curva.va.space.room";
const ROOM_NAME_KEY: &str = ".curva.va.space.name";
const ROOM_OUTLINE_KEY: &str = ".curva.va.space.outline";
const ROOM_HEIGHT_KEY: &str = ".curva.va.space.height";
const ROOM_LEVEL_KEY: &str = ".curva.va.space.level";

/// The rows of a room schedule: one per room, on the view's level, in the document's order.
fn room_rows(
    doc: &Document,
    fields: &[&Field],
    view: &View<'_>,
    per_unit: f64,
) -> Vec<Vec<String>> {
    let level_at = fields.iter().position(|field| field.key == "level");
    doc.state()
        .objects
        .iter()
        .filter(|object| object.user_text.contains_key(ROOM_KEY))
        .map(|object| room_cells(doc, object, fields, per_unit))
        .filter(|cells| view.level.is_empty() || level_at.is_some_and(|at| cells[at] == view.level))
        .collect()
}

/// One room's cells, in the fields' order.
fn room_cells(
    doc: &Document,
    object: &crate::Object,
    fields: &[&Field],
    per_unit: f64,
) -> Vec<String> {
    let level = object
        .user_text
        .get(ROOM_LEVEL_KEY)
        .cloned()
        .unwrap_or_default();
    fields
        .iter()
        .map(|field| match field.key {
            "name" => object
                .user_text
                .get(ROOM_NAME_KEY)
                .cloned()
                .unwrap_or_default(),
            "area" => {
                room_area(doc, object, per_unit).map_or_else(String::new, |m2| format!("{m2:.2}"))
            }
            "height" => object
                .user_text
                .get(ROOM_HEIGHT_KEY)
                .and_then(|units| units.parse::<f64>().ok())
                .map_or_else(String::new, |units| {
                    format!("{:.2}", units * per_unit / 1000.0)
                }),
            key => common_cell(object, "Room", &level, key).unwrap_or_default(),
        })
        .collect()
}

/// A room's area in square metres: its outline's, sampled.
fn room_area(doc: &Document, object: &crate::Object, per_unit: f64) -> Option<f64> {
    let outline: u64 = object.user_text.get(ROOM_OUTLINE_KEY)?.parse().ok()?;
    let found = doc.state().objects.iter().find(|o| o.id == outline)?;
    let Shape::Curve(curve) = &found.shape else {
        return None;
    };
    let points = curve.sample().ok()?;
    Some(area_m2(&points, per_unit))
}

/// The tail every table shares: grouped when asked, then sorted by the view's column.
fn finish_rows(mut rows: Vec<Vec<String>>, fields: &[&Field], view: &View<'_>) -> Vec<Vec<String>> {
    if view.group {
        rows = grouped(fields, rows);
    }
    if let Some(at) = fields.iter().position(|field| field.key == view.sort) {
        rows.sort_by(|a, b| {
            if view.descending {
                compare_cells(&b[at], &a[at])
            } else {
                compare_cells(&a[at], &b[at])
            }
        });
    }
    rows
}

#[cfg(test)]
mod room_tests {
    use super::rows;
    use crate::schedule::View;
    use crate::{Document, Shape};
    use curva_kernel::Curve;

    #[test]
    fn a_room_lists_its_name_area_and_height_from_its_keys() {
        let mut doc = Document::default();
        let corner = |x: f64, y: f64| [x, y, 0.0];
        let curve = Curve::polyline(
            vec![
                corner(0.0, 0.0),
                corner(4000.0, 0.0),
                corner(4000.0, 3000.0),
                corner(0.0, 3000.0),
            ],
            true,
        )
        .unwrap();
        let room = doc.add_shape(Shape::Curve(curve));
        doc.set_user_text(&[room], super::ROOM_KEY, "1");
        doc.set_user_text(&[room], super::ROOM_NAME_KEY, "Office");
        doc.set_user_text(&[room], super::ROOM_OUTLINE_KEY, &room.to_string());
        doc.set_user_text(&[room], super::ROOM_HEIGHT_KEY, "3500");
        doc.set_user_text(&[room], super::ROOM_LEVEL_KEY, "Ground floor");
        let fields: Vec<&crate::schedule_fields::Field> =
            crate::schedule_fields::fields_of("rooms").iter().collect();
        let listed = rows(&doc, &[], "rooms", &fields, &View::default());
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0], ["", "Office", "Ground floor", "12.00", "3.50"]);
    }
}

/// Joins the rows that have the same cells in every column except name, number and count: one row
/// for each group, in the order its first object came, with the count of its objects, their numbers
/// listed `D01, D03`, and the first object's name and other cells. Objects with no number add
/// nothing to the list.
fn grouped(fields: &[&Field], rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let count_at = fields.iter().position(|field| field.key == "count");
    let number_at = fields.iter().position(|field| field.key == "number");
    let mut index: HashMap<Vec<String>, usize> = HashMap::new();
    let mut joined: Vec<(Vec<String>, usize, Vec<String>)> = Vec::new();
    for row in rows {
        let key: Vec<String> = fields
            .iter()
            .zip(&row)
            .filter(|(field, _)| !matches!(field.key, "name" | "number" | "count"))
            .map(|(_, cell)| cell.clone())
            .collect();
        let at = *index.entry(key).or_insert_with(|| {
            joined.push((row.clone(), 0, Vec::new()));
            joined.len() - 1
        });
        let group = &mut joined[at];
        group.1 += 1;
        if let Some(number) = number_at.map(|n| row[n].as_str()).filter(|n| !n.is_empty()) {
            group.2.push(number.to_owned());
        }
    }
    joined
        .into_iter()
        .map(|(mut cells, count, numbers)| {
            if let Some(at) = number_at {
                cells[at] = numbers.join(", ");
            }
            if let Some(at) = count_at {
                cells[at] = count.to_string();
            }
            cells
        })
        .collect()
}

/// Two cells in order: numbers by their value, so `9` comes before `10`, and words by their text.
#[must_use]
pub fn compare_cells(a: &str, b: &str) -> Ordering {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => x.total_cmp(&y),
        _ => a.cmp(b),
    }
}

/// The totals line of a schedule's rows: the sum of their counts, and the sum of each area and
/// volume column, each row's value counted as many times as its row's count says. Its first cell is
/// `Total`; the other cells it does not sum stay empty.
#[must_use]
pub fn totals_row(fields: &[&Field], rows: &[Vec<String>]) -> Vec<String> {
    let count_at = fields.iter().position(|field| field.key == "count");
    let times = |row: &[String]| {
        count_at
            .and_then(|at| row[at].parse::<f64>().ok())
            .unwrap_or(1.0)
    };
    fields
        .iter()
        .enumerate()
        .map(|(at, field)| match field.key {
            "count" => rows.iter().map(|row| times(row)).sum::<f64>().to_string(),
            "length" | "area" | "volume" | "gross" | "net" => {
                let sum: f64 = rows
                    .iter()
                    .filter_map(|row| row[at].parse::<f64>().ok().map(|v| v * times(row)))
                    .sum();
                format!("{sum:.2}")
            }
            _ if at == 0 => "Total".to_owned(),
            _ => String::new(),
        })
        .collect()
}

/// A table's settings, read from the user text it is marked with: its schedule, the kinds it lists,
/// its columns, whether it has a heading and totals, and its view of the model.
pub struct Settings<'a> {
    pub schedule: &'a str,
    pub kinds: &'a str,
    pub list: &'a str,
    pub heading: bool,
    pub totals: bool,
    pub view: View<'a>,
}

/// The text under a key, or nothing when the key is not there.
fn text_of<'a>(marks: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    marks.get(key).map_or("", String::as_str)
}

impl<'a> Settings<'a> {
    /// The settings of the table whose user text is `marks`; None when it names no schedule.
    #[must_use]
    pub fn of(marks: &'a BTreeMap<String, String>) -> Option<Self> {
        let schedule = marks.get(SCHEDULE_KEY)?.as_str();
        Some(Self {
            schedule,
            kinds: text_of(marks, KINDS_KEY),
            list: marks
                .get(FIELDS_KEY)
                .map_or(default_fields(schedule), String::as_str),
            heading: text_of(marks, HEADING_KEY) == "1",
            totals: marks.get(TOTALS_KEY).is_none_or(|on| on != "0"),
            view: View {
                level: text_of(marks, LEVEL_FILTER_KEY),
                sort: text_of(marks, SORT_KEY),
                descending: text_of(marks, SORT_DESC_KEY) == "1",
                group: text_of(marks, GROUP_KEY) == "1",
            },
        })
    }
}

/// A table's lines, as cells: its heading when it has one, its rows, then its totals line when it
/// has one. `heading_rows` and `total_rows` count the lines of each.
pub struct Lines {
    pub cells: Vec<Vec<String>>,
    pub heading_rows: usize,
    pub total_rows: usize,
}

/// The lines of a table as the document has them. The drawn table and the CSV file both read
/// these cells, so the numbers in one are the numbers in the other.
#[must_use]
pub fn lines(doc: &Document, settings: &Settings<'_>) -> Lines {
    let fields = chosen(settings.schedule, settings.list);
    let types = types_of(settings.kinds);
    let rows = rows(doc, &types, settings.schedule, &fields, &settings.view);
    let heading_rows = usize::from(settings.heading);
    let total_rows = usize::from(settings.totals && !rows.is_empty());
    let totals_line = (total_rows == 1).then(|| totals_row(&fields, &rows));
    let mut cells: Vec<Vec<String>> = Vec::new();
    if settings.heading {
        cells.push(fields.iter().map(|field| field.title.to_owned()).collect());
    }
    cells.extend(rows);
    cells.extend(totals_line);
    Lines {
        cells,
        heading_rows,
        total_rows,
    }
}

/// The cells of a table's lines, one line a row with tabs between the cells.
fn joined(cells: &[Vec<String>]) -> String {
    cells
        .iter()
        .map(|line| line.join("\t"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text of a schedule and the rows its text has for its heading and totals.
#[must_use]
pub fn words(
    doc: &Document,
    kinds: &str,
    schedule: &str,
    list: &str,
    heading: bool,
    totals: bool,
    view: &View<'_>,
) -> (String, usize, usize) {
    let settings = Settings {
        schedule,
        kinds,
        list,
        heading,
        totals,
        view: *view,
    };
    let table = lines(doc, &settings);
    (joined(&table.cells), table.heading_rows, table.total_rows)
}

/// A cell as CSV: quoted when it holds a comma, a quote or a line break, with its quotes doubled.
fn csv_cell(cell: &str) -> String {
    if cell.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_owned()
    }
}

/// A table as CSV: its heading and its rows, with the cells as the drawing has them, numbers with a
/// point for the decimal mark. The totals line is left out, as it is a line of the drawing and not
/// one of the list. None when the marks name no schedule.
#[must_use]
pub fn table_csv(doc: &Document, marks: &BTreeMap<String, String>) -> Option<String> {
    let settings = Settings::of(marks)?;
    let table = lines(doc, &settings);
    let kept = table.cells.len() - table.total_rows;
    let rows: Vec<String> = table.cells[..kept]
        .iter()
        .map(|line| {
            line.iter()
                .map(|cell| csv_cell(cell))
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect();
    Some(rows.join("\r\n"))
}

/// The prefix the numbers of a schedule's objects start with: D for doors, W for windows, WL for
/// walls and S for slabs.
#[must_use]
pub fn prefix_of(schedule: &str) -> &'static str {
    match schedule {
        "windows" => "W",
        "walls" => "WL",
        "slabs" => "S",
        _ => "D",
    }
}

/// The numbers the objects of `types` need: each object with no number gets the next after the
/// highest number already given with `prefix`, in level order (lowest first) and then in the
/// document's order. A number that is there is never changed.
#[must_use]
pub fn numbering(doc: &Document, prefix: &str, types: &[&str]) -> Vec<(u64, String)> {
    numbers(doc, prefix, types, true)
}

/// Numbers every object of `types` afresh from 1: in level order (lowest first), then left to right
/// and top to bottom in plan, so that the numbers read as the plan does.
#[must_use]
pub fn renumbering(doc: &Document, prefix: &str, types: &[&str]) -> Vec<(u64, String)> {
    numbers(doc, prefix, types, false)
}

/// The numbers for the objects of `types`: those with none only when `blank`, after the highest
/// given; otherwise all of them, from 1, in plan order.
fn numbers(doc: &Document, prefix: &str, types: &[&str], blank: bool) -> Vec<(u64, String)> {
    let number_of = |object: &std::sync::Arc<crate::Object>| {
        object
            .user_text
            .get(NUMBER_KEY)
            .map_or("", String::as_str)
            .to_owned()
    };
    let highest = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| {
            number_of(object)
                .strip_prefix(prefix)?
                .parse::<usize>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    let mut listed: Vec<(f64, [f64; 2], usize, u64)> = doc
        .state()
        .objects
        .iter()
        .enumerate()
        .filter_map(|(order, object)| {
            let Shape::Opo(opo) = &object.shape else {
                return None;
            };
            if !types.contains(&opo.opo_type.as_str()) || (blank && !number_of(object).is_empty()) {
                return None;
            }
            let elevation = opo
                .level
                .as_ref()
                .and_then(|on| doc.state().levels.get(on.id))
                .map_or(f64::MAX, |level| level.elevation);
            let plan = if blank {
                [0.0, 0.0]
            } else {
                plan_point(doc, opo)
            };
            Some((elevation, plan, order, object.id))
        })
        .collect();
    listed.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1[0].total_cmp(&b.1[0]))
            .then(b.1[1].total_cmp(&a.1[1]))
            .then(a.2.cmp(&b.2))
    });
    let first = if blank { highest + 1 } else { 1 };
    (first..)
        .zip(listed)
        .map(|(next, (_, _, _, id))| (id, format!("{prefix}{next:02}")))
        .collect()
}

/// Where an object is in plan, in x and y: an opening's place along its wall, or else the middle of
/// its path or boundary.
fn plan_point(doc: &Document, opo: &OpoObject) -> [f64; 2] {
    let along = opo.host.as_ref().and_then(|host| {
        let path = doc.opo_object(host.wall)?.inputs.get(PATH)?;
        point_along(path, host.distance)
    });
    along.unwrap_or_else(|| middle(opo.inputs.get(PATH).or_else(|| opo.inputs.get(BOUNDARY))))
}

/// The point `distance` along a path from its first point, in x and y.
fn point_along(path: &[Point], distance: f64) -> Option<[f64; 2]> {
    let mut walked = 0.0;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if length > 0.0 && walked + length >= distance {
            let t = (distance - walked) / length;
            return Some([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
        walked += length;
    }
    path.last().map(|p| [p[0], p[1]])
}

/// The middle of some points, in x and y: their mean, or the origin when there are none.
fn middle(points: Option<&Vec<Point>>) -> [f64; 2] {
    let Some(points) = points.filter(|points| !points.is_empty()) else {
        return [0.0, 0.0];
    };
    let count = points.len() as f64;
    let (x, y) = points
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p[0], y + p[1]));
    [x / count, y / count]
}

/// The width of each column of a schedule's text: as wide as its widest cell in the font at the
/// height, with a gap of one capital height after it. The font is read once for the whole text.
#[must_use]
pub fn columns(words: &str, aligns: &[TextAlign], font: Option<&str>, height: f64) -> Vec<Column> {
    let bytes = font_bytes(font);
    let mut widest = vec![0.0_f64; aligns.len()];
    for line in words.lines() {
        for (col, cell) in line.split('\t').enumerate() {
            if let Some(width) = widest.get_mut(col) {
                let measured = curva_kernel::text_width(cell, &bytes, height).unwrap_or(0.0);
                *width = width.max(measured);
            }
        }
    }
    aligns
        .iter()
        .zip(widest)
        .map(|(align, width)| Column {
            width: width + height,
            align: *align,
        })
        .collect()
}

thread_local! {
    /// How many times the tables were brought up to date on this thread, for the tests to count.
    static BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times the tables were brought up to date on this thread.
#[must_use]
pub fn builds_on_this_thread() -> usize {
    BUILDS.with(std::cell::Cell::get)
}

/// The user text key a table is marked with: a text that keeps a schedule's view of the model.
pub const TABLE_KEY: &str = ".curva.va.table";
/// The user text key a table keeps its kind under: `Label=type` pairs, `;` apart.
pub const KINDS_KEY: &str = ".curva.va.table.kinds";
/// Whether a table has its heading row: `1` for on. A table without the key has none.
pub const HEADING_KEY: &str = ".curva.va.table.heading";
/// Whether a table has its totals line: `0` for off. A table without the key has one.
pub const TOTALS_KEY: &str = ".curva.va.table.totals";
/// Whether a table groups its objects of one size into one row: `1` for on.
pub const GROUP_KEY: &str = ".curva.va.table.group";

/// Where a table's new lines go: the words, the rows of its heading and totals, and the widths of
/// its columns, which are worked out only when the words change.
struct TableUpdate {
    index: usize,
    words: String,
    columns: Vec<Column>,
    heading_rows: usize,
    total_rows: usize,
}

impl Document {
    /// Brings each table's lines up to date with the objects of its kind, and writes only a table
    /// whose lines, heading or totals changed. A text with no table mark is left alone.
    pub(crate) fn refresh_schedules(&mut self) {
        BUILDS.with(|builds| builds.set(builds.get() + 1));
        let updates: Vec<TableUpdate> = self
            .state
            .objects
            .iter()
            .enumerate()
            .filter_map(|(index, object)| self.table_update(index, object))
            .collect();
        for update in updates {
            let object = Arc::make_mut(&mut self.state.objects[update.index]);
            if let Shape::Annotation(Annotation::Text(text)) = &mut object.shape {
                text.content = update.words;
                text.columns = update.columns;
                text.heading_rows = update.heading_rows;
                text.total_rows = update.total_rows;
            }
        }
    }

    /// Runs several edits as one: the tables are brought up to date once, when the last of them is
    /// made, and only if one of them touched a table.
    pub fn batch_edits<R>(&mut self, edits: impl FnOnce(&mut Document) -> R) -> R {
        let outer = std::mem::replace(&mut self.schedules_held, true);
        let before = self.state.clone();
        let result = edits(self);
        self.schedules_held = outer;
        if !outer && self.tables_changed(&before) {
            self.refresh_schedules();
        }
        result
    }

    /// Brings the tables up to date after a change from `before`, unless a batch is holding them.
    pub(crate) fn refresh_tables_for(&mut self, before: &crate::State) {
        if !self.schedules_held && self.tables_changed(before) {
            self.refresh_schedules();
        }
    }

    /// Whether a change from `before` touches a table: a table's own text, an object of a kind a
    /// table lists, or a level. Only then are the tables brought up to date.
    #[must_use]
    pub(crate) fn tables_changed(&self, before: &crate::State) -> bool {
        let is_table =
            |object: &std::sync::Arc<crate::Object>| object.user_text.contains_key(TABLE_KEY);
        let kinds: std::collections::BTreeSet<String> = self
            .state
            .objects
            .iter()
            .filter(|object| is_table(*object))
            .flat_map(|object| types_of(object.user_text.get(KINDS_KEY).map_or("", String::as_str)))
            .collect();
        if kinds.is_empty() && !before.objects.iter().any(is_table) {
            return false;
        }
        if self.state.levels != before.levels {
            return true;
        }
        let relevant = |object: &std::sync::Arc<crate::Object>| {
            is_table(object)
                || matches!(&object.shape, Shape::Opo(opo) if kinds.contains(&opo.opo_type))
        };
        let earlier: std::collections::HashMap<u64, &std::sync::Arc<crate::Object>> = before
            .objects
            .iter()
            .map(|object| (object.id, object))
            .collect();
        let now: std::collections::HashSet<u64> =
            self.state.objects.iter().map(|object| object.id).collect();
        self.state.objects.iter().any(|object| {
            relevant(object)
                && earlier
                    .get(&object.id)
                    .is_none_or(|old| !Arc::ptr_eq(old, object))
        }) || before
            .objects
            .iter()
            .any(|object| relevant(object) && !now.contains(&object.id))
    }

    /// The update for the table at `index`, when its lines changed; None when it is up to date or
    /// is not a table.
    fn table_update(&self, index: usize, object: &crate::Object) -> Option<TableUpdate> {
        if !object.user_text.contains_key(TABLE_KEY) {
            return None;
        }
        let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
            return None;
        };
        let settings = Settings::of(&object.user_text)?;
        let table = lines(self, &settings);
        let words = joined(&table.cells);
        if text.content == words
            && text.heading_rows == table.heading_rows
            && text.total_rows == table.total_rows
            && !text.columns.is_empty()
        {
            return None;
        }
        let aligns: Vec<TextAlign> = chosen(settings.schedule, settings.list)
            .iter()
            .map(|field| field.align)
            .collect();
        let columns = columns(&words, &aligns, text.font.as_deref(), text.height);
        Some(TableUpdate {
            index,
            words,
            columns,
            heading_rows: table.heading_rows,
            total_rows: table.total_rows,
        })
    }
}

#[cfg(test)]
mod tests;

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
}
