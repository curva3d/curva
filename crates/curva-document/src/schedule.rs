//! Schedules: a table that lists one kind of object, one row each, with the columns chosen for it.
//! Rows that are the same in every shown column except Tag and Count become one row, with a count.
//! A schedule's text is laid out like a summary's, one line a row and tabs between the cells, so the
//! screen, sheet, print and file export draw it the same way. The kind's object types are kept with
//! the table, as a summary keeps its kinds, so a refresh needs nothing from the commands.

use crate::annotation::{Annotation, Column, TextAlign};
use crate::opo::{BOUNDARY, OpoObject, PATH};
use crate::quantities::{sloped_area_m2, wall_figures};
use crate::spaces::{
    HEIGHT_KEY, LEVEL_KEY, NAME_KEY, OUTLINE_KEY, area, m2_text, metres, square_metres,
};
use crate::{Document, Shape};
use curva_kernel::{Point, font_bytes};
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::collections::HashMap;

/// The user text key a schedule keeps its name under: `doors`, `windows` or `spaces`. A table
/// without it is a summary.
pub const SCHEDULE_KEY: &str = ".curva.va.table.schedule";
/// The user text key a schedule keeps its chosen columns under, in order, `,` apart.
pub const FIELDS_KEY: &str = ".curva.va.table.fields";

/// A column a schedule can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// The key the column is kept under.
    pub key: &'static str,
    /// The column's heading, with its unit in brackets when it has one.
    pub title: &'static str,
    /// How its cells line up: words left, numbers right.
    pub align: TextAlign,
}

