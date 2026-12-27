//! Table listing: the rows of a schedule, their view (level, sort, group, only) and the totals line.

use super::*;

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

/// One row of a table as it is built: the id of its object when the row is one object, its cells as
/// text, and for each cell that sums the raw value its text is rounded from. A group and the totals
/// line add the raw values and round only where they are shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableRow {
    /// The object the row is, when the row is one object: only such a line can be typed into.
    pub id: Option<u64>,
    /// The cells, in the fields' order, as the table shows them.
    pub cells: Vec<String>,
    /// The raw, unrounded value of each cell that sums; `None` for a cell that does not.
    pub sums: Vec<Option<f64>>,
}

/// The first of a value's names that holds a number.
pub(super) fn first_number(values: &Map<String, Value>, names: &[&str]) -> Option<f64> {
    names
        .iter()
        .find_map(|name| values.get(*name).and_then(Value::as_f64))
}

/// The first of a value's names that holds a number, in millimetres, with no decimals: a value kept
/// in metres reads `900`.
pub(super) fn millimetres_of(values: &Map<String, Value>, names: &[&str]) -> String {
    first_number(values, names).map_or_else(String::new, |metres| format!("{:.0}", metres * 1000.0))
}

/// The name of a level, or nothing when there is none.
pub(super) fn level_name(doc: &Document, level: Option<u64>) -> String {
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
        "columns" => "Column",
        "beams" => "Beam",
        _ => "Slab",
    }
}

/// One object's row, in the fields' order: each cell's text, and the raw value of each cell that sums.
fn object_row(
    doc: &Document,
    object: &crate::Object,
    opo: &OpoObject,
    schedule: &str,
    fields: &[&Field],
    per_unit: f64,
) -> TableRow {
    let level = level_name(doc, opo.level.as_ref().map(|on| on.id));
    let kind = kind_label(schedule);
    let mut row = TableRow {
        id: Some(object.id),
        cells: Vec::new(),
        sums: Vec::new(),
    };
    for field in fields {
        let raw = object_sum(doc, object.id, opo, schedule, field.key, per_unit);
        let text = match raw {
            Some(value) => sum_text(field.key, value),
            None => {
                common_cell(object, kind, &level, field.key).unwrap_or_else(|| match schedule {
                    "walls" => wall_cell(opo, field.key),
                    "slabs" => slab_cell(opo, field.key),
                    "roofs" => roof_cell(opo, field.key),
                    "columns" | "beams" => member_cell(opo, field.key),
                    _ => opening_cell(doc, opo, field.key),
                })
            }
        };
        row.cells.push(text);
        row.sums.push(raw);
    }
    row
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
    table_rows(doc, types, schedule, fields, view)
        .into_iter()
        .map(|row| row.cells)
        .collect()
}

/// The rows of a schedule, each with the id of its object when it is one.
pub(super) fn table_rows(
    doc: &Document,
    types: &[String],
    schedule: &str,
    fields: &[&Field],
    view: &View<'_>,
) -> Vec<TableRow> {
    let per_unit = doc.state().unit.millimetres();
    if schedule == "rooms" {
        let rooms = room_rows(doc, fields, view, per_unit);
        return finish_rows(rooms, fields, view);
    }
    if schedule == "materials" {
        let takeoff = layer_takeoff(doc, &MATERIAL_TYPES, per_unit, view.level);
        let rows = takeoff
            .into_iter()
            .map(|(material, area, volume)| material_row(fields, material, area, volume))
            .collect();
        return finish_rows(rows, fields, view);
    }
    // A row is listed on its object's own level, so a hidden Level column changes nothing.
    let rows: Vec<TableRow> = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if types.iter().any(|kind| *kind == opo.opo_type) => {
                let row = object_row(doc, object, opo, schedule, fields, per_unit);
                let on_view =
                    view.level.is_empty() || level_name(doc, opo.level.as_ref().map(|l| l.id)) == view.level;
                on_view.then_some(row)
            }
            _ => None,
        })
        .collect();
    finish_rows(rows, fields, view)
}

/// The keys a room carries, as the Space command writes them: the room marker, its name, its
/// outline's id, its height in the document's units and its level's name. The schedule keeps
/// them as text so it does not depend on the Space command.
pub(super) const ROOM_KEY: &str = ".curva.va.space.room";
pub(super) const ROOM_NAME_KEY: &str = ".curva.va.space.name";
pub(super) const ROOM_OUTLINE_KEY: &str = ".curva.va.space.outline";
pub(super) const ROOM_HEIGHT_KEY: &str = ".curva.va.space.height";
pub(super) const ROOM_LEVEL_KEY: &str = ".curva.va.space.level";

/// The rows of a room schedule: one per room, on the view's level, in the document's order.
fn room_rows(doc: &Document, fields: &[&Field], view: &View<'_>, per_unit: f64) -> Vec<TableRow> {
    doc.state()
        .objects
        .iter()
        .filter(|object| object.user_text.contains_key(ROOM_KEY))
        .filter(|object| {
            view.level.is_empty()
                || object.user_text.get(ROOM_LEVEL_KEY).map(String::as_str) == Some(view.level)
        })
        .map(|object| room_row(doc, object, fields, per_unit))
        .collect()
}

