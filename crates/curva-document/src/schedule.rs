//! Schedules (spec `visualarq-documentation.md` §2: `Table`): one kind of object as a grid, one row
//! per object, the kind's values as its columns, and a total. Each value is the one a tag of that
//! field shows (`Document::tag_words`), so a tag and a schedule never disagree. A schedule's title
//! keeps what it lists; its grid is cells and lines drawn from the model, and drawn again whenever
//! a value, an object or the title moves.

use crate::annotation::{Annotation, Text, TextAlign};
use crate::measures;
use crate::spaces::{HEIGHT_KEY, LEVEL_KEY, NAME_KEY, OUTLINE_KEY, area, perimeter};
use crate::tags::TagField;
use crate::{Document, Shape};
use curva_kernel::{Curve, Point};
use std::collections::BTreeMap;

/// The kind a schedule of spaces lists: the space labels, not an OPO type.
pub const SPACE_KIND: &str = "Space";
/// The user text key that marks the title of a schedule.
pub const SCHEDULE_KEY: &str = ".curva.va.schedule";
/// The user text key a schedule keeps its kind under: `Space`, or an OPO type.
pub const KIND_KEY: &str = ".curva.va.schedule.kind";
/// The user text key a schedule keeps its columns under, `;` apart.
pub const FIELDS_KEY: &str = ".curva.va.schedule.fields";
/// The user text key a schedule keeps whether its rows group under: `Yes` or `No`.
pub const GROUP_KEY: &str = ".curva.va.schedule.group";
/// The user text key a schedule keeps the one level it lists under; empty for all levels.
pub const SCHEDULE_LEVEL_KEY: &str = ".curva.va.schedule.level";
/// The user text key a cell or line of a schedule keeps the title it belongs to under.
pub const OWNER_KEY: &str = ".curva.va.schedule.owner";
/// The user text key a title keeps the layout its grid was last drawn with under.
const LAYOUT_KEY: &str = ".curva.va.schedule.layout";
/// The fields whose values a schedule totals: the measures, not the names.
const SUMMED: [&str; 4] = ["area", "perimeter", "length", "volume"];

/// What a schedule lists: its kind, its columns, whether rows group, and the level it lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    /// `Space`, or the OPO type of the objects listed.
    pub kind: String,
    /// The columns, each a field name: `Type`, `Style`, or an OPO value's name; for spaces, `Name`,
    /// `Area`, `Perimeter`, `Level` or `Height`.
    pub fields: Vec<String>,
    /// Whether objects with the same values make one row, with their count.
    pub group: bool,
    /// The one level listed, when there is one.
    pub level: Option<String>,
}

impl Spec {
    /// The user text a schedule's title is kept with.
    #[must_use]
    pub fn user_text(&self) -> Vec<(String, String)> {
        vec![
            (SCHEDULE_KEY.to_owned(), "1".to_owned()),
            (KIND_KEY.to_owned(), self.kind.clone()),
            (FIELDS_KEY.to_owned(), self.fields.join(";")),
            (
                GROUP_KEY.to_owned(),
                if self.group { "Yes" } else { "No" }.to_owned(),
            ),
            (
                SCHEDULE_LEVEL_KEY.to_owned(),
                self.level.clone().unwrap_or_default(),
            ),
        ]
    }