/// The columns a door or window schedule can show, in their usual order.
pub const OPENING_FIELDS: [Field; 7] = [
    Field {
        key: "tag",
        title: "Tag",
        align: TextAlign::Left,
    },
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "width",
        title: "Width (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "height",
        title: "Height (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "sill",
        title: "Sill (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "level",
        title: "Level",
        align: TextAlign::Left,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a space schedule can show, in their usual order. A space has no number yet, so none
/// is offered.
pub const SPACE_FIELDS: [Field; 5] = [
    Field {
        key: "name",
        title: "Name",
        align: TextAlign::Left,
    },
    Field {
        key: "level",
        title: "Level",
        align: TextAlign::Left,
    },
    Field {
        key: "area",
        title: "Area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "height",
        title: "Height (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new door or window schedule shows, until the user changes them.
pub const OPENING_DEFAULT: &str = "tag,width,height,count";
/// The columns a new space schedule shows, until the user changes them.
pub const SPACE_DEFAULT: &str = "name,level,area,count";

/// The columns a wall schedule can show, in their usual order. Lengths are in metres, sizes in
/// millimetres, areas in square metres and volumes in cubic metres; the units are in the headings.
pub const WALL_FIELDS: [Field; 8] = [
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "length",
        title: "Length (m)",
        align: TextAlign::Right,
    },
    Field {
        key: "height",
        title: "Height (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "thickness",
        title: "Thickness (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "gross",
        title: "Gross area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "net",
        title: "Net area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume (m3)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new wall schedule shows, until the user changes them.
pub const WALL_DEFAULT: &str = "style,length,height,gross,net,count";

/// The columns a column or beam schedule can show, in their usual order. Sizes are the section's
/// width and depth in millimetres, lengths are in metres.
pub const MEMBER_FIELDS: [Field; 5] = [
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "size",
        title: "Size (mm)",
        align: TextAlign::Left,
    },
    Field {
        key: "length",
        title: "Length (m)",
        align: TextAlign::Right,
    },
    Field {
        key: "level",
        title: "Level",
        align: TextAlign::Left,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new column or beam schedule shows, until the user changes them.
pub const MEMBER_DEFAULT: &str = "style,size,length,count";

/// The columns a slab or roof schedule can show, in their usual order. Thickness is in millimetres,
/// areas in square metres and volumes in cubic metres. A roof's area is its plan footprint.
pub const SLAB_FIELDS: [Field; 5] = [
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "thickness",
        title: "Thickness (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "area",
        title: "Area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume (m3)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a roof schedule can show, in their usual order. The roof area is the sloped surface;
/// the plan area is the footprint it stands on.
pub const ROOF_FIELDS: [Field; 6] = [
    Field {
        key: "style",
        title: "Style",
        align: TextAlign::Left,
    },
    Field {
        key: "thickness",
        title: "Thickness (mm)",
        align: TextAlign::Right,
    },
    Field {
        key: "roof_area",
        title: "Roof area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "plan_area",
        title: "Plan area (m2)",
        align: TextAlign::Right,
    },
    Field {
        key: "volume",
        title: "Volume (m3)",
        align: TextAlign::Right,
    },
    Field {
        key: "count",
        title: "Count",
        align: TextAlign::Right,
    },
];

/// The columns a new roof schedule shows, until the user changes them.
pub const ROOF_DEFAULT: &str = "style,thickness,roof_area,volume,count";

/// The columns a new slab or roof schedule shows, until the user changes them.
pub const SLAB_DEFAULT: &str = "style,thickness,area,count";

/// The columns a schedule of this name can show; none for a name that is not a schedule.
#[must_use]
pub fn fields_of(schedule: &str) -> &'static [Field] {
    match schedule {
        "doors" | "windows" => &OPENING_FIELDS,
        "spaces" => &SPACE_FIELDS,
        "walls" => &WALL_FIELDS,
        "columns" | "beams" => &MEMBER_FIELDS,
        "slabs" => &SLAB_FIELDS,
        "roofs" => &ROOF_FIELDS,
        _ => &[],
    }
}

/// The columns a schedule of this name shows when it is made.
#[must_use]
pub fn default_fields(schedule: &str) -> &'static str {
    match schedule {
        "spaces" => SPACE_DEFAULT,
        "walls" => WALL_DEFAULT,
        "columns" | "beams" => MEMBER_DEFAULT,
        "slabs" => SLAB_DEFAULT,
        "roofs" => ROOF_DEFAULT,
        _ => OPENING_DEFAULT,
    }
}

/// The columns of a schedule that its list `key,key` chooses, in the list's order. A key the
/// schedule does not offer is left out.
#[must_use]
pub fn chosen(schedule: &str, list: &str) -> Vec<&'static Field> {
    let all = fields_of(schedule);
    list.split(',')
        .filter_map(|key| all.iter().find(|field| field.key == key))
        .collect()
}

/// The object types a schedule's kinds name: `Doors=door-single-swing` gives `door-single-swing`.
#[must_use]
pub fn types_of(kinds: &str) -> Vec<String> {
    kinds
        .split(';')
        .filter_map(|pair| pair.split_once('='))
        .map(|(_, kind)| kind.to_owned())
        .collect()
}

/// The first of a value's names that holds a number, in millimetres, as its text with no
/// decimals: a value kept in metres reads `900`.
fn millimetres_of(values: &Map<String, Value>, names: &[&str]) -> String {
    names
        .iter()
        .find_map(|name| values.get(*name).and_then(Value::as_f64))
        .map_or_else(String::new, |metres| format!("{:.0}", metres * 1000.0))
}

/// One cell of an opening's row: an object's value for a column.
fn opening_cell(
    doc: &Document,
    name: &str,
    values: &Map<String, Value>,
    level: Option<u64>,
    key: &str,
) -> String {
    match key {
        "tag" => name.to_owned(),
        "style" => values
            .get("style")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        "width" => millimetres_of(values, &["nominal_width", "width"]),
        "height" => millimetres_of(values, &["nominal_height", "height"]),
        "sill" => millimetres_of(values, &["sill_height"]),
        "level" => level
            .and_then(|id| doc.state().levels.get(id))
            .map_or_else(String::new, |found| found.name.clone()),
        _ => String::new(),
    }
}

/// The user text keys a table keeps its view under: the level it lists, and how it groups its rows.
pub const LEVEL_FILTER_KEY: &str = ".curva.va.table.level";
/// See [`LEVEL_FILTER_KEY`].
pub const GROUP_KEY: &str = ".curva.va.table.group";

/// What a schedule shows of its rows: the level it lists (`""` for the whole model), how its rows
/// are grouped (`style`, `level`, or `""` for none), and the column they are sorted by (`""`).
#[derive(Clone, Copy, Debug, Default)]
pub struct View<'a> {
    /// The level listed, by name; empty for every level.
    pub level: &'a str,
    /// How the rows are grouped: `style`, `level`, or empty for none.
    pub group: &'a str,
    /// The column the rows are sorted by, within their groups; empty for none.
    pub sort: &'a str,
}

/// One object's row before its cells are joined: its name, its level and style, and its cells.
struct Entry {
    name: String,
    level: String,
    style: String,
    cells: Vec<String>,
}

/// A row once its objects are joined: its group's label, and its cells.
pub type Row = (String, Vec<String>);

/// The objects that one schedule row stands for: the first object's cells, every object's tag,
/// its group's label, and how many objects it is.
struct Group {
    label: String,
    cells: Vec<String>,
    tags: Vec<String>,
    count: usize,
}

/// The name of a level, or nothing when there is none.
fn level_name(doc: &Document, level: Option<u64>) -> String {
    level
        .and_then(|id| doc.state().levels.get(id))
        .map_or_else(String::new, |found| found.name.clone())
}

/// The style an object's values name, or nothing when it has none.
fn style_of(values: &Map<String, Value>) -> String {
    values
        .get("style")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The label of the group an entry falls in, by how the rows are grouped.
fn group_label(group: &str, entry: &Entry) -> String {
    match group {
        "style" => entry.style.clone(),
        "level" => entry.level.clone(),
        _ => String::new(),
    }
}

/// The rows of a schedule from its entries. Entries on the view's level that are the same in every
/// shown column except Tag and Count, and in their group, become one row: its tags listed `D1, D2`
/// and its count how many there are. Rows are in their group's order, then by level when a Level
/// column is shown.
fn joined(fields: &[&Field], entries: Vec<Entry>, view: &View<'_>) -> Vec<Row> {
    let mut groups: Vec<Group> = Vec::new();
    let mut index: HashMap<Vec<String>, usize> = HashMap::new();
    for entry in entries {
        if !view.level.is_empty() && entry.level != view.level {
            continue;
        }
        let label = group_label(view.group, &entry);
        let mut key = vec![label.clone()];
        key.extend(
            fields
                .iter()
                .zip(&entry.cells)
                .filter(|(field, _)| field.key != "tag" && field.key != "count")
                .map(|(_, cell)| cell.clone()),
        );
        match index.get(&key) {
            Some(&at) => {
                groups[at].tags.push(entry.name);
                groups[at].count += 1;
            }
            None => {
                index.insert(key, groups.len());
                groups.push(Group {
                    label,
                    cells: entry.cells,
                    tags: vec![entry.name],
                    count: 1,
                });
            }
        }
    }
    let mut rows: Vec<Row> = groups
        .into_iter()
        .map(|group| {
            let cells = fields
                .iter()
                .zip(group.cells)
                .map(|(field, cell)| match field.key {
                    "tag" => group
                        .tags
                        .iter()
                        .filter(|tag| !tag.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", "),
                    "count" => group.count.to_string(),
                    _ => cell,
                })
                .collect();
            (group.label, cells)
        })
        .collect();
    let level_at = fields.iter().position(|field| field.key == "level");
    rows.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| level_at.map_or(Ordering::Equal, |at| a.1[at].cmp(&b.1[at])))
    });
    rows
}

