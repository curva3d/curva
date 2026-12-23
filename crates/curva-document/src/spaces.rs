//! Spaces: a closed outline made a space, with a label beside it showing its name, area and
//! perimeter (spec `visualarq-documentation.md` §2). The label keeps a link to its outline as user
//! text, and is refreshed from it in `refresh_history`, so the words and place follow the outline.

use crate::annotation::{Annotation, Column, TextAlign};
use crate::room_spaces::{ROOM_LEVEL_KEY, point_of, point_text};
use crate::schedule::{self, FIELDS_KEY, SCHEDULE_KEY, SORT_KEY};
use crate::{Document, Shape};
use curva_kernel::Point;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The user text key a space's label keeps the id of its outline under.
pub const OUTLINE_KEY: &str = ".curva.va.space.outline";
/// The user text key a space's label keeps the space's name under.
pub const NAME_KEY: &str = ".curva.va.space.name";
/// The user text key a space's label keeps the space's height under.
pub const HEIGHT_KEY: &str = ".curva.va.space.height";
/// The user text key a space's label keeps the name of the level it was made on under.
pub const LEVEL_KEY: &str = ".curva.va.space.level";
/// The user text key that marks a table of spaces, whose lines follow the spaces.
pub const TABLE_KEY: &str = ".curva.va.table";
/// The user text key a table keeps the kinds of opening or member it counts under: `Label=type`
/// pairs, `;` apart.
pub const KINDS_KEY: &str = ".curva.va.table.kinds";
/// Whether a table has its totals lines: `0` for off. A table without the key has them.
pub const TOTALS_KEY: &str = ".curva.va.table.totals";
/// Whether a table has its heading row: `1` for on. A table without the key has none.
pub const HEADING_KEY: &str = ".curva.va.table.heading";
/// The user text key a table keeps the ids of the columns picked for it under, `,` apart.
pub const COLUMNS_KEY: &str = ".curva.va.table.columns";

/// The user text key a space's label keeps its template under, when it is not the default.
pub const TEMPLATE_KEY: &str = ".curva.va.space.template";

/// The template a label has when none is kept: its name, area and perimeter, one to a line.
pub const DEFAULT_TEMPLATE: &str = "%<name>%\n%<area>%\n%<perimeter>%";

/// What a space's label template can show: the name, the area (with the walls' share, if Built),
/// the perimeter, the height and the level of the space.
pub struct LabelFacts<'a> {
    /// The space's name.
    pub name: &'a str,
    /// The space's outline.
    pub outline: &'a [Point],
    /// Area beyond the outline, from the walls, in the outline's units squared.
    pub extra: f64,
    /// The space's height in the model's units, if it has one.
    pub height: Option<f64>,
    /// The name of its level; empty for none.
    pub level: &'a str,
    /// Millimetres per model unit.
    pub per_unit: f64,
}

/// The words of a label: its template, with each field replaced. Fields are `name`, `area`,
/// `perimeter`, `height`, `level` and `volume`; any other name prints as it stands.
#[must_use]
pub fn label_words(template: &str, facts: &LabelFacts) -> String {
    crate::template::fill(template, |field| {
        let square = square_metres(area(facts.outline) + facts.extra, facts.per_unit);
        match field {
            "name" => Some(facts.name.to_owned()),
            "area" => Some(m2_text(square)),
            "perimeter" => Some(m_text(metres(perimeter(facts.outline), facts.per_unit))),
            "height" => facts.height.map(|h| m_text(metres(h, facts.per_unit))),
            "level" => Some(facts.level.to_owned()),
            "volume" => facts
                .height
                .map(|h| format!("{:.2} m3", square * metres(h, facts.per_unit))),
            _ => None,
        }
    })
}

/// The area type a space keeps under, if it is Built: its usable area with the walls' share added.
/// A space without the key has a Usable area, measured to the wall faces.
pub const AREA_KEY: &str = ".curva.va.space.area";

/// The value of [`AREA_KEY`] for a Built area.
pub const AREA_BUILT: &str = "Built";

/// The offset of a space's label from the centre of its outline, as `x y z`. A label moved by
/// hand keeps this offset when the outline changes.
pub const LABEL_OFFSET_KEY: &str = ".curva.va.space.label.offset";

/// The origin the label had when the space last wrote it, as `x y z`. A label whose origin is
/// not this was moved by hand, and its offset is taken from where it now is.
pub const LABEL_AT_KEY: &str = ".curva.va.space.label.at";