    /// The spec a title's user text keeps, if it is a schedule's title.
    fn read(user_text: &BTreeMap<String, String>) -> Option<Spec> {
        if !user_text.contains_key(SCHEDULE_KEY) {
            return None;
        }
        Some(Spec {
            kind: user_text.get(KIND_KEY)?.clone(),
            fields: user_text
                .get(FIELDS_KEY)
                .map(|list| {
                    list.split(';')
                        .filter(|field| !field.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            group: user_text.get(GROUP_KEY).is_some_and(|group| group == "Yes"),
            level: user_text
                .get(SCHEDULE_LEVEL_KEY)
                .filter(|level| !level.is_empty())
                .cloned(),
        })
    }
}

/// The rows of a schedule: its column titles, then one row per object (or per group of objects
/// with the same values, with their count), then a total of the measures.
#[must_use]
pub fn schedule_rows(doc: &Document, spec: &Spec) -> Vec<Vec<String>> {
    let ids = schedule_objects(doc, spec);
    let mut header: Vec<String> = spec
        .fields
        .iter()
        .map(|field| heading_of(doc, &spec.kind, field))
        .collect();
    let mut groups: Vec<(Vec<String>, usize)> = Vec::new();
    for &id in &ids {
        let values: Vec<String> = spec
            .fields
            .iter()
            .map(|field| value(doc, id, &spec.kind, field))
            .collect();
        let found = if spec.group {
            groups.iter_mut().find(|(seen, _)| *seen == values)
        } else {
            None
        };
        match found {
            Some(group) => group.1 += 1,
            None => groups.push((values, 1)),
        }
    }
    if spec.group {
        header.push("Count".to_owned());
    }
    let mut rows = vec![header];
    for (values, count) in groups {
        let mut row = values;
        if spec.group {
            row.push(count.to_string());
        }
        rows.push(row);
    }
    let label = format!("Total, {} objects", ids.len());
    let mut total: Vec<String> = spec
        .fields
        .iter()
        .map(|field| {
            if SUMMED.contains(&field.to_ascii_lowercase().as_str()) {
                total_of(doc, &ids, &spec.kind, field)
            } else {
                String::new()
            }
        })
        .collect();
    match total.first_mut() {
        Some(first) => *first = label,
        None => total.push(label),
    }
    if spec.group {
        total.push(ids.len().to_string());
    }
    rows.push(total);
    rows
}

impl Document {
    /// Draws each schedule's grid again where its rows changed, and leaves the others alone.
    pub(crate) fn refresh_schedules(&mut self) {
        let titles: Vec<(u64, Spec, Text)> = self
            .state
            .objects
            .iter()
            .filter_map(|o| {
                let spec = Spec::read(&o.user_text)?;
                let Shape::Annotation(Annotation::Text(text)) = &o.shape else {
                    return None;
                };
                Some((o.id, spec, text.clone()))
            })
            .collect();
        for (title, spec, text) in titles {
            let rows = schedule_rows(self, &spec);
            let layout = format!("{rows:?}|{:?}|{:?}|{:?}", text.origin, text.x, text.y);
            let drawn = self
                .state
                .objects
                .iter()
                .find(|o| o.id == title)
                .and_then(|o| o.user_text.get(LAYOUT_KEY));
            if drawn.is_some_and(|drawn| *drawn == layout) {
                continue;
            }
            let key = title.to_string();
            self.state
                .objects
                .retain(|o| o.user_text.get(OWNER_KEY).map(String::as_str) != Some(key.as_str()));
            let style = self.current_annotation_style();
            let (cells, lines) = grid(&text, &rows);
            for (origin, cell) in cells {
                let id = self.add_annotation(Annotation::Text(Text {
                    content: cell,
                    origin,
                    x: text.x,
                    y: text.y,
                    height: text.height,
                    font: None,
                    align: TextAlign::Left,
                    style,
                }));
                self.add_user_text(id, &[(OWNER_KEY.to_owned(), key.clone())]);
            }
            for (start, end) in lines {
                if let Ok(curve) = Curve::line(start, end) {
                    let id = self.add(curve);
                    self.add_user_text(id, &[(OWNER_KEY.to_owned(), key.clone())]);
                }
            }
            self.add_user_text(title, &[(LAYOUT_KEY.to_owned(), layout)]);
        }
    }
}

/// The objects a schedule lists, in the order they were made, one level if it lists one.
fn schedule_objects(doc: &Document, spec: &Spec) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .filter(|o| {
            if spec.kind == SPACE_KIND {
                o.user_text.contains_key(OUTLINE_KEY)
            } else {
                matches!(&o.shape, Shape::Opo(opo) if opo.opo_type == spec.kind)
            }
        })
        .filter(|o| {
            spec.level
                .as_ref()
                .is_none_or(|level| level_of(doc, o.id) == *level)
        })
        .map(|o| o.id)
        .collect()
}

/// The level an object was made on: a space's own, else its `level` value.
fn level_of(doc: &Document, id: u64) -> String {
    let own = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| o.user_text.get(LEVEL_KEY).cloned());
    own.unwrap_or_else(|| doc.field_words(id, &TagField::Parameter("level".to_owned()), false))
}

/// What one column shows of one object: a space's own values, else the value a tag shows.
fn value(doc: &Document, id: u64, kind: &str, field: &str) -> String {
    if kind == SPACE_KIND {
        return space_value(doc, id, field);
    }
    let tag = match field.to_ascii_lowercase().as_str() {
        "type" => TagField::Type,
        "style" => TagField::Style,
        _ => TagField::Parameter(field.to_owned()),
    };
    doc.field_words(id, &tag, false)
}

/// What one column shows of a space: its name, level, height, or its area or perimeter in metres.
fn space_value(doc: &Document, id: u64, field: &str) -> String {
    let Some(label) = doc.state().objects.iter().find(|o| o.id == id) else {
        return String::new();
    };
    let metres = doc.state().unit.millimetres() / 1000.0;
    match field.to_ascii_lowercase().as_str() {
        "name" => label.user_text.get(NAME_KEY).cloned().unwrap_or_default(),
        "level" => label.user_text.get(LEVEL_KEY).cloned().unwrap_or_default(),
        "height" => label.user_text.get(HEIGHT_KEY).cloned().unwrap_or_default(),
        measure @ ("area" | "perimeter") => {
            let points = label
                .user_text
                .get(OUTLINE_KEY)
                .and_then(|outline| outline.parse::<u64>().ok())
                .and_then(|outline| doc.state().objects.iter().find(|s| s.id == outline))
                .and_then(|s| s.shape.curve())
                .and_then(|curve| curve.sample().ok());
            match (points, measure) {
                (Some(points), "area") => format!("{:.2}", area(&points) * metres * metres),
                (Some(points), _) => format!("{:.2}", perimeter(&points) * metres),
                (None, _) => String::new(),
            }
        }
        _ => String::new(),
    }
}

/// A schedule's heading for `field`: its unit goes in brackets. A space's measures are in metres
/// whatever the model's unit, so they are headed so.
fn heading_of(doc: &Document, kind: &str, field: &str) -> String {
    if kind == SPACE_KIND {
        return match field.to_ascii_lowercase().as_str() {
            "area" => "area (m²)".to_owned(),
            "perimeter" => "perimeter (m)".to_owned(),
            _ => field.to_owned(),
        };
    }
    measures::heading(field, doc.state().unit)
}

/// The total of a measured column: a space's in metres, an object's summed in OPO's metres and
/// shown the way the model shows that measure.
fn total_of(doc: &Document, ids: &[u64], kind: &str, field: &str) -> String {
    if kind == SPACE_KIND {
        return format!("{:.2}", sum(doc, ids, kind, field));
    }
    let total: f64 = ids
        .iter()
        .filter_map(|&id| raw_number(doc, id, field))
        .sum();
    measures::number_words(total, field, doc.state().unit, doc.state().length_display)
}

/// An object's own number for `field`, as OPO keeps it (in metres), if it has one.
fn raw_number(doc: &Document, id: u64, field: &str) -> Option<f64> {
    let object = doc.state().objects.iter().find(|o| o.id == id)?;
    match &object.shape {
        Shape::Opo(opo) => opo.values.get(field)?.as_f64(),
        _ => None,
    }
}

/// The total of a measured column over the objects listed.
fn sum(doc: &Document, ids: &[u64], kind: &str, field: &str) -> f64 {
    ids.iter()
        .filter_map(|&id| value(doc, id, kind, field).parse::<f64>().ok())
        .sum()
}

/// A schedule's drawn cells (each a point and its text) and grid lines (each a pair of points).
type Grid = (Vec<(Point, String)>, Vec<(Point, Point)>);

/// The cells and grid lines of a schedule's rows, drawn in the plane of its title: the grid starts
/// one row below the title's origin, and each column is as wide as its longest cell.
fn grid(title: &Text, rows: &[Vec<String>]) -> Grid {
    let height = title.height;
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut widths = vec![height; columns];
    for row in rows {
        for (column, cell) in row.iter().enumerate() {
            let needed = cell.chars().count() as f64 * height * 0.6 + height;
            widths[column] = widths[column].max(needed);
        }
    }
    let row_height = height * 1.6;
    let top = -row_height;
    let at = |across: f64, down: f64| -> Point {
        std::array::from_fn(|k| title.origin[k] + across * title.x[k] + down * title.y[k])
    };
    let mut cells = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let down = top - r as f64 * row_height - row_height * 0.7;
        let mut left = 0.0;
        for (c, cell) in row.iter().enumerate() {
            if !cell.is_empty() {
                cells.push((at(left + height * 0.3, down), cell.clone()));
            }
            left += widths[c];
        }
    }
    let width: f64 = widths.iter().sum();
    let depth = rows.len() as f64 * row_height;
    let mut lines = Vec::new();
    for r in 0..=rows.len() {
        let down = top - r as f64 * row_height;
        lines.push((at(0.0, down), at(width, down)));
    }
    let mut across = 0.0;
    let mut edges = vec![across];
    for width in &widths {
        across += width;
        edges.push(across);
    }
    for across in edges {
        lines.push((at(across, top), at(across, top - depth)));
    }
    (cells, lines)
}
