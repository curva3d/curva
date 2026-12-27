//! A table's settings read from its marks, and the lines a table has as cells, with its CSV and text.

use super::*;

/// A table's settings, read from the user text it is marked with: its schedule, the kinds it lists,
/// its columns, whether it has a heading and totals, and its view of the model.
pub struct Settings<'a> {
    /// The schedule's name: doors, windows, walls or slabs.
    pub schedule: &'a str,
    /// The kinds of object the table lists, as its user text keeps them.
    pub kinds: &'a str,
    /// The columns the table shows, as a comma list of keys.
    pub list: &'a str,
    /// Whether the table has its heading row.
    pub heading: bool,
    /// Whether the table has its totals line.
    pub totals: bool,
    /// The headings a table gives its columns by hand, as `key=heading` lines.
    pub titles: &'a str,
    /// How many rows are left out from the top: a table that carries on a longer one, under its heading.
    pub from: usize,
    /// How many rows the table shows from its first row; zero for all of them.
    pub rows: usize,
    /// The widths the table's columns are set to by hand, one for each shown column; empty if none.
    pub widths: Vec<Option<f64>>,
    /// The view of the model the table shows: its level, filter, sort and grouping.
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
    /// Each line's cells, in the columns' order.
    pub cells: Vec<Vec<String>>,
    /// How many lines at the top are the heading.
    pub heading_rows: usize,
    /// How many lines at the bottom are totals.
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
    let rows = table_rows(doc, &types, settings.schedule, &fields, &settings.view);
    let heading_rows = usize::from(settings.heading);
    let take = if settings.rows == 0 {
        usize::MAX
    } else {
        settings.rows
    };
    let shown: Vec<TableRow> = rows
        .iter()
        .skip(settings.from)
        .take(take)
        .cloned()
        .collect();
    let objects: Vec<Option<u64>> = shown.iter().map(|row| row.id).collect();
    // Only the last part of a table shows its totals line, and it sums the whole table.
    let last = settings.from + shown.len() >= rows.len();
    let total_rows = usize::from(settings.totals && last && !rows.is_empty());
    let totals_line = (total_rows == 1).then(|| totals_row(&fields, &rows));
    let mut cells: Vec<Vec<String>> = Vec::new();
    if settings.heading {
        cells.push(
            fields
                .iter()
                .map(|field| title_of(settings.titles, field.key, field.title))
                .collect(),
        );
    }
    cells.extend(shown.into_iter().map(|row| row.cells));
    cells.extend(totals_line);
    Lines {
        cells,
        heading_rows,
        total_rows,
        objects,
    }
}

/// The cells of a table's lines, one line a row with tabs between the cells.
pub(super) fn joined(cells: &[Vec<String>]) -> String {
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

/// A table as CSV: its heading and its rows, with the cells as the drawing has them, numbers with a
/// point for the decimal mark. The totals line is left out, as it is a line of the drawing and not
/// one of the list. None when the marks name no schedule.
#[must_use]
pub fn table_csv(doc: &Document, marks: &BTreeMap<String, String>) -> Option<String> {
    table_csv_with(doc, marks, CsvStyle::default()).map(|(csv, _)| csv)
}

/// How a table's CSV is written: its separator, whether numbers take a decimal comma, and whether
/// the `m2` unit stays on area cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CsvStyle {
    /// The field separator: `,`, `;` or a tab.
    pub separator: char,
    /// A decimal comma in numbers instead of a point.
    pub decimal_comma: bool,
    /// Whether the unit stays on area cells (`24.00 m2`) or only the numbers are written.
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

/// A cell as CSV in `style`: its unit and decimal mark as the style asks, then quoted when it holds
/// the separator, a quote or a line break, with its quotes doubled.
fn csv_field(cell: &str, style: CsvStyle) -> String {
    let mut text = if style.with_units {
        cell.to_owned()
    } else {
        cell.strip_suffix(" m2").unwrap_or(cell).to_owned()
    };
    if style.decimal_comma && text.trim().parse::<f64>().is_ok() {
        text = text.replace('.', ",");
    }
    if text.contains([style.separator, '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// A table as CSV in `style`, with a notice when the style had to change: a decimal comma with a
/// comma separator would clash, so the separator becomes a semicolon. None when the marks name no
/// schedule. The totals line is left out, as it is a line of the drawing and not one of the list.
#[must_use]
pub fn table_csv_with(
    doc: &Document,
    marks: &BTreeMap<String, String>,
    style: CsvStyle,
) -> Option<(String, Option<&'static str>)> {
    let mut settings = Settings::of(marks)?;
    settings.from = doc.continued_start(marks, 0);
    let table = lines(doc, &settings);
    let mut style = style;
    let mut notice = None;
    if style.decimal_comma && style.separator == ',' {
        style.separator = ';';
        notice = Some(
            "The decimal comma and the comma separator would clash, so the separator is a semicolon.",
        );
    }
    let separator = style.separator.to_string();
    let kept = table.cells.len() - table.total_rows;
    let rows: Vec<String> = table.cells[..kept]
        .iter()
        .map(|line| {
            line.iter()
                .map(|cell| csv_field(cell, style))
                .collect::<Vec<_>>()
                .join(&separator)
        })
        .collect();
    Some((rows.join("\r\n"), notice))
}