/// The offset a label keeps from the centre of its outline: the one stored, unless the label was
/// moved by hand since the space last wrote it, in which case its offset is where it now is.
fn label_offset(user_text: &BTreeMap<String, String>, origin: Point, base: Point) -> Point {
    let stored = user_text.get(LABEL_OFFSET_KEY).and_then(|t| point_of(t));
    let written = user_text.get(LABEL_AT_KEY).and_then(|t| point_of(t));
    match (stored, written) {
        (Some(offset), Some(at)) if at == origin => offset,
        _ => [
            origin[0] - base[0],
            origin[1] - base[1],
            origin[2] - base[2],
        ],
    }
}

/// The area inside a closed outline in its plane, in the outline's own units squared.
#[must_use]
pub fn area(outline: &[Point]) -> f64 {
    let twice: f64 = outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
        .sum();
    twice.abs() / 2.0
}

/// The length of a closed outline, in its own units.
#[must_use]
pub fn perimeter(outline: &[Point]) -> f64 {
    outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt())
        .sum()
}

/// An area in the document's units, as square metres: the conversion the space labels, the tables
/// and the Properties quantities all share.
#[must_use]
pub fn square_metres(area_units: f64, millimetres_per_unit: f64) -> f64 {
    let metres = millimetres_per_unit / 1000.0;
    area_units * metres * metres
}

/// A length in the document's units, as metres.
#[must_use]
pub fn metres(length_units: f64, millimetres_per_unit: f64) -> f64 {
    length_units * (millimetres_per_unit / 1000.0)
}

/// An area in square metres, to two places, with its unit: `24.00 m2`.
#[must_use]
pub fn m2_text(square_metres: f64) -> String {
    format!("{square_metres:.2} m2")
}

/// A length in metres, to two places, with its unit: `3.00 m`.
#[must_use]
pub fn m_text(metres: f64) -> String {
    format!("{metres:.2} m")
}

/// The words of a space's label: its name, its area in square metres and its perimeter in metres.
#[must_use]
pub fn words(name: &str, outline: &[Point], millimetres_per_unit: f64) -> String {
    words_with(name, outline, 0.0, millimetres_per_unit)
}

/// The words of a label as [`words`], with `extra` more area (in the outline's units squared) than
/// the outline holds: a Built area's share of the walls around it.
#[must_use]
pub fn words_with(name: &str, outline: &[Point], extra: f64, millimetres_per_unit: f64) -> String {
    format!(
        "{name}\n{}\n{}",
        m2_text(square_metres(area(outline) + extra, millimetres_per_unit)),
        m_text(metres(perimeter(outline), millimetres_per_unit)),
    )
}

/// The middle of the box a set of points lies in: where a space's label goes.
#[must_use]
pub fn centre(points: &[Point]) -> Point {
    let (low, high) = points
        .iter()
        .fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| {
            (
                std::array::from_fn(|k| lo[k].min(p[k])),
                std::array::from_fn(|k| hi[k].max(p[k])),
            )
        });
    std::array::from_fn(|k| (low[k] + high[k]) / 2.0)
}

impl Document {
    /// Makes a space's area Built, or Usable again, as one undo step. Its label's words follow.
    /// False when the object is not a space's label.
    pub fn set_area_type(&mut self, label: u64, built: bool) -> bool {
        let Some(index) = self
            .state
            .objects
            .iter()
            .position(|o| o.id == label && o.user_text.contains_key(OUTLINE_KEY))
        else {
            return false;
        };
        let before = self.state.clone();
        let object = Arc::make_mut(&mut self.state.objects[index]);
        if built {
            object
                .user_text
                .insert(AREA_KEY.to_owned(), AREA_BUILT.to_owned());
        } else {
            object.user_text.remove(AREA_KEY);
        }
        self.refresh_history();
        self.record_change(before);
        true
    }

    /// Whether a space's label has a Built area.
    #[must_use]
    pub fn area_is_built(&self, label: u64) -> bool {
        self.state.objects.iter().any(|o| {
            o.id == label && o.user_text.get(AREA_KEY).map(String::as_str) == Some(AREA_BUILT)
        })
    }

