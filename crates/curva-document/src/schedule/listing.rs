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
pub(super) type Tagged = (Option<u64>, Vec<String>);

/// The rows of a schedule, each with the id of its object when it is one.
pub(super) fn tagged_rows(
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
    if schedule == "areas" {
        let cells = area_rows(doc, fields)
            .into_iter()
            .map(|cells| (None, cells))
            .collect();
        return finish_rows(cells, fields, view);
    }
    let rows: Vec<Tagged> = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if types.contains(&opo.opo_type) => {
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

/// The rows of an areas schedule: one per level, the top one first, with the gross area of the
/// buildings on that level in square metres (the floor areas on the level, else the outer face of its
/// walls; not closed where its walls do not close). It is worked out from the walls, so it follows them.
fn area_rows(doc: &Document, fields: &[&Field]) -> Vec<Vec<String>> {
    doc.state()
        .levels
        .highest_first()
        .into_iter()
        .map(|level| {
            let area = crate::floor_area::level_area(doc, Some(level.id));
            fields
                .iter()
                .map(|field| match field.key {
                    "level" => level.name.clone(),
                    "area" => {
                        area.map_or_else(|| "not closed".to_owned(), |area| format!("{area:.2}"))
                    }
                    _ => String::new(),
                })
                .collect()
        })
        .collect()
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
    // The holes of the room (courtyards, shafts, cores) are not part of its area.
    let holes = crate::spaces::holes_of(&doc.state().objects, &object.user_text);
    let less: f64 = holes.iter().map(|hole| area_m2(hole, per_unit)).sum();
    Some(area_m2(&points, per_unit) - less)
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

/// One row a joined table line is built from: its object, its kind, its count, its cells and their wraps.
type Joined = (
    Option<u64>,
    Vec<String>,
    usize,
    Vec<String>,
    Vec<Vec<String>>,
);

/// Joins the rows that have the same cells in every column except name, number and count: one row
/// for each group, in the order its first object came, with the count of its objects, their numbers
/// listed `D01, D03`, and the first object's name and other cells. Objects with no number add
/// nothing to the list. The length, area, volume, gross and net of a group are the sums of its objects.
fn grouped(fields: &[&Field], rows: Vec<Tagged>) -> Vec<Tagged> {
    let count_at = fields.iter().position(|field| field.key == "count");
    let number_at = fields.iter().position(|field| field.key == "number");
    let mut index: HashMap<Vec<String>, usize> = HashMap::new();
    let mut joined: Vec<Joined> = Vec::new();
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
