//! The CSV of a schedule. Each cell is its own column, and a numeric column's unit moves into its
//! heading, so the numbers are plain for a spreadsheet. The total line is left out, so the sums in a
//! sheet are not counted twice. A cell holding the separator, a quote or a line break is quoted.

use crate::spaces::{CsvStyle, csv_cell};

/// The CSV of a schedule's text, one line a row and tabs between the cells. `heading` says whether
/// its first line holds the column titles. Returns the text and a notice when the separator changed.
#[must_use]
pub fn schedule_csv(
    text: &str,
    heading: bool,
    totals: bool,
    style: CsvStyle,
) -> (String, Option<&'static str>) {
    let mut style = style;
    let mut notice = None;
    if style.decimal_comma && style.separator == ',' {
        style.separator = ';';
        notice = Some(
            "The decimal comma and the comma separator would clash, so the separator is a semicolon.",
        );
    }
    let mut lines: Vec<&str> = text.lines().collect();
    if totals {
        lines.pop();
    }
    let mut grid: Vec<Vec<String>> = lines
        .iter()
        .map(|line| line.split('\t').map(str::to_owned).collect())
        .collect();
    let mut head = if heading && !grid.is_empty() {
        grid.remove(0)
    } else {
        Vec::new()
    };
    let columns = grid.iter().map(Vec::len).max().unwrap_or(0);
    for col in 0..columns {
        let Some(unit) = common_unit(grid.iter().filter_map(|row| row.get(col))) else {
            continue;
        };
        for row in &mut grid {
            if let Some(cell) = row.get_mut(col) {
                if let Some((number, _)) = split_number_unit(cell) {
                    *cell = number.to_owned();
                }
            }
        }
        if let Some(title) = head.get_mut(col) {
            *title = format!("{title} ({unit})");
        }
    }
    if style.decimal_comma {
        for cell in grid.iter_mut().flatten().chain(head.iter_mut()) {
            if cell.parse::<f64>().is_ok() {
                *cell = cell.replace('.', ",");
            }
        }
    }
    let mut rows = Vec::new();
    if !head.is_empty() {
        rows.push(join(&head, style.separator));
    }
    rows.extend(grid.iter().map(|row| join(row, style.separator)));
    (rows.join("\n"), notice)
}

fn join(cells: &[String], separator: char) -> String {
    cells
        .iter()
        .map(|cell| csv_cell(cell, separator))
        .collect::<Vec<_>>()
        .join(&separator.to_string())
}

/// `1200.000 mm` is `("1200.000", "mm")`: a number and a unit with no space inside it.
fn split_number_unit(cell: &str) -> Option<(&str, &str)> {
    let (number, unit) = cell.rsplit_once(' ')?;
    let unit_ok = !unit.is_empty()
        && unit
            .chars()
            .all(|c| c.is_alphabetic() || c == '²' || c == '³');
    (number.parse::<f64>().is_ok() && unit_ok).then_some((number, unit))
}

/// The unit every non-empty cell of a column ends with, when all of them do and it is one unit.
fn common_unit<'a>(cells: impl Iterator<Item = &'a String>) -> Option<String> {
    let mut unit: Option<String> = None;
    for cell in cells.filter(|cell| !cell.is_empty()) {
        let (_, this) = split_number_unit(cell)?;
        match &unit {
            None => unit = Some(this.to_owned()),
            Some(found) if found != this => return None,
            Some(_) => {}
        }
    }
    unit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> CsvStyle {
        CsvStyle::default()
    }

    #[test]
    fn a_unit_moves_into_the_heading_and_the_numbers_stay_plain() {
        let text = "Name\tArea\nHall\t24.000 m²\nDen\t9.500 m²";
        let (csv, notice) = schedule_csv(text, true, false, style());
        assert_eq!(csv, "Name,Area (m²)\nHall,24.000\nDen,9.500");
        assert!(notice.is_none());
    }

    #[test]
    fn a_column_with_mixed_units_keeps_its_cells() {
        let text = "Name\tLength\nA\t1200.000 mm\nB\t3.000 m";
        let (csv, _) = schedule_csv(text, true, false, style());
        assert_eq!(csv, "Name,Length\nA,1200.000 mm\nB,3.000 m");
    }

    #[test]
    fn a_cell_with_a_comma_or_a_quote_is_quoted() {
        let text = "Name\tNote\nHall\tBrick, painted\nDen\tsaid \"no\"";
        let (csv, _) = schedule_csv(text, true, false, style());
        assert_eq!(
            csv,
            "Name,Note\nHall,\"Brick, painted\"\nDen,\"said \"\"no\"\"\""
        );
    }

    #[test]
    fn the_total_line_is_left_out() {
        let text = "Name\tArea\nHall\t24.000 m²\nTotal\t24.000 m²";
        let (csv, _) = schedule_csv(text, true, true, style());
        assert_eq!(csv, "Name,Area (m²)\nHall,24.000");
    }

    #[test]
    fn a_decimal_comma_moves_the_separator_to_a_semicolon() {
        let text = "Name\tArea\nHall\t24.000 m²";
        let style = CsvStyle {
            decimal_comma: true,
            ..CsvStyle::default()
        };
        let (csv, notice) = schedule_csv(text, true, false, style);
        assert_eq!(csv, "Name;Area (m²)\nHall;24,000");
        assert!(notice.is_some());
    }

    #[test]
    fn a_text_column_has_no_unit_and_keeps_its_heading() {
        let text = "Fire rating\nFD30\nFD60";
        let (csv, _) = schedule_csv(text, true, false, style());
        assert_eq!(csv, "Fire rating\nFD30\nFD60");
    }
}

#[cfg(test)]
mod total_tests {
    use super::*;

    #[test]
    fn a_row_tagged_total_stays_when_the_schedule_has_no_totals_line() {
        let text = "Name\tArea\nHall\t24.000 m²\nTotal\t9.000 m²";
        let (csv, _) = schedule_csv(text, true, false, CsvStyle::default());
        assert_eq!(csv, "Name,Area (m²)\nHall,24.000\nTotal,9.000");
    }
}