    /// The area a space's label adds to its outline when it is Built: the walls' share, for a room
    /// space on a level. Zero for a Usable area, and for a drawn outline, which has no walls.
    fn built_extra_of(&self, index: usize, points: &[Point]) -> f64 {
        let user_text = &self.state.objects[index].user_text;
        if user_text.get(AREA_KEY).map(String::as_str) != Some(AREA_BUILT) {
            return 0.0;
        }
        let Some(level_text) = user_text.get(ROOM_LEVEL_KEY) else {
            return 0.0;
        };
        let level = match level_text.as_str() {
            "" => None,
            text => match text.parse::<u64>() {
                Ok(id) => Some(id),
                Err(_) => return 0.0,
            },
        };
        let walls = crate::rooms::level_walls(self, level);
        crate::rooms::built_extra(&walls, &crate::rooms::all_rooms(&walls), points)
    }

    /// Brings each space label's words and place up to date with its outline, and writes only
    /// the labels that changed. A label whose outline is gone keeps its words and place.
    pub(crate) fn refresh_spaces(&mut self) {
        let per_unit = self.state.unit.millimetres();
        for index in 0..self.state.objects.len() {
            let Some(outline_id) = self.state.objects[index]
                .user_text
                .get(OUTLINE_KEY)
                .and_then(|id| id.parse::<u64>().ok())
            else {
                continue;
            };
            let Shape::Annotation(Annotation::Text(text)) = self.state.objects[index].shape.clone()
            else {
                continue;
            };
            let Some(points) = self
                .state
                .objects
                .iter()
                .find(|o| o.id == outline_id)
                .and_then(|o| o.shape.curve())
                .and_then(|curve| curve.sample().ok())
            else {
                continue;
            };
            let name = self.state.objects[index]
                .user_text
                .get(NAME_KEY)
                .cloned()
                .unwrap_or_default();
            let extra = self.built_extra_of(index, &points);
            let user_text = &self.state.objects[index].user_text;
            let template = user_text
                .get(TEMPLATE_KEY)
                .map_or(DEFAULT_TEMPLATE, String::as_str)
                .to_owned();
            let height = user_text
                .get(HEIGHT_KEY)
                .and_then(|text| text.parse::<f64>().ok());
            let level = user_text.get(LEVEL_KEY).cloned().unwrap_or_default();
            let content = label_words(
                &template,
                &LabelFacts {
                    name: &name,
                    outline: &points,
                    extra,
                    height,
                    level: &level,
                    per_unit,
                },
            );
            let base = centre(&points);
            let offset = label_offset(&self.state.objects[index].user_text, text.origin, base);
            let origin = [
                base[0] + offset[0],
                base[1] + offset[1],
                base[2] + offset[2],
            ];
            let keys_ok = self.state.objects[index]
                .user_text
                .get(LABEL_OFFSET_KEY)
                .map(String::as_str)
                == Some(point_text(offset).as_str())
                && self.state.objects[index]
                    .user_text
                    .get(LABEL_AT_KEY)
                    .map(String::as_str)
                    == Some(point_text(origin).as_str());
            if content == text.content && origin == text.origin && keys_ok {
                continue;
            }
            let object = Arc::make_mut(&mut self.state.objects[index]);
            object
                .user_text
                .insert(LABEL_OFFSET_KEY.to_owned(), point_text(offset));
            object
                .user_text
                .insert(LABEL_AT_KEY.to_owned(), point_text(origin));
            let mut moved = text;
            moved.content = content;
            moved.origin = origin;
            object.shape = Shape::Annotation(Annotation::Text(moved));
        }
        self.refresh_tables();
    }

