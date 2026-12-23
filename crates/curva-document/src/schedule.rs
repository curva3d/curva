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
use std::collections::HashMap;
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

/// What a schedule shows of its rows: the level it lists, and the column they are sorted by.
#[derive(Clone, Copy, Debug, Default)]
pub struct View<'a> {
    /// The level listed, by name; empty for every level.
    pub level: &'a str,
    /// The column the rows are sorted by; empty for none.
    pub sort: &'a str,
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
        _ => "Slab",
    }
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
        _ => String::new(),
    }
}

/// One cell of a slab's row: its value for a column. Its area is its footprint's, from its boundary.
fn slab_cell(opo: &OpoObject, per_unit: f64, key: &str) -> String {
    let footprint = opo
        .inputs
        .get(BOUNDARY)
        .map(|outline| area_m2(outline, per_unit));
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
                "slabs" => slab_cell(opo, per_unit, field.key),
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
    let mut rows: Vec<Vec<String>> = doc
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
    if view.group {
        rows = grouped(fields, rows);
    }
    if let Some(at) = fields.iter().position(|field| field.key == view.sort) {
        rows.sort_by(|a, b| compare_cells(&a[at], &b[at]));
    }
    rows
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
            "area" | "volume" | "gross" | "net" => {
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

/// The text of a schedule and the rows its text has for its heading and totals: its heading when
/// `heading` is set, its rows, then a totals line when `totals` is set and there are rows.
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
    let fields = chosen(schedule, list);
    let types = types_of(kinds);
    let rows = rows(doc, &types, schedule, &fields, view);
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
    lines.extend(rows.iter().map(|cells| cells.join("\t")));
    let total_rows = usize::from(totals && !rows.is_empty());
    if total_rows == 1 {
        lines.push(totals_row(&fields, &rows).join("\t"));
    }
    (lines.join("\n"), usize::from(heading), total_rows)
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

/// Where a table's new lines and their heading and totals go: the words, the rows of the heading
/// and of the totals, and the widths of the columns, which are worked out only when the words change.
struct TableUpdate {
    index: usize,
    words: String,
    columns: Vec<Column>,
    heading_rows: usize,
    total_rows: usize,
}

impl Document {
    /// Brings each table's lines up to date with the objects of its kind, and writes only a table
    /// whose lines, heading or totals changed. A table with no schedule name is left alone.
    pub(crate) fn refresh_schedules(&mut self) {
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

    /// The update for the table at `index`, when its lines changed; None when it is up to date or
    /// is not a schedule.
    fn table_update(&self, index: usize, object: &crate::Object) -> Option<TableUpdate> {
        let user_text = &object.user_text;
        if !user_text.contains_key(TABLE_KEY) {
            return None;
        }
        let name = user_text.get(SCHEDULE_KEY)?;
        let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
            return None;
        };
        let text_of = |key: &str| user_text.get(key).map_or("", String::as_str);
        let list = user_text
            .get(FIELDS_KEY)
            .map_or(default_fields(name), String::as_str);
        let view = View {
            level: text_of(LEVEL_FILTER_KEY),
            sort: text_of(SORT_KEY),
            group: text_of(GROUP_KEY) == "1",
        };
        let heading = text_of(HEADING_KEY) == "1";
        let totals = user_text.get(TOTALS_KEY).is_none_or(|v| v != "0");
        let (words, heading_rows, total_rows) =
            words(self, text_of(KINDS_KEY), name, list, heading, totals, &view);
        if text.content == words
            && text.heading_rows == heading_rows
            && text.total_rows == total_rows
            && !text.columns.is_empty()
        {
            return None;
        }
        let aligns: Vec<TextAlign> = chosen(name, list).iter().map(|f| f.align).collect();
        let columns = columns(&words, &aligns, text.font.as_deref(), text.height);
        Some(TableUpdate {
            index,
            words,
            columns,
            heading_rows,
            total_rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{View, chosen, compare_cells, types_of, words};
    use crate::Document;

    #[test]
    fn the_default_openings_columns_are_in_the_list_and_keep_their_order() {
        let fields = chosen("doors", super::OPENING_DEFAULT);
        let keys: Vec<&str> = fields.iter().map(|field| field.key).collect();
        assert_eq!(keys, ["name", "number", "width", "height", "count"]);
    }

    #[test]
    fn a_column_the_schedule_does_not_offer_is_left_out() {
        let fields = chosen("doors", "name,volume,count");
        let keys: Vec<&str> = fields.iter().map(|field| field.key).collect();
        assert_eq!(keys, ["name", "count"]);
    }

    #[test]
    fn the_types_of_a_kind_are_read_from_its_pairs() {
        assert_eq!(types_of("Doors=door-single-swing"), ["door-single-swing"]);
    }

    #[test]
    fn numbers_compare_by_their_value_not_their_text() {
        assert_eq!(compare_cells("9", "10"), std::cmp::Ordering::Less);
        assert_eq!(compare_cells("abc", "abd"), std::cmp::Ordering::Less);
    }

    #[test]
    fn an_empty_model_has_only_its_heading_and_no_totals() {
        let doc = Document::default();
        let (text, heading, totals) = words(
            &doc,
            "",
            "doors",
            super::OPENING_DEFAULT,
            true,
            true,
            &View::default(),
        );
        assert_eq!(text, "Name\tNumber\tWidth (mm)\tHeight (mm)\tCount");
        assert_eq!((heading, totals), (1, 0));
    }
}
