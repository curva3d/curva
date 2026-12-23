//! Schedules: a table that lists one kind of object, one row each, with the columns chosen for it.
//! A schedule's text is laid out like a summary's, one line a row and tabs between the cells, so
//! the screen, sheet, print and file export draw it the same way. The kind's object types are
//! kept with the table, as a summary keeps its kinds, so a refresh needs nothing from the commands.

use crate::Document;
use crate::Shape;
use crate::annotation::{Column, TextAlign};

use curva_kernel::font_bytes;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// The user text key a schedule keeps its name under: `doors` or `windows`. A table without it is
/// a summary.
pub const SCHEDULE_KEY: &str = ".curva.va.table.schedule";
/// The user text key a schedule keeps its chosen columns under, in order, `,` apart.
pub const FIELDS_KEY: &str = ".curva.va.table.fields";

/// A column a schedule can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// The key the column is kept under.
    pub key: &'static str,
    /// The column's heading.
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

/// The columns a new door or window schedule shows, until the user changes them.
pub const OPENING_DEFAULT: &str = "tag,width,height,count";

/// The columns a schedule of this name can show; none for a name that is not a schedule.
#[must_use]
pub fn fields_of(schedule: &str) -> &'static [Field] {
    match schedule {
        "doors" | "windows" => &OPENING_FIELDS,
        _ => &[],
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

/// One cell of a schedule's row: an object's value for a column.
fn cell(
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

/// The objects that one schedule row stands for: the first object's cells, every object's tag,
/// and how many objects it is.
struct Group {
    cells: Vec<String>,
    tags: Vec<String>,
    count: usize,
}

/// The rows of a schedule. Objects that are the same in every shown column except Tag and Count
/// become one row: its tags listed `D1, D2`, its count how many there are. Rows are ordered by
/// level when a Level column is shown, and otherwise as the model holds them.
#[must_use]
pub fn rows(doc: &Document, types: &[String], fields: &[&Field]) -> Vec<Vec<String>> {
    let mut groups: Vec<Group> = Vec::new();
    let mut index: HashMap<Vec<String>, usize> = HashMap::new();
    for object in &doc.state().objects {
        let Shape::Opo(opo) = &object.shape else {
            continue;
        };
        if !types.iter().any(|kind| *kind == opo.opo_type) {
            continue;
        }
        let level = opo.level.as_ref().map(|on| on.id);
        let cells: Vec<String> = fields
            .iter()
            .map(|field| cell(doc, &object.name, &opo.values, level, field.key))
            .collect();
        let key: Vec<String> = fields
            .iter()
            .zip(&cells)
            .filter(|(field, _)| field.key != "tag" && field.key != "count")
            .map(|(_, cell)| cell.clone())
            .collect();
        match index.get(&key) {
            Some(&at) => {
                groups[at].tags.push(object.name.clone());
                groups[at].count += 1;
            }
            None => {
                index.insert(key, groups.len());
                groups.push(Group {
                    cells,
                    tags: vec![object.name.clone()],
                    count: 1,
                });
            }
        }
    }
    let mut rows: Vec<Vec<String>> = groups
        .into_iter()
        .map(|group| {
            fields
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
                .collect()
        })
        .collect();
    if let Some(at) = fields.iter().position(|field| field.key == "level") {
        rows.sort_by(|a, b| a[at].cmp(&b[at]));
    }
    rows
}

/// The text of a schedule: its heading when `heading` is set, then one line for each row.
#[must_use]
pub fn words(doc: &Document, kinds: &str, schedule: &str, list: &str, heading: bool) -> String {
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
    lines.extend(
        rows(doc, &types, &fields)
            .iter()
            .map(|cells| cells.join("\t")),
    );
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