    /// Brings each table's lines up to date with the spaces and openings, and writes only a table
    /// that changed.
    fn refresh_tables(&mut self) {
        for index in 0..self.state.objects.len() {
            let object = &self.state.objects[index];
            if !object.user_text.contains_key(TABLE_KEY) {
                continue;
            }
            let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
                continue;
            };
            let kinds = object.user_text.get(KINDS_KEY).cloned().unwrap_or_default();
            let columns = ids(object.user_text.get(COLUMNS_KEY).map_or("", String::as_str));
            let totals = object.user_text.get(TOTALS_KEY).is_none_or(|v| v != "0");
            // An old table has no heading until its user turns it on.
            let heading = object.user_text.get(HEADING_KEY).is_some_and(|v| v != "0");
            let (words, heading_rows, total_rows, widths) = match object.user_text.get(SCHEDULE_KEY)
            {
                Some(name) => {
                    let list = object
                        .user_text
                        .get(FIELDS_KEY)
                        .map_or(schedule::default_fields(name), String::as_str);
                    let sort = object.user_text.get(SORT_KEY).map_or("", String::as_str);
                    let view = schedule::View {
                        level: object
                            .user_text
                            .get(schedule::LEVEL_FILTER_KEY)
                            .map_or("", String::as_str),
                        group: object
                            .user_text
                            .get(schedule::GROUP_KEY)
                            .map_or("", String::as_str),
                        sort,
                    };
                    let words = schedule::words(self, &kinds, name, list, heading, &view);
                    let aligns: Vec<TextAlign> = schedule::chosen(name, list)
                        .iter()
                        .map(|field| field.align)
                        .collect();
                    let widths =
                        schedule::columns(&words, &aligns, text.font.as_deref(), text.height);
                    (words, usize::from(heading), 0, widths)
                }
                None => {
                    let (words, heading_rows, total_rows) =
                        table_layout(self, &kinds, &columns, totals, heading);
                    let widths = table_columns(&words, text.font.as_deref(), text.height);
                    (words, heading_rows, total_rows, widths)
                }
            };
            // A table keeps its widths until its lines or rows change, or it has none yet.
            if text.content == words
                && !text.columns.is_empty()
                && text.heading_rows == heading_rows
                && text.total_rows == total_rows
            {
                continue;
            }
            let mut moved = text.clone();
            moved.columns = widths;
            moved.heading_rows = heading_rows;
            moved.total_rows = total_rows;
            moved.content = words;
            Arc::make_mut(&mut self.state.objects[index]).shape =
                Shape::Annotation(Annotation::Text(moved));
        }
    }
}

/// The columns of a table's lines, `label<TAB>value`: each as wide as its widest cell in the font
/// at the height, with a gap of one capital height after it. The label column lines up on the
/// left, the value column on the right. The font is read once for the whole table.
#[must_use]
pub fn table_columns(words: &str, font: Option<&str>, height: f64) -> Vec<Column> {
    let bytes = curva_kernel::font_bytes(font);
    let mut widest = [0.0_f64; 2];
    for line in words.lines() {
        for (col, cell) in line.split('\t').take(2).enumerate() {
            let width = curva_kernel::text_width(cell, &bytes, height).unwrap_or(0.0);
            widest[col] = widest[col].max(width);
        }
    }
    vec![
        Column {
            width: widest[0] + height,
            align: TextAlign::Left,
        },
        Column {
            width: widest[1] + height,
            align: TextAlign::Right,
        },
    ]
}

/// The lines of a table: each space's name and area, in the order their labels were made, and
/// their total area; then each kind of opening or member in `kinds`, counted by its type; then the
/// columns in `columns` still in the model; then a total of those counts.
#[must_use]
pub fn table_words(doc: &Document, kinds: &str, columns: &[u64]) -> String {
    table_words_with(doc, kinds, columns, true)
}

/// The lines of a table, with its totals lines when `totals` is set.
fn table_lines(doc: &Document, kinds: &str, columns: &[u64], totals: bool) -> (Vec<String>, usize) {
    let mut total_rows = 0;
    let millimetres = doc.state().unit.millimetres();
    let spaces: Vec<(String, f64)> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.user_text.contains_key(OUTLINE_KEY))
        .filter_map(|o| {
            let name = o.user_text.get(NAME_KEY).cloned().unwrap_or_default();
            let outline_id: u64 = o.user_text.get(OUTLINE_KEY)?.parse().ok()?;
            let points = doc
                .state()
                .objects
                .iter()
                .find(|s| s.id == outline_id)
                .and_then(|s| s.shape.curve())
                .and_then(|curve| curve.sample().ok())?;
            Some((name, square_metres(area(&points), millimetres)))
        })
        .collect();
    let mut lines: Vec<String> = spaces
        .iter()
        .map(|(name, size)| format!("{name}\t{}", m2_text(*size)))
        .collect();
    if totals && !spaces.is_empty() {
        let total: f64 = spaces.iter().map(|(_, size)| size).sum();
        lines.push(format!("Total area\t{}", m2_text(total)));
        total_rows += 1;
    }
    let counted: Vec<(&str, usize)> = kinds
        .split(';')
        .filter_map(|pair| pair.split_once('='))
        .map(|(label, kind)| (label, count_of(doc, kind)))
        .collect();
    let picked = columns
        .iter()
        .filter(|id| doc.state().objects.iter().any(|o| o.id == **id))
        .count();
    for (label, count) in &counted {
        lines.push(format!("{label}\t{count}"));
    }
    if !columns.is_empty() {
        lines.push(format!("Columns\t{picked}"));
    }
    if totals && (!counted.is_empty() || !columns.is_empty()) {
        let total: usize = counted.iter().map(|(_, count)| count).sum::<usize>() + picked;
        lines.push(format!("Total\t{total}"));
        total_rows += 1;
    }
    (lines, total_rows)
}