/// The rows of a door or window schedule: one entry per object of its types.
#[must_use]
pub fn opening_rows(
    doc: &Document,
    types: &[String],
    fields: &[&Field],
    view: &View<'_>,
) -> Vec<Row> {
    let entries = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if types.iter().any(|kind| *kind == opo.opo_type) => {
                let level = opo.level.as_ref().map(|on| on.id);
                let cells = fields
                    .iter()
                    .map(|field| opening_cell(doc, &object.name, &opo.values, level, field.key))
                    .collect();
                Some(Entry {
                    name: object.name.clone(),
                    level: level_name(doc, level),
                    style: style_of(&opo.values),
                    cells,
                })
            }
            _ => None,
        })
        .collect();
    joined(fields, entries, view)
}

/// What a space's label keeps, as the cells of its row need it.
struct Space<'a> {
    name: &'a str,
    level: &'a str,
    height: &'a str,
    outline: Vec<Point>,
}

/// One cell of a space's row: its value for a column.
fn space_cell(space: &Space<'_>, per_unit: f64, key: &str) -> String {
    match key {
        "name" => space.name.to_owned(),
        "level" => space.level.to_owned(),
        "area" => m2_text(square_metres(area(&space.outline), per_unit))
            .trim_end_matches(" m2")
            .to_owned(),
        "height" => space
            .height
            .parse::<f64>()
            .ok()
            .map_or_else(String::new, |units| format!("{:.0}", units * per_unit)),
        _ => String::new(),
    }
}

