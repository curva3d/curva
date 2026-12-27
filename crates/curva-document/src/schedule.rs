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

mod quantities;
use quantities::*;
pub use quantities::{layer_takeoff, openings_m2};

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
    /// The column the rows are sorted by when the first one is the same; empty for none.
    pub then: &'a str,
    /// Only the rows whose cell in a column is a value, as `column=value`; empty for all.
    pub only: &'a str,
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
                _ => opening_cell(doc, opo, field.key),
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
    tagged_rows(doc, types, schedule, fields, view)
        .into_iter()
        .map(|(_, cells)| cells)
        .collect()
}

/// A row, and the id of its object when the row is one object: only such a line can be typed into.
type Tagged = (Option<u64>, Vec<String>);

/// The rows of a schedule, each with the id of its object when it is one.
fn tagged_rows(
    doc: &Document,
    types: &[String],
    schedule: &str,
    fields: &[&Field],
    view: &View<'_>,
) -> Vec<Tagged> {
    let per_unit = doc.state().unit.millimetres();
    if schedule == "rooms" {
        let rooms = room_rows(doc, fields, view, per_unit)
            .into_iter()
            .map(|cells| (None, cells))
            .collect();
        return finish_rows(rooms, fields, view);
    }
    if schedule == "materials" {
        let takeoff = layer_takeoff(doc, &MATERIAL_TYPES, per_unit, view.level);
        let cells = takeoff
            .into_iter()
            .map(|(material, area, volume)| (None, material_cells(fields, material, area, volume)))
            .collect();
        return finish_rows(cells, fields, view);
    }
    let rows: Vec<Tagged> = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if types.iter().any(|kind| *kind == opo.opo_type) => {
                let cells = object_cells(doc, object, opo, schedule, fields, per_unit);
                let level_at = fields.iter().position(|field| field.key == "level");
                let on_view =
                    view.level.is_empty() || level_at.is_some_and(|at| cells[at] == view.level);
                on_view.then_some((Some(object.id), cells))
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
fn finish_rows(mut rows: Vec<Tagged>, fields: &[&Field], view: &View<'_>) -> Vec<Tagged> {
    if let Some((key, value)) = view.only.split_once('=')
        && let Some(at) = fields.iter().position(|field| field.key == key)
    {
        rows.retain(|(_, row)| row[at] == value);
    }
    if view.group {
        rows = grouped(fields, rows);
    }
    let first = fields.iter().position(|field| field.key == view.sort);
    let second = fields.iter().position(|field| field.key == view.then);
    if let Some(at) = first {
        rows.sort_by(|(_, a), (_, b)| {
            let by_first = if view.descending {
                compare_cells(&b[at], &a[at])
            } else {
                compare_cells(&a[at], &b[at])
            };
            by_first.then_with(|| match second {
                Some(then) => compare_cells(&a[then], &b[then]),
                None => std::cmp::Ordering::Equal,
            })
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
/// nothing to the list. The length, area, volume, gross and net of a group are the sums of its objects.
fn grouped(fields: &[&Field], rows: Vec<Tagged>) -> Vec<Tagged> {
    let count_at = fields.iter().position(|field| field.key == "count");
    let number_at = fields.iter().position(|field| field.key == "number");
    let mut index: HashMap<Vec<String>, usize> = HashMap::new();
    let mut joined: Vec<(
        Option<u64>,
        Vec<String>,
        usize,
        Vec<String>,
        Vec<Vec<String>>,
    )> = Vec::new();
    for (id, row) in rows {
        let key: Vec<String> = fields
            .iter()
            .zip(&row)
            .filter(|(field, _)| !matches!(field.key, "name" | "number" | "count"))
            .map(|(_, cell)| cell.clone())
            .collect();
        let at = *index.entry(key).or_insert_with(|| {
            joined.push((id, row.clone(), 0, Vec::new(), Vec::new()));
            joined.len() - 1
        });
        let group = &mut joined[at];
        group.2 += 1;
        if let Some(number) = number_at.map(|n| row[n].as_str()).filter(|n| !n.is_empty()) {
            group.3.push(number.to_owned());
        }
        group.4.push(row);
    }
    joined
        .into_iter()
        .map(|(id, mut cells, count, numbers, members)| {
            // The group's length, area, volume, gross and net are the sums of its objects.
            let subtotals = totals_row(fields, &members);
            for (at, field) in fields.iter().enumerate() {
                if matches!(field.key, "length" | "area" | "volume" | "gross" | "net") {
                    cells[at] = subtotals[at].clone();
                }
            }
            if let Some(at) = number_at {
                cells[at] = numbers.join(", ");
            }
            if let Some(at) = count_at {
                cells[at] = count.to_string();
            }
            // A group of one object is that object's line, so it can still be typed into.
            (if count == 1 { id } else { None }, cells)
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

/// The totals line of a schedule's rows: the sum of their counts, and the sum of each length, area
/// and volume column (a grouped row's cells already hold its sums). Its first cell is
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
                    .filter_map(|row| row[at].parse::<f64>().ok())
                    .sum();
                // Lengths in metres to three places, as the column shows them; the rest to two.
                let places = if field.key == "length" { 3 } else { 2 };
                format!("{sum:.places$}")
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
    /// The headings a table gives its columns by hand, as `key=heading` lines.
    pub titles: &'a str,
    /// How many rows are left out from the top: a table that carries on a longer one, under its heading.
    pub from: usize,
    /// How many rows the table shows from its first row; zero for all of them.
    pub rows: usize,
    /// The widths the table's columns are set to by hand, one for each shown column; empty if none.
    pub widths: Vec<Option<f64>>,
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
            from: text_of(marks, FROM_KEY).parse().unwrap_or(0),
            rows: text_of(marks, PAGE_ROWS_KEY).parse().unwrap_or(0),
            widths: match text_of(marks, WIDTHS_KEY) {
                "" => Vec::new(),
                text => text
                    .split(',')
                    .map(|width| width.parse::<f64>().ok())
                    .collect(),
            },
            titles: text_of(marks, TITLES_KEY),
            view: View {
                level: text_of(marks, LEVEL_FILTER_KEY),
                sort: text_of(marks, SORT_KEY),
                descending: text_of(marks, SORT_DESC_KEY) == "1",
                group: text_of(marks, GROUP_KEY) == "1",
                then: text_of(marks, THEN_KEY),
                only: text_of(marks, ONLY_KEY),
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
    /// The object each data line is, in order; none for a line that joins several.
    pub objects: Vec<Option<u64>>,
}

/// The lines of a table as the document has them. The drawn table and the CSV file both read
/// these cells, so the numbers in one are the numbers in the other.
#[must_use]
pub fn lines(doc: &Document, settings: &Settings<'_>) -> Lines {
    let fields = chosen(settings.schedule, settings.list);
    let types = types_of(settings.kinds);
    let rows = tagged_rows(doc, &types, settings.schedule, &fields, &settings.view);
    let heading_rows = usize::from(settings.heading);
    let everything: Vec<Vec<String>> = rows.iter().map(|(_, cells)| cells.clone()).collect();
    let shown: Vec<Tagged> = rows
        .into_iter()
        .skip(settings.from)
        .take(if settings.rows == 0 {
            usize::MAX
        } else {
            settings.rows
        })
        .collect();
    let objects: Vec<Option<u64>> = shown.iter().map(|(id, _)| *id).collect();
    let shown: Vec<Vec<String>> = shown.into_iter().map(|(_, cells)| cells).collect();
    // Only the last part of a table shows its totals line, and it sums the whole table.
    let last = settings.from + shown.len() >= everything.len();
    let total_rows = usize::from(settings.totals && last && !everything.is_empty());
    let totals_line = (total_rows == 1).then(|| totals_row(&fields, &everything));
    let mut cells: Vec<Vec<String>> = Vec::new();
    if settings.heading {
        cells.push(
            fields
                .iter()
                .map(|field| title_of(settings.titles, field.key, field.title))
                .collect(),
        );
    }
    cells.extend(shown);
    cells.extend(totals_line);
    Lines {
        cells,
        heading_rows,
        total_rows,
        objects,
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
        from: 0,
        rows: 0,
        widths: Vec::new(),
        titles: "",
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
    let mut settings = Settings::of(marks)?;
    settings.from = doc.continued_start(marks, 0);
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

/// The widths a table's columns were given by hand, in the model's unit, comma separated; a blank
/// one is worked out from the words.
pub const WIDTHS_KEY: &str = ".curva.va.table.widths";
/// The alignments a table's columns were given by hand, `L`, `C` or `R` each, comma separated.
pub const ALIGNS_KEY: &str = ".curva.va.table.aligns";

fn align_letter(align: &TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "L",
        TextAlign::Centre => "C",
        TextAlign::Right => "R",
    }
}

/// The second column a table's rows are sorted by.
pub const THEN_KEY: &str = ".curva.va.table.sort2";
/// The rows a table lists only where a column is a value, as `column=value`.
pub const ONLY_KEY: &str = ".curva.va.table.only";
/// The headings a table gives its columns by hand, one `key=heading` line each.
pub const TITLES_KEY: &str = ".curva.va.table.titles";

/// The heading of the column `key` in a table's titles, or the schedule's own when none is given.
#[must_use]
pub fn title_of(titles: &str, key: &str, default: &str) -> String {
    titles
        .lines()
        .find_map(|line| {
            let (name, title) = line.split_once('=')?;
            (name == key && !title.is_empty()).then(|| title.to_owned())
        })
        .unwrap_or_else(|| default.to_owned())
}

/// A column of a table as its Properties show it: its heading, whether it is shown, and its width
/// and alignment in the table (zero width when hidden).
#[derive(Clone, Debug)]
pub struct TableColumn {
    /// The column's key.
    pub key: String,
    /// The heading the table shows.
    pub title: String,
    /// Whether the table shows the column.
    pub shown: bool,
    /// The column's width in the model's unit.
    pub width: f64,
    /// The column's alignment.
    pub align: TextAlign,
}

/// How many rows a table leaves out from the top of its schedule; empty or 0 for none.
pub const FROM_KEY: &str = ".curva.va.table.from";

/// The reasons a table cell cannot be typed into, as locale keys.
pub const CELL_WORKED_OUT: &str = "ui.table.cell.worked_out";
pub const CELL_JOINED: &str = "ui.table.cell.joined";

/// How many rows a table shows on its sheet, from its first row; empty or 0 for all of them.
pub const PAGE_ROWS_KEY: &str = ".curva.va.table.rows";

/// The table this one carries on from, on another sheet: its id. The rows it shows start after the
/// last row that table shows.
pub const CONTINUES_KEY: &str = ".curva.va.table.continues";
/// The columns a table has hidden, each as `place@key`: the place it had in its list, so that showing
/// it puts it back there.
pub const HIDDEN_KEY: &str = ".curva.va.table.hidden";

/// The list of columns with `key` hidden (or shown again), and the hidden text that goes with it.
#[must_use]
pub fn hidden_list(list: &str, hidden: &str, key: &str, hide: bool) -> (String, String) {
    let mut fields: Vec<String> = list
        .split(',')
        .filter(|field| !field.is_empty())
        .map(str::to_owned)
        .collect();
    let mut gone: Vec<(usize, String)> = hidden
        .split(',')
        .filter_map(|entry| {
            let (place, name) = entry.split_once('@')?;
            Some((place.parse().ok()?, name.to_owned()))
        })
        .collect();
    if hide {
        if let Some(at) = fields.iter().position(|field| field == key) {
            fields.remove(at);
            gone.push((at, key.to_owned()));
        }
    } else if let Some(at) = gone.iter().position(|(_, name)| name == key) {
        let (place, name) = gone.remove(at);
        fields.insert(place.min(fields.len()), name);
    }
    let hidden_text: Vec<String> = gone
        .iter()
        .map(|(place, name)| format!("{place}@{name}"))
        .collect();
    (fields.join(","), hidden_text.join(","))
}

/// Puts the widths and alignments a table was given by hand over the worked-out columns.
fn hand_set(columns: &mut [Column], user_text: &BTreeMap<String, String>) {
    if let Some(widths) = user_text.get(WIDTHS_KEY) {
        for (column, width) in columns.iter_mut().zip(widths.split(',')) {
            if let Ok(width) = width.parse::<f64>() {
                column.width = width;
            }
        }
    }
    if let Some(aligns) = user_text.get(ALIGNS_KEY) {
        for (column, letter) in columns.iter_mut().zip(aligns.split(',')) {
            column.align = match letter {
                "L" => TextAlign::Left,
                "C" => TextAlign::Centre,
                "R" => TextAlign::Right,
                _ => continue,
            };
        }
    }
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

/// The edges of a table's grid on its sheet, from [`Document::table_edges`]: the top and bottom edges at
/// each column edge, in model units, and the direction the columns run along.
#[derive(Clone, Debug, PartialEq)]
pub struct TableEdges {
    /// The column edges along the top of the table, from its left.
    pub top: Vec<Point>,
    /// The same column edges along the bottom of its last line.
    pub bottom: Vec<Point>,
    /// The direction the columns run along, of length 1.
    pub across: Point,
    /// The capital height of the text, in model units.
    pub height: f64,
    /// The distance from one line of the table to the next, in model units.
    pub line: f64,
    /// How many lines at the top are the heading row (0 or 1).
    pub heading_rows: usize,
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

/// The lines a cell takes in a column of `width`, measured with `measure` (the width of a text, as
/// the columns of a table are measured): words go on a line while they fit, and a word wider than the
/// column breaks across lines. A column with no width takes its text as one line. The same measure
/// as a table's columns, so a line breaks at the same place on the screen, in the PDF and in DXF.
#[must_use]
pub fn wrap_text(text: &str, width: Option<f64>, measure: &dyn Fn(&str) -> f64) -> Vec<String> {
    let Some(width) = width else {
        return vec![text.to_owned()];
    };
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut rest = word.to_owned();
        loop {
            if line.is_empty() {
                if measure(&rest) <= width {
                    line = rest;
                    break;
                }
                // The longest start of the word that fits, at least one character.
                let chars: Vec<char> = rest.chars().collect();
                let mut fit = 1;
                while fit < chars.len()
                    && measure(&chars[..=fit].iter().collect::<String>()) <= width
                {
                    fit += 1;
                }
                lines.push(chars[..fit].iter().collect());
                rest = chars[fit..].iter().collect();
                if rest.is_empty() {
                    break;
                }
                continue;
            }
            let candidate = format!("{line} {rest}");
            if measure(&candidate) <= width {
                line = candidate;
                break;
            }
            lines.push(std::mem::take(&mut line));
        }
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// The lines of a table with each cell wrapped in its column: a line takes as many lines as its
/// tallest cell, and a cell with fewer leaves the rest of its column empty.
#[must_use]
pub fn wrap_cells(
    cells: &[Vec<String>],
    widths: &[Option<f64>],
    measure: &dyn Fn(&str) -> f64,
) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for line in cells {
        let wrapped: Vec<Vec<String>> = line
            .iter()
            .enumerate()
            .map(|(column, cell)| wrap_text(cell, widths.get(column).copied().flatten(), measure))
            .collect();
        let count = wrapped.iter().map(Vec::len).max().unwrap_or(1);
        for k in 0..count {
            out.push(
                wrapped
                    .iter()
                    .map(|cell| cell.get(k).cloned().unwrap_or_default())
                    .collect(),
            );
        }
    }
    out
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

    /// Makes a table carry on from row `from` of its schedule, under the same heading; 0 for the top.
    pub fn set_table_from(&mut self, id: u64, from: usize) {
        let value = if from == 0 {
            String::new()
        } else {
            from.to_string()
        };
        self.set_user_text(&[id], FROM_KEY, &value);
    }

    /// Hides a column of a table, or shows it again: a hidden column leaves the table's list, and
    /// showing it puts it back in its place.
    pub fn set_table_column_hidden(&mut self, id: u64, key: &str, hide: bool) {
        let Some(object) = self.state.objects.iter().find(|o| o.id == id) else {
            return;
        };
        let Some(schedule) = object.user_text.get(SCHEDULE_KEY).cloned() else {
            return;
        };
        let list = object
            .user_text
            .get(FIELDS_KEY)
            .cloned()
            .unwrap_or_else(|| default_fields(&schedule).to_owned());
        let hidden = object
            .user_text
            .get(HIDDEN_KEY)
            .cloned()
            .unwrap_or_default();
        let (list, hidden) = hidden_list(&list, &hidden, key, hide);
        self.set_user_text(&[id], FIELDS_KEY, &list);
        self.set_user_text(&[id], HIDDEN_KEY, &hidden);
    }

    /// Sets how many rows a table shows on its sheet, from its first row; zero for all of them.
    pub fn set_table_rows(&mut self, id: u64, rows: usize) {
        let value = if rows == 0 {
            String::new()
        } else {
            rows.to_string()
        };
        self.set_user_text(&[id], PAGE_ROWS_KEY, &value);
    }

    /// The row a table starts from: its own, or, when it carries on from another table, the row after
    /// the last row that table shows.
    #[must_use]
    pub fn continued_start(&self, marks: &BTreeMap<String, String>, depth: usize) -> usize {
        let Some(settings) = Settings::of(marks) else {
            return 0;
        };
        match marks
            .get(CONTINUES_KEY)
            .and_then(|id| id.parse::<u64>().ok())
        {
            Some(id) if depth < 16 => self.part_end(id, depth + 1).unwrap_or(settings.from),
            _ => settings.from,
        }
    }

    /// The row after the last row the table `id` shows.
    fn part_end(&self, id: u64, depth: usize) -> Option<usize> {
        let object = self.state.objects.iter().find(|o| o.id == id)?;
        let start = self.continued_start(&object.user_text, depth);
        let mut settings = Settings::of(&object.user_text)?;
        settings.from = start;
        let table = lines(self, &settings);
        Some(
            start
                + table
                    .cells
                    .len()
                    .saturating_sub(table.heading_rows + table.total_rows),
        )
    }

    /// The object a cell of a table is typed into, and the key it is typed into: `name` or `number`.
    /// `line` counts the table's lines as the drawing has them, its heading first. Refused with the
    /// locale key of the reason: the cell is worked out from the model, or its line is several objects.
    pub fn cell_target(
        &self,
        table: u64,
        line: usize,
        column: usize,
    ) -> Result<(u64, &'static str), &'static str> {
        let marks = self
            .state
            .objects
            .iter()
            .find(|o| o.id == table)
            .map(|o| o.user_text.clone())
            .ok_or(CELL_WORKED_OUT)?;
        let mut settings = Settings::of(&marks).ok_or(CELL_WORKED_OUT)?;
        settings.from = self.continued_start(&marks, 0);
        let key = chosen(settings.schedule, settings.list)
            .get(column)
            .map_or("", |field| field.key);
        let table_lines = lines(self, &settings);
        let data = line
            .checked_sub(table_lines.heading_rows)
            .ok_or(CELL_WORKED_OUT)?;
        let found = table_lines.objects.get(data).ok_or(CELL_WORKED_OUT)?;
        let Some(id) = *found else {
            return Err(CELL_JOINED);
        };
        match key {
            "name" => Ok((id, "name")),
            "number" => Ok((id, "number")),
            _ => Err(CELL_WORKED_OUT),
        }
    }

    /// The edges of a table's grid on its sheet, in model units: the column edges along its top (one
    /// more point than it has columns, from its left) and the same edges at its bottom. Its columns
    /// run along `x` from the anchor and its lines hang down along `y`, as `cell_target` reads them.
    #[must_use]
    pub fn table_edges(&self, table: u64) -> Option<TableEdges> {
        let object = self.state.objects.iter().find(|o| o.id == table)?;
        let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
            return None;
        };
        if !object.user_text.contains_key(TABLE_KEY) {
            return None;
        }
        let at = |across: f64, down: f64| -> Point {
            let [ox, oy, oz] = text.origin;
            [
                ox + text.x[0] * across + text.y[0] * down,
                oy + text.x[1] * across + text.y[1] * down,
                oz + text.x[2] * across + text.y[2] * down,
            ]
        };
        let lines = text.content.lines().count().max(1) as f64;
        let top = text.height;
        let bottom = -((lines - 1.0) * crate::annotation::LINE_SPACING * text.height + text.height);
        let mut edges = TableEdges {
            top: vec![at(0.0, top)],
            bottom: vec![at(0.0, bottom)],
            across: text.x,
            height: text.height,
            line: crate::annotation::LINE_SPACING * text.height,
            heading_rows: text.heading_rows,
        };
        let mut across = 0.0;
        for column in &text.columns {
            across += column.width;
            edges.top.push(at(across, top));
            edges.bottom.push(at(across, bottom));
        }
        Some(edges)
    }

    /// The column of a table that a point on its sheet is in, counted from its left, or `None` when the
    /// point is outside the table's width.
    #[must_use]
    pub fn table_column_at(&self, table: u64, at: Point) -> Option<usize> {
        let edges = self.table_edges(table)?;
        let start = *edges.top.first()?;
        let along = |p: Point| -> f64 {
            (0..3).map(|i| (p[i] - start[i]) * edges.across[i]).sum()
        };
        let p = along(at);
        let count = edges.top.len().checked_sub(1)?;
        (0..count).find(|&k| p >= along(edges.top[k]) && p < along(edges.top[k + 1]))
    }

    /// The least width a table's column may be dragged to, in model units: its widest word with the gap
    /// after it, so that no word is split when the cells wrap. Zero when the table is not there.
    #[must_use]
    pub fn table_min_column_width(&self, table: u64, column: usize) -> f64 {
        let Some(object) = self.state.objects.iter().find(|o| o.id == table) else {
            return 0.0;
        };
        let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
            return 0.0;
        };
        let Some(mut settings) = Settings::of(&object.user_text) else {
            return 0.0;
        };
        settings.from = self.continued_start(&object.user_text, 0);
        let bytes = font_bytes(text.font.as_deref());
        let cells = lines(self, &settings).cells;
        let widest = cells
            .iter()
            .filter_map(|row| row.get(column))
            .flat_map(|cell| cell.split_whitespace())
            .map(|word| curva_kernel::text_width(word, &bytes, text.height).unwrap_or(0.0))
            .fold(0.0_f64, f64::max);
        widest + text.height
    }

    /// Types a cell of a table into its object: a name or a number, as `cell_target` allows.
    pub fn set_table_cell(
        &mut self,
        table: u64,
        line: usize,
        column: usize,
        text: &str,
    ) -> Result<(), &'static str> {
        let (id, key) = self.cell_target(table, line, column)?;
        let text = text.trim();
        if key == "name" {
            self.set_object_name(id, text);
        } else {
            self.set_user_text(&[id], NUMBER_KEY, text);
        }
        Ok(())
    }

    /// The columns of a table, each as its Properties show it; empty when `id` is not a table.
    #[must_use]
    pub fn table_columns_of(&self, id: u64) -> Vec<TableColumn> {
        let Some(object) = self.state.objects.iter().find(|o| o.id == id) else {
            return Vec::new();
        };
        let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
            return Vec::new();
        };
        let Some(schedule) = object.user_text.get(SCHEDULE_KEY) else {
            return Vec::new();
        };
        let all = chosen(schedule, default_fields(schedule));
        let list = object
            .user_text
            .get(FIELDS_KEY)
            .map_or(default_fields(schedule), String::as_str);
        let visible = chosen(schedule, list);
        let titles = object.user_text.get(TITLES_KEY).map_or("", String::as_str);
        all.iter()
            .map(|field| {
                let at = visible.iter().position(|v| v.key == field.key);
                let column = at.and_then(|at| text.columns.get(at));
                TableColumn {
                    key: field.key.to_owned(),
                    title: title_of(titles, field.key, field.title),
                    shown: at.is_some(),
                    width: column.map_or(0.0, |c| c.width),
                    align: column.map_or(TextAlign::Left, |c| c.align),
                }
            })
            .collect()
    }

    /// The position of the column `key` among a table's shown columns, and how many it shows.
    fn shown_position(&self, id: u64, key: &str) -> Option<(usize, usize)> {
        let object = self.state.objects.iter().find(|o| o.id == id)?;
        let schedule = object.user_text.get(SCHEDULE_KEY)?;
        let list = object
            .user_text
            .get(FIELDS_KEY)
            .map_or(default_fields(schedule), String::as_str);
        let visible = chosen(schedule, list);
        let at = visible.iter().position(|field| field.key == key)?;
        Some((at, visible.len()))
    }

    /// The widths a table has by hand, one for each of its shown columns, `None` where worked out.
    fn hand_widths_of(&self, id: u64, count: usize) -> Vec<Option<f64>> {
        let stored = self
            .state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.user_text.get(WIDTHS_KEY).cloned())
            .unwrap_or_default();
        let mut widths: Vec<Option<f64>> = stored
            .split(',')
            .map(|width| width.parse::<f64>().ok())
            .collect();
        widths.resize(count, None);
        widths
    }

    /// The alignments of a table's shown columns, as they are now.
    fn aligns_of(&self, id: u64) -> Vec<TextAlign> {
        match self
            .state
            .objects
            .iter()
            .find(|o| o.id == id)
            .map(|o| &o.shape)
        {
            Some(Shape::Annotation(Annotation::Text(text))) => {
                text.columns.iter().map(|c| c.align).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Sets the width of a shown column by hand; the other columns keep theirs.
    pub fn set_table_width(&mut self, id: u64, key: &str, width: f64) {
        let Some((at, count)) = self.shown_position(id, key) else {
            return;
        };
        let mut widths = self.hand_widths_of(id, count);
        widths[at] = Some(width);
        let aligns = self.aligns_of(id);
        self.set_table_columns(id, &widths, &aligns);
    }

    /// Sets the alignment of a shown column by hand; the other columns keep theirs.
    pub fn set_table_align(&mut self, id: u64, key: &str, align: TextAlign) {
        let Some((at, count)) = self.shown_position(id, key) else {
            return;
        };
        let mut aligns = self.aligns_of(id);
        aligns.resize(count, TextAlign::Left);
        aligns[at] = align;
        let widths = self.hand_widths_of(id, count);
        self.set_table_columns(id, &widths, &aligns);
    }

    /// Gives a column of a table its own heading; an empty heading gives back the schedule's.
    pub fn set_table_title(&mut self, id: u64, key: &str, title: &str) {
        let current = self
            .state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.user_text.get(TITLES_KEY).cloned())
            .unwrap_or_default();
        let mut lines: Vec<String> = current
            .lines()
            .filter(|line| line.split_once('=').is_none_or(|(name, _)| name != key))
            .map(str::to_owned)
            .collect();
        let title = title.replace(['\n', '\r'], " ");
        if !title.is_empty() {
            lines.push(format!("{key}={title}"));
        }
        self.set_user_text(&[id], TITLES_KEY, &lines.join("\n"));
    }

    /// Sets a table's column widths and alignments by hand. A width of `None` is worked out from the
    /// words again; the widths and alignments are kept with the table, so they survive its updates.
    pub fn set_table_columns(&mut self, id: u64, widths: &[Option<f64>], aligns: &[TextAlign]) {
        let width_text: Vec<String> = widths
            .iter()
            .map(|width| width.map_or(String::new(), |w| w.to_string()))
            .collect();
        let align_text: Vec<&str> = aligns.iter().map(align_letter).collect();
        self.set_user_text(&[id], WIDTHS_KEY, &width_text.join(","));
        self.set_user_text(&[id], ALIGNS_KEY, &align_text.join(","));
        if let Some(index) = self.state.objects.iter().position(|o| o.id == id) {
            let object = Arc::make_mut(&mut self.state.objects[index]);
            if let Shape::Annotation(Annotation::Text(text)) = &mut object.shape {
                for (column, width) in text.columns.iter_mut().zip(widths) {
                    if let Some(width) = width {
                        column.width = *width;
                    }
                }
                for (column, align) in text.columns.iter_mut().zip(aligns) {
                    column.align = align.clone();
                }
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
        let mut settings = Settings::of(&object.user_text)?;
        settings.from = self.continued_start(&object.user_text, 0);
        let table = lines(self, &settings);
        let font = curva_kernel::font_bytes(text.font.as_deref());
        let height = text.height;
        // A text that cannot be measured is never broken: its font could not be read.
        let measure = |cell: &str| curva_kernel::text_width(cell, &font, height).unwrap_or(0.0);
        let tail_at = table.cells.len() - table.total_rows;
        let head = wrap_cells(
            &table.cells[..table.heading_rows],
            &settings.widths,
            &measure,
        );
        let body = wrap_cells(
            &table.cells[table.heading_rows..tail_at],
            &settings.widths,
            &measure,
        );
        let tail = wrap_cells(&table.cells[tail_at..], &settings.widths, &measure);
        let heading_rows = head.len();
        let total_rows = tail.len();
        let words = joined(&head.into_iter().chain(body).chain(tail).collect::<Vec<_>>());
        if text.content == words
            && text.heading_rows == heading_rows
            && text.total_rows == total_rows
            && !text.columns.is_empty()
        {
            return None;
        }
        let aligns: Vec<TextAlign> = chosen(settings.schedule, settings.list)
            .iter()
            .map(|field| field.align)
            .collect();
        let mut columns = columns(&words, &aligns, text.font.as_deref(), text.height);
        hand_set(&mut columns, &object.user_text);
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
mod tests;