/// The heading's words: the names of the table's two columns.
const HEADING: (&str, &str) = ("Name", "Area");

/// The lines of a table with its totals, as `table_lines` gives them.
pub fn table_words_with(doc: &Document, kinds: &str, columns: &[u64], totals: bool) -> String {
    table_lines(doc, kinds, columns, totals).0.join("\n")
}

/// A table's text with its heading row when `heading` is set, and how many lines are the heading
/// and how many are totals: what the text of a table carries for its rules.
#[must_use]
pub fn table_layout(
    doc: &Document,
    kinds: &str,
    columns: &[u64],
    totals: bool,
    heading: bool,
) -> (String, usize, usize) {
    let (lines, total_rows) = table_lines(doc, kinds, columns, totals);
    let mut all = Vec::new();
    if heading {
        all.push(format!("{}\t{}", HEADING.0, HEADING.1));
    }
    all.extend(lines);
    (all.join("\n"), usize::from(heading), total_rows)
}

/// How many objects are of the OPO type `kind`.
fn count_of(doc: &Document, kind: &str) -> usize {
    doc.state()
        .objects
        .iter()
        .filter(|o| matches!(&o.shape, Shape::Opo(opo) if opo.opo_type == kind))
        .count()
}

/// The ids in a comma-separated list, as a table keeps the columns picked for it.
fn ids(list: &str) -> Vec<u64> {
    list.split(',').filter_map(|id| id.parse().ok()).collect()
}

/// How a table's lines are written as CSV: the separator, whether numbers use a decimal comma,
/// and whether the `m2` unit stays on area values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CsvStyle {
    /// The field separator: `,`, `;` or a tab.
    pub separator: char,
    /// Decimal comma instead of point.
    pub decimal_comma: bool,
    /// Whether the unit stays on area values (`24.00 m2` or `24.00`).
    pub with_units: bool,
}

impl Default for CsvStyle {
    fn default() -> Self {
        Self {
            separator: ',',
            decimal_comma: false,
            with_units: true,
        }
    }
}

/// The CSV text of a table's lines, each `label<TAB>value`, as the table shows them. A decimal
/// comma with a comma separator is refused: the separator becomes a semicolon, and the returned
/// notice says so. A cell holding the separator, a quote or a line break is quoted, with its quotes
/// doubled. The text is UTF-8.
#[must_use]
pub fn table_csv(lines: &str, style: CsvStyle) -> (String, Option<&'static str>) {
    let mut style = style;
    let mut notice = None;
    if style.decimal_comma && style.separator == ',' {
        style.separator = ';';
        notice = Some(
            "The decimal comma and the comma separator would clash, so the separator is a semicolon.",
        );
    }
    let rows: Vec<String> = lines
        .lines()
        .map(|line| {
            let (label, value) = line.split_once('\t').unwrap_or((line, ""));
            let value = if style.with_units {
                value.to_owned()
            } else {
                value.strip_suffix(" m2").unwrap_or(value).to_owned()
            };
            let value = if style.decimal_comma {
                value.replace('.', ",")
            } else {
                value
            };
            let mut row = csv_cell(label, style.separator);
            if !value.is_empty() {
                row.push(style.separator);
                row.push_str(&csv_cell(&value, style.separator));
            }
            row
        })
        .collect();
    (rows.join("\n"), notice)
}