/// The rows of a space schedule: one entry per space, with its name, level, area and height.
#[must_use]
pub fn space_rows(doc: &Document, fields: &[&Field], view: &View<'_>) -> Vec<Row> {
    let per_unit = doc.state().unit.millimetres();
    let entries = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| {
            let Shape::Annotation(Annotation::Text(_)) = &object.shape else {
                return None;
            };
            let outline_id: u64 = object.user_text.get(OUTLINE_KEY)?.parse().ok()?;
            let outline: Vec<Point> = doc
                .state()
                .objects
                .iter()
                .find(|s| s.id == outline_id)
                .and_then(|s| s.shape.curve())
                .and_then(|curve| curve.sample().ok())?;
            let text = |key: &str| object.user_text.get(key).map_or("", String::as_str);
            let space = Space {
                name: text(NAME_KEY),
                level: text(LEVEL_KEY),
                height: text(HEIGHT_KEY),
                outline,
            };
            let cells = fields
                .iter()
                .map(|field| space_cell(&space, per_unit, field.key))
                .collect();
            Some(Entry {
                name: String::new(),
                level: space.level.to_owned(),
                style: String::new(),
                cells,
            })
        })
        .collect();
    joined(fields, entries, view)
}

/// The user text key a schedule keeps the column its rows are sorted by under, `""` for none.
pub const SORT_KEY: &str = ".curva.va.table.sort";

/// Two cells in order: numbers by their value, so `9` comes before `10`, and words by their text.
#[must_use]
pub fn compare_cells(a: &str, b: &str) -> Ordering {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => x.total_cmp(&y),
        _ => a.cmp(b),
    }
}

/// Sorts a schedule's rows by the column `sort` names, if the schedule shows it. The sort is stable,
/// so rows that match keep their order.
pub fn sort_rows(rows: &mut [Vec<String>], fields: &[&Field], sort: &str) {
    if let Some(at) = fields.iter().position(|field| field.key == sort) {
        rows.sort_by(|a, b| compare_cells(&a[at], &b[at]));
    }
}

/// The text of a schedule: its heading when `heading` is set, then its rows, with a line above each
/// group's rows when the view groups them.
#[must_use]
pub fn words(
    doc: &Document,
    kinds: &str,
    schedule: &str,
    list: &str,
    heading: bool,
    view: &View<'_>,
) -> String {
    let fields = chosen(schedule, list);
    let mut lines = Vec::new();
    if heading {
        lines.push(
            fields
                .iter()
                .map(|field| field.title)
                .collect::<Vec<_>>()
                .join("\t"),
        );
    }
    let types = types_of(kinds);
    let mut rows = match schedule {
        "spaces" => space_rows(doc, &fields, view),
        "walls" => wall_rows(doc, &types, &fields, view),
        "columns" | "beams" => member_rows(doc, &types, &fields, view),
        "slabs" | "roofs" => slab_rows(doc, &types, &fields, view),
        _ => opening_rows(doc, &types, &fields, view),
    };
    if let Some(at) = fields.iter().position(|field| field.key == view.sort) {
        rows.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| compare_cells(&a.1[at], &b.1[at]))
        });
    }
    let mut last: Option<String> = None;
    for (label, cells) in &rows {
        if !view.group.is_empty() && last.as_deref() != Some(label.as_str()) {
            let shown = if label.is_empty() {
                "None"
            } else {
                label.as_str()
            };
            lines.push(format!(
                "{shown}{}",
                "\t".repeat(fields.len().saturating_sub(1))
            ));
            last = Some(label.clone());
        }
        lines.push(cells.join("\t"));
    }
    lines.join("\n")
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

#[cfg(test)]
mod tests {
    use super::{OPENING_DEFAULT, chosen, types_of};

    #[test]
    fn the_default_openings_columns_are_in_the_list_and_keep_their_order() {
        let fields = chosen("doors", OPENING_DEFAULT);
        let keys: Vec<&str> = fields.iter().map(|field| field.key).collect();
        assert_eq!(keys, ["tag", "width", "height", "count"]);
    }

    #[test]
    fn a_column_the_schedule_does_not_offer_is_left_out() {
        let fields = chosen("doors", "tag,volume,count");
        let keys: Vec<&str> = fields.iter().map(|field| field.key).collect();
        assert_eq!(keys, ["tag", "count"]);
    }