/// One room's row, in the fields' order. A room is not one object's line to type into.
fn room_row(doc: &Document, object: &crate::Object, fields: &[&Field], per_unit: f64) -> TableRow {
    let level = object
        .user_text
        .get(ROOM_LEVEL_KEY)
        .cloned()
        .unwrap_or_default();
    let mut row = TableRow::default();
    for field in fields {
        let raw = (field.key == "area")
            .then(|| room_area(doc, object, per_unit))
            .flatten();
        let text = match (raw, field.key) {
            (Some(value), key) => sum_text(key, value),
            (None, "name") => object
                .user_text
                .get(ROOM_NAME_KEY)
                .cloned()
                .unwrap_or_default(),
            (None, "height") => object
                .user_text
                .get(ROOM_HEIGHT_KEY)
                .and_then(|units| units.parse::<f64>().ok())
                .map_or_else(String::new, |units| {
                    format!("{:.2}", units * per_unit / 1000.0)
                }),
            (None, key) => common_cell(object, "Room", &level, key).unwrap_or_default(),
        };
        row.cells.push(text);
        row.sums.push(raw);
    }
    row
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

/// The tail every table shares: filtered to the value asked for, grouped when asked, then sorted by
/// the view's column.
fn finish_rows(mut rows: Vec<TableRow>, fields: &[&Field], view: &View<'_>) -> Vec<TableRow> {
    if let Some((key, value)) = view.only.split_once('=')
        && let Some(at) = fields.iter().position(|field| field.key == key)
    {
        rows.retain(|row| row.cells[at] == value);
    }
    if view.group {
        rows = grouped(fields, rows);
    }
    let first = fields.iter().position(|field| field.key == view.sort);
    let second = fields.iter().position(|field| field.key == view.then);
    if let Some(at) = first {
        rows.sort_by(|a, b| {
            let by_first = if view.descending {
                compare_cells(&b.cells[at], &a.cells[at])
            } else {
                compare_cells(&a.cells[at], &b.cells[at])
            };
            by_first.then_with(|| match second {
                Some(then) => compare_cells(&a.cells[then], &b.cells[then]),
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
/// nothing to the list. The length, area, volume, gross and net of a group are the sums of the raw
/// values of its objects, rounded only as they are shown.
fn grouped(fields: &[&Field], rows: Vec<TableRow>) -> Vec<TableRow> {
    let count_at = fields.iter().position(|field| field.key == "count");
    let number_at = fields.iter().position(|field| field.key == "number");
    let mut index: HashMap<Vec<String>, usize> = HashMap::new();
    let mut joined: Vec<(TableRow, usize, Vec<String>, Vec<TableRow>)> = Vec::new();
    for row in rows {
        let key: Vec<String> = fields
            .iter()
            .zip(&row.cells)
            .filter(|(field, _)| !matches!(field.key, "name" | "number" | "count"))
            .map(|(_, cell)| cell.clone())
            .collect();
        let at = *index.entry(key).or_insert_with(|| {
            joined.push((row.clone(), 0, Vec::new(), Vec::new()));
            joined.len() - 1
        });
        let group = &mut joined[at];
        group.1 += 1;
        if let Some(number) = number_at
            .map(|n| row.cells[n].as_str())
            .filter(|n| !n.is_empty())
        {
            group.2.push(number.to_owned());
        }
        group.3.push(row);
    }
    joined
        .into_iter()
        .map(|(first, count, numbers, members)| {
            let sums = raw_sums(fields, &members);
            let mut row = first;
            for (at, field) in fields.iter().enumerate() {
                if let Some(total) = sums[at] {
                    row.cells[at] = sum_text(field.key, total);
                }
            }
            if let Some(at) = number_at {
                row.cells[at] = numbers.join(", ");
            }
            if let Some(at) = count_at {
                row.cells[at] = count.to_string();
            }
            // A group of one object is that object's line, so it can still be typed into.
            if count != 1 {
                row.id = None;
            }
            row.sums = sums;
            row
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

/// The raw values of the columns that sum, added over some rows and left unrounded; `None` for the
/// other columns.
fn raw_sums(fields: &[&Field], rows: &[TableRow]) -> Vec<Option<f64>> {
    fields
        .iter()
        .enumerate()
        .map(|(at, field)| {
            is_summed(field.key).then(|| {
                rows.iter()
                    .filter_map(|row| row.sums.get(at).copied().flatten())
                    .sum::<f64>()
            })
        })
        .collect()
}

/// The totals line of a schedule's rows: the sum of their counts, and the sum of the raw value of
/// each length, area, volume, gross and net column, rounded only as it is shown. Its first cell is
/// `Total`; the other cells it does not sum stay empty.
#[must_use]
pub fn totals_row(fields: &[&Field], rows: &[TableRow]) -> Vec<String> {
    let count_at = fields.iter().position(|field| field.key == "count");
    let times = |row: &TableRow| {
        count_at
            .and_then(|at| row.cells[at].parse::<f64>().ok())
            .unwrap_or(1.0)
    };
    fields
        .iter()
        .zip(raw_sums(fields, rows))
        .enumerate()
        .map(|(at, (field, sum))| match (field.key, sum) {
            ("count", _) => rows.iter().map(|row| times(row)).sum::<f64>().to_string(),
            (key, Some(total)) => sum_text(key, total),
            (_, None) if at == 0 => "Total".to_owned(),
            _ => String::new(),
        })
        .collect()
}