fn csv_cell(text: &str, separator: char) -> String {
    if text.contains(separator) || text.contains('"') || text.contains('\n') || text.contains('\r')
    {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::annotation::Text;
    use curva_kernel::Curve;

    fn square(width: f64, height: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [width, 0.0, 0.0],
            [width, height, 0.0],
            [0.0, height, 0.0],
        ]
    }

    #[test]
    fn area_and_perimeter_of_a_rectangle() {
        let outline = square(6000.0, 4000.0);
        assert!((area(&outline) - 24_000_000.0).abs() < 1e-6);
        assert!((perimeter(&outline) - 20_000.0).abs() < 1e-6);
    }

    #[test]
    fn the_label_follows_its_outline_when_it_is_stretched() {
        let mut doc = Document::default();
        let outline = doc.add(Curve::polyline(square(6000.0, 4000.0), true).unwrap());
        let label = doc.add_annotation(Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: String::new(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 100.0,
            font: None,
            align: crate::annotation::TextAlign::Centre,
            style: 0,
        }));
        doc.add_user_text(
            label,
            &[
                (OUTLINE_KEY.to_owned(), outline.to_string()),
                (NAME_KEY.to_owned(), "Kitchen".to_owned()),
            ],
        );
        doc.refresh_history();
        assert!(words_of(&doc, label).contains("24.00 m2"));
        doc.replace_shape(
            outline,
            Shape::Curve(Curve::polyline(square(3000.0, 4000.0), true).unwrap()),
        );
        doc.refresh_history();
        let content = words_of(&doc, label);
        assert!(content.starts_with("Kitchen\n12.00 m2"), "{content}");
    }

    fn words_of(doc: &Document, id: u64) -> String {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    #[test]
    fn a_table_follows_a_space_when_the_space_changes() {
        let mut doc = Document::default();
        let outline = doc.add(Curve::polyline(square(6000.0, 4000.0), true).unwrap());
        let text = || {
            Annotation::Text(Text {
                columns: Vec::new(),
                heading_rows: 0,
                total_rows: 0,
                content: String::new(),
                origin: [0.0; 3],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: 100.0,
                font: None,
                align: crate::annotation::TextAlign::Centre,
                style: 0,
            })
        };
        let label = doc.add_annotation(text());
        doc.add_user_text(
            label,
            &[
                (OUTLINE_KEY.to_owned(), outline.to_string()),
                (NAME_KEY.to_owned(), "Kitchen".to_owned()),
            ],
        );
        let table = doc.add_annotation(text());
        doc.add_user_text(table, &[(TABLE_KEY.to_owned(), "1".to_owned())]);
        doc.refresh_history();
        assert!(words_of(&doc, table).contains("24.00 m2"));
        doc.replace_shape(
            outline,
            Shape::Curve(Curve::polyline(square(3000.0, 4000.0), true).unwrap()),
        );
        doc.refresh_history();
        let content = words_of(&doc, table);
        assert!(content.contains("12.00 m2"), "{content}");
    }

    #[test]
    fn a_table_without_totals_has_no_total_lines() {
        let doc = Document::default();
        let with = table_words_with(&doc, "Walls=IfcWall", &[], true);
        let without = table_words_with(&doc, "Walls=IfcWall", &[], false);
        assert!(with.contains("Total\t0"), "{with}");
        assert!(!without.contains("Total"), "{without}");
        assert!(without.contains("Walls\t0"), "{without}");
    }

    #[test]
    fn a_table_keeps_its_text_style_when_a_space_changes() {
        let mut doc = Document::default();
        let outline = doc.add(Curve::polyline(square(6000.0, 4000.0), true).unwrap());
        let table = doc.add_annotation(Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: String::new(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 100.0,
            font: None,
            align: crate::annotation::TextAlign::Left,
            style: 7,
        }));
        doc.add_user_text(table, &[(TABLE_KEY.to_owned(), "1".to_owned())]);
        let label = doc.add_annotation(Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: String::new(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 100.0,
            font: None,
            align: crate::annotation::TextAlign::Centre,
            style: 0,
        }));
        doc.add_user_text(
            label,
            &[
                (OUTLINE_KEY.to_owned(), outline.to_string()),
                (NAME_KEY.to_owned(), "Kitchen".to_owned()),
            ],
        );
        doc.refresh_history();
        doc.replace_shape(
            outline,
            Shape::Curve(Curve::polyline(square(3000.0, 4000.0), true).unwrap()),
        );
        doc.refresh_history();
        let style = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == table)
            .and_then(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.style),
                _ => None,
            });
        assert_eq!(style, Some(7));
    }
}

#[cfg(test)]
mod csv_tests {
    use super::*;

    #[test]
    fn the_default_is_comma_and_point_with_the_units_kept() {
        let (csv, notice) = table_csv("Kitchen\t24.00 m2\nWalls\t3", CsvStyle::default());
        assert_eq!(csv, "Kitchen,24.00 m2\nWalls,3");
        assert_eq!(notice, None);
    }