    #[test]
    fn the_types_of_a_kind_are_read_from_its_pairs() {
        assert_eq!(types_of("Doors=door-single-swing"), ["door-single-swing"]);
    }
}

/// The length of a member's or wall's path in metres: the sum of its segments.
fn path_length_m(opo: &OpoObject, per_unit: f64) -> Option<f64> {
    let path = opo.inputs.get(PATH)?;
    let units: f64 = path
        .windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum();
    Some(metres(units, per_unit))
}

/// The thickness of a wall, slab or roof in metres: the sum of its layers' thicknesses.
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
fn openings_m2(doc: &Document, wall: u64) -> f64 {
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

/// The first of a value's names that holds a number.
fn first_number(values: &Map<String, Value>, names: &[&str]) -> Option<f64> {
    names
        .iter()
        .find_map(|name| values.get(*name).and_then(Value::as_f64))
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
        "style" => opo
            .values
            .get("style")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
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

/// The rows of a wall schedule: one entry per wall of its types.
#[must_use]
pub fn wall_rows(doc: &Document, types: &[String], fields: &[&Field], view: &View<'_>) -> Vec<Row> {
    let per_unit = doc.state().unit.millimetres();
    let entries = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if types.iter().any(|kind| *kind == opo.opo_type) => {
                let cells = fields
                    .iter()
                    .map(|field| wall_cell(doc, object.id, opo, per_unit, field.key))
                    .collect();
                Some(Entry {
                    name: String::new(),
                    level: level_name(doc, opo.level.as_ref().map(|on| on.id)),
                    style: style_of(&opo.values),
                    cells,
                })
            }
            _ => None,
        })
        .collect();
    joined(fields, entries, view)
}

/// One cell of a column's or beam's row: its value for a column.
fn member_cell(doc: &Document, opo: &OpoObject, per_unit: f64, key: &str) -> String {
    let width = first_number(&opo.values, &["width"]);
    let depth = first_number(&opo.values, &["depth"]);
    match key {
        "style" => opo
            .values
            .get("style")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        "size" => width.zip(depth).map_or_else(String::new, |(w, d)| {
            format!("{:.0} x {:.0}", w * 1000.0, d * 1000.0)
        }),
        "length" => path_length_m(opo, per_unit).map_or_else(String::new, |m| format!("{m:.3}")),
        "level" => opo
            .level
            .as_ref()
            .and_then(|on| doc.state().levels.get(on.id))
            .map_or_else(String::new, |found| found.name.clone()),
        _ => String::new(),
    }
}

/// The rows of a column or beam schedule: one entry per member of its types.
#[must_use]
pub fn member_rows(
    doc: &Document,
    types: &[String],
    fields: &[&Field],
    view: &View<'_>,
) -> Vec<Row> {
    let per_unit = doc.state().unit.millimetres();
    let entries = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if types.iter().any(|kind| *kind == opo.opo_type) => {
                let cells = fields
                    .iter()
                    .map(|field| member_cell(doc, opo, per_unit, field.key))
                    .collect();
                Some(Entry {
                    name: String::new(),
                    level: level_name(doc, opo.level.as_ref().map(|on| on.id)),
                    style: style_of(&opo.values),
                    cells,
                })
            }
            _ => None,
        })
        .collect();
    joined(fields, entries, view)
}

/// The area in square metres of a slab's or roof's footprint, from its boundary.
fn footprint_m2(opo: &OpoObject, per_unit: f64) -> Option<f64> {
    let outline = opo.inputs.get(BOUNDARY)?;
    Some(square_metres(area(outline), per_unit))
}

/// One cell of a slab's or roof's row: its value for a column. A roof has a slope; its sloped area
/// and its volume come from that, and a slab's from its footprint.
fn slab_cell(opo: &OpoObject, per_unit: f64, key: &str) -> String {
    let footprint = footprint_m2(opo, per_unit);
    let thickness = layers_thickness_m(&opo.values);
    let slope = first_number(&opo.values, &["slope"]);
    let roof_area = footprint
        .zip(slope)
        .and_then(|(plan, slope)| sloped_area_m2(plan, slope));
    let volume_area = if slope.is_some() {
        roof_area
    } else {
        footprint
    };
    match key {
        "style" => opo
            .values
            .get("style")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        "thickness" => thickness.map_or_else(String::new, |m| format!("{:.0}", m * 1000.0)),
        "area" | "plan_area" => footprint.map_or_else(String::new, |m2| format!("{m2:.2}")),
        "roof_area" => roof_area.map_or_else(String::new, |m2| format!("{m2:.2}")),
        "volume" => volume_area
            .zip(thickness)
            .map_or_else(String::new, |(m2, m)| format!("{:.2}", m2 * m)),
        _ => String::new(),
    }
}

