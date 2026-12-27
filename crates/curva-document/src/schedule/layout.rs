//! Table layout: the columns' widths and alignments, the hidden columns, and the wrapping of cells.

use super::*;

pub(super) fn align_letter(align: &TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "L",
        TextAlign::Centre => "C",
        TextAlign::Right => "R",
    }
}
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
pub(super) fn hand_set(columns: &mut [Column], user_text: &BTreeMap<String, String>) {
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