    #[test]
    fn a_decimal_comma_with_a_comma_separator_becomes_a_semicolon_and_says_so() {
        let style = CsvStyle {
            decimal_comma: true,
            ..CsvStyle::default()
        };
        let (csv, notice) = table_csv("Kitchen\t24.00 m2", style);
        assert_eq!(csv, "Kitchen;24,00 m2");
        assert!(notice.is_some());
    }

    #[test]
    fn numbers_only_drops_the_area_unit() {
        let style = CsvStyle {
            with_units: false,
            ..CsvStyle::default()
        };
        let (csv, _) = table_csv("Kitchen\t24.00 m2", style);
        assert_eq!(csv, "Kitchen,24.00");
    }

    #[test]
    fn a_cell_with_the_separator_or_a_quote_is_quoted_and_the_quotes_doubled() {
        let style = CsvStyle {
            separator: ';',
            ..CsvStyle::default()
        };
        let (csv, _) = table_csv("Bath; WC\t1.00 m2\nSay \"hi\"\t2", style);
        assert_eq!(csv, "\"Bath; WC\";1.00 m2\n\"Say \"\"hi\"\"\";2");
    }

    #[test]
    fn the_shared_conversions_read_the_same_in_a_metre_and_a_millimetre_model() {
        // A 4 m by 6 m room: 24 m2 whether the model is in metres (1000 mm a unit) or in
        // millimetres (1 mm a unit), and a 3 m length is 3 m in both.
        assert_eq!(m2_text(square_metres(24.0, 1000.0)), "24.00 m2");
        assert_eq!(m2_text(square_metres(24_000_000.0, 1.0)), "24.00 m2");
        assert_eq!(m_text(metres(3.0, 1000.0)), "3.00 m");
        assert_eq!(m_text(metres(3000.0, 1.0)), "3.00 m");
    }

    #[test]
    fn names_with_accents_survive() {
        let (csv, _) = table_csv("Cozinha ação\t9.00 m2", CsvStyle::default());
        assert!(csv.contains("Cozinha ação"), "{csv}");
    }

    #[test]
    fn a_metre_model_writes_its_areas_in_metres() {
        let mut doc = crate::Document::default();
        doc.set_unit(crate::Unit::Metres, false);
        let outline = doc.add(
            curva_kernel::Curve::polyline(
                vec![
                    [0.0, 0.0, 0.0],
                    [6.0, 0.0, 0.0],
                    [6.0, 4.0, 0.0],
                    [0.0, 4.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        let space = doc.add(
            curva_kernel::Curve::polyline(
                vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
                false,
            )
            .unwrap(),
        );
        doc.add_user_text(
            space,
            &[
                (OUTLINE_KEY.to_owned(), outline.to_string()),
                (NAME_KEY.to_owned(), "Kitchen".to_owned()),
            ],
        );
        let lines = table_words(&doc, "", &[]);
        assert!(lines.contains("Kitchen\t24.00 m2"), "{lines}");
        let (csv, _) = table_csv(&lines, CsvStyle::default());
        assert!(csv.contains("Kitchen,24.00 m2"), "{csv}");
    }
}

#[cfg(test)]
mod table_column_tests {
    use super::{TextAlign, table_columns};

    const ROWS: &str = "Kitchen\t12.00 m2\nBathroom\t4.00 m2\n";

    #[test]
    fn a_longer_name_widens_the_label_column_and_not_the_value_column() {
        let short = table_columns("Hall\t1.00 m2\n", None, 2.0);
        let long = table_columns("A much longer room name here\t1.00 m2\n", None, 2.0);
        assert!(long[0].width > short[0].width, "label column widens");
        assert_eq!(
            long[1].width, short[1].width,
            "value column keeps its width"
        );
    }

    #[test]
    fn a_larger_text_height_widens_every_column() {
        let small = table_columns(ROWS, None, 2.0);
        let large = table_columns(ROWS, None, 4.0);
        assert!(large[0].width > small[0].width);
        assert!(large[1].width > small[1].width);
    }

    #[test]
    fn the_label_is_left_and_the_value_right_aligned() {
        let columns = table_columns(ROWS, None, 2.0);
        assert_eq!(columns[0].align, TextAlign::Left);
        assert_eq!(columns[1].align, TextAlign::Right);
    }
}