/// The rows of a slab or roof schedule: one entry per object of its types.
#[must_use]
pub fn slab_rows(doc: &Document, types: &[String], fields: &[&Field], view: &View<'_>) -> Vec<Row> {
    let per_unit = doc.state().unit.millimetres();
    let entries = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if types.iter().any(|kind| *kind == opo.opo_type) => {
                let cells = fields
                    .iter()
                    .map(|field| slab_cell(opo, per_unit, field.key))
                    .collect();
                Some(Entry {
                    name: String::new(),
                    level: level_name(doc, opo.level.as_ref().map(|on| on.id)),
                    style: style_of(&opo.values),
                    cells,
                })
            }
            _ => None,
        })
        .collect();
    joined(fields, entries, view)
}

#[cfg(test)]
mod sort_tests {
    use super::{Field, compare_cells, sort_rows};
    use crate::annotation::TextAlign;

    const AREA: Field = Field {
        key: "area",
        title: "Area (m2)",
        align: TextAlign::Right,
    };

    #[test]
    fn numbers_compare_by_their_value_not_their_text() {
        assert_eq!(compare_cells("9", "10"), std::cmp::Ordering::Less);
        assert_eq!(compare_cells("abc", "abd"), std::cmp::Ordering::Less);
    }

    #[test]
    fn rows_sort_by_the_chosen_column_and_keep_equal_rows_in_order() {
        let mut rows = vec![
            vec!["12.00".to_owned(), "a".to_owned()],
            vec!["4.00".to_owned(), "b".to_owned()],
            vec!["12.00".to_owned(), "c".to_owned()],
        ];
        sort_rows(
            &mut rows,
            &[
                &AREA,
                &Field {
                    key: "name",
                    title: "Name",
                    align: TextAlign::Left,
                },
            ],
            "area",
        );
        let order: Vec<&str> = rows.iter().map(|row| row[1].as_str()).collect();
        assert_eq!(order, ["b", "a", "c"]);
    }
}

#[cfg(test)]
mod view_tests {
    use super::{Entry, View, chosen, joined};

    fn entry(level: &str, style: &str) -> Entry {
        Entry {
            name: String::new(),
            level: level.to_owned(),
            style: style.to_owned(),
            cells: vec![style.to_owned(), "1".to_owned()],
        }
    }

    #[test]
    fn a_level_filter_lists_only_that_level_and_joins_rows_of_one_style() {
        let fields = chosen("doors", "style,count");
        let entries = vec![
            entry("L1", "S1"),
            entry("L1", "S1"),
            entry("L2", "S1"),
            entry("L1", "S2"),
        ];
        let rows = joined(
            &fields,
            entries,
            &View {
                level: "L1",
                group: "",
                sort: "",
            },
        );
        let cells: Vec<Vec<String>> = rows.into_iter().map(|(_, cells)| cells).collect();
        assert_eq!(
            cells,
            vec![
                vec!["S1".to_owned(), "2".to_owned()],
                vec!["S2".to_owned(), "1".to_owned()],
            ]
        );
    }

    #[test]
    fn grouping_by_style_keeps_two_styles_apart_even_when_the_shown_columns_match() {
        let fields = chosen("doors", "count");
        let entries = vec![entry("L1", "S1"), entry("L1", "S2"), entry("L1", "S1")];
        let rows = joined(
            &fields,
            entries,
            &View {
                level: "",
                group: "style",
                sort: "",
            },
        );
        let groups: Vec<(String, String)> = rows
            .into_iter()
            .map(|(group, cells)| (group, cells[0].clone()))
            .collect();
        assert_eq!(
            groups,
            vec![
                ("S1".to_owned(), "2".to_owned()),
                ("S2".to_owned(), "1".to_owned())
            ]
        );
    }
}
