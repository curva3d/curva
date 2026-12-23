//! The arithmetic of a guide grid: the spacings of its lines, typed as a count and one equal
//! spacing or as a list of gaps, the lines of a grid turned from a base point, and the labels of
//! its second set, which skip I and O.

use curva_document::Unit;
use curva_document::units::parse_length;
use curva_kernel::{Curve, Point};

/// The letters a grid labels with, in order: the alphabet without I and O, so that no label is
/// easily taken for a figure.
const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";

/// The most lines a grid makes in one set.
const MAX_LINES: usize = 100;

/// The offsets of `count` equal lines, `spacing` apart, the first at 0.
pub(crate) fn equal_offsets(count: usize, spacing: f64) -> Vec<f64> {
    (0..count).map(|k| k as f64 * spacing).collect()
}

/// The offsets of lines whose gaps are typed as a list, such as `6000, 7200, 6000`, in `unit`: the
/// first line at 0, each gap added to the last. `None` when a gap is not a positive length, or
/// there are none, or more than [`MAX_LINES`] lines would result.
pub(crate) fn listed_offsets(words: &str, unit: Unit) -> Option<Vec<f64>> {
    let gaps = words
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(|s| parse_length(s, unit).filter(|g| g.is_finite() && *g > 0.0))
        .collect::<Option<Vec<f64>>>()?;
    if gaps.is_empty() || gaps.len() >= MAX_LINES {
        return None;
    }
    let mut at = 0.0;
    let mut offsets = vec![at];
    for gap in gaps {
        at += gap;
        offsets.push(at);
    }
    Some(offsets)
}

/// The offsets a grid direction is typed as: `count spacing` for equal lines, or `gaps` and a
/// list of gaps. At least two lines, at most [`MAX_LINES`], each spacing a positive length.
pub(crate) fn spec_offsets(words: &str, unit: Unit) -> Option<Vec<f64>> {
    let words = words.trim();
    if let Some(gaps) = words.strip_prefix("gaps") {
        let offsets = listed_offsets(gaps, unit)?;
        return (offsets.len() >= 2).then_some(offsets);
    }
    let mut parts = words.split_whitespace();
    let count: usize = parts.next()?.parse().ok()?;
    let spacing = parse_length(parts.next()?, unit)?;
    let fits = (2..MAX_LINES).contains(&count) && spacing.is_finite() && spacing > 0.0;
    (parts.next().is_none() && fits).then(|| equal_offsets(count, spacing))
}

/// The lines of a grid turned `angle` radians from `base`: the rows, each along the first
/// direction at one of the `rows` offsets across the second, and the columns, each along the
/// second at one of the `columns` offsets. Rows run the width of the grid, from its first column to
/// its last; columns run from the first row to the last. Lines that would have no length are left out.
pub(crate) fn grid_curves(
    base: Point,
    angle: f64,
    rows: &[f64],
    columns: &[f64],
) -> (Vec<Curve>, Vec<Curve>) {
    let width = columns.last().copied().unwrap_or(0.0);
    let height = rows.last().copied().unwrap_or(0.0);
    let row_lines = rows
        .iter()
        .filter_map(|&v| Curve::line(at(base, angle, 0.0, v), at(base, angle, width, v)).ok())
        .collect();
    let column_lines = columns
        .iter()
        .filter_map(|&u| Curve::line(at(base, angle, u, 0.0), at(base, angle, u, height)).ok())
        .collect();
    (row_lines, column_lines)
}

/// The label of the `index`th line of a set (from 0): A to H, then J, K and on, with no I or O.
/// Past the 24th it goes on as AA, AB, and so on.
pub(crate) fn letter_label(index: usize) -> String {
    let base = LETTERS.len();
    let mut n = index;
    let mut out = Vec::new();
    loop {
        out.push(LETTERS[n % base]);
        if n < base {
            break;
        }
        n = n / base - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// The label `k` steps on from `start` in a grid's set. Numbers count on; a letter counts on
/// through the alphabet, skipping I and O when `skip_io`. `None` for any other label, which the
/// caller counts on in its own way.
pub(crate) fn label_after(start: &str, k: usize, skip_io: bool) -> Option<String> {
    if let Ok(n) = start.parse::<u64>() {
        return Some((n + k as u64).to_string());
    }
    let mut chars = start.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let upper = c.to_ascii_uppercase();
    if !upper.is_ascii_uppercase() || (skip_io && (upper == 'I' || upper == 'O')) {
        return None;
    }
    let index = if skip_io {
        LETTERS.iter().position(|&l| char::from(l) == upper)?
    } else {
        usize::from(upper as u8 - b'A')
    };
    let label = if skip_io {
        letter_label(index + k)
    } else {
        let next = index + k;
        if next >= 26 {
            return None;
        }
        char::from(b'A' + next as u8).to_string()
    };
    Some(if c.is_ascii_lowercase() {
        label.to_ascii_lowercase()
    } else {
        label
    })
}

/// The point `u` along a grid's first direction and `v` along its second, from `base`, the first
/// direction turned `angle` radians about the vertical from the x axis.
pub(crate) fn at(base: [f64; 3], angle: f64, u: f64, v: f64) -> [f64; 3] {
    let (s, c) = angle.sin_cos();
    [base[0] + u * c - v * s, base[1] + u * s + v * c, base[2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Unit;

    #[test]
    fn equal_spacing_puts_the_lines_one_spacing_apart_from_zero() {
        assert_eq!(equal_offsets(3, 6000.0), vec![0.0, 6000.0, 12000.0]);
        assert!(equal_offsets(0, 6000.0).is_empty());
    }

    #[test]
    fn a_typed_list_of_gaps_makes_one_more_line_than_gaps() {
        assert_eq!(
            listed_offsets("6000, 7200, 6000", Unit::Millimetres),
            Some(vec![0.0, 6000.0, 13200.0, 19200.0])
        );
        assert_eq!(
            listed_offsets("3000 4500", Unit::Millimetres),
            Some(vec![0.0, 3000.0, 7500.0])
        );
    }

    #[test]
    fn a_list_with_a_bad_or_empty_gap_is_refused() {
        assert_eq!(listed_offsets("", Unit::Millimetres), None);
        assert_eq!(listed_offsets("6000, x", Unit::Millimetres), None);
        assert_eq!(listed_offsets("6000, 0", Unit::Millimetres), None);
        assert_eq!(listed_offsets("6000, -100", Unit::Millimetres), None);
    }

    #[test]
    fn gaps_typed_in_metres_are_metres_in_a_metre_model() {
        assert_eq!(
            listed_offsets("1m 2m", Unit::Metres),
            Some(vec![0.0, 1.0, 3.0])
        );
        // A bare number is already in the model's unit; 1000mm is one metre.
        assert_eq!(
            listed_offsets("1000mm 2000", Unit::Metres),
            Some(vec![0.0, 1.0, 2001.0])
        );
    }

    #[test]
    fn a_count_and_one_spacing_or_a_gaps_list_is_a_direction() {
        assert_eq!(
            spec_offsets("3 6000", Unit::Millimetres),
            Some(vec![0.0, 6000.0, 12000.0])
        );
        assert_eq!(
            spec_offsets("gaps 6000, 7200", Unit::Millimetres),
            Some(vec![0.0, 6000.0, 13200.0])
        );
        assert_eq!(spec_offsets("1 6000", Unit::Millimetres), None);
        assert_eq!(spec_offsets("3 0", Unit::Millimetres), None);
        assert_eq!(spec_offsets("3 6000 7", Unit::Millimetres), None);
        assert_eq!(
            spec_offsets("gaps 6000", Unit::Millimetres).map(|v| v.len()),
            Some(2)
        );
    }

    #[test]
    fn a_grid_with_an_angle_turns_its_rows_and_columns_together() {
        let (rows, columns) = grid_curves([0.0; 3], 0.0, &[0.0, 5.0], &[0.0, 10.0]);
        assert_eq!((rows.len(), columns.len()), (2, 2));
        let (rows, columns) = grid_curves(
            [0.0; 3],
            std::f64::consts::FRAC_PI_2,
            &[0.0, 5.0],
            &[0.0, 10.0],
        );
        assert_eq!((rows.len(), columns.len()), (2, 2));
        // Turned a quarter: the second column, at 10 along the first direction, runs from (0, 10)
        // to (-5, 10), where the first row's offset of 5 is across it.
        let (_, columns) = grid_curves(
            [0.0; 3],
            std::f64::consts::FRAC_PI_2,
            &[0.0, 5.0],
            &[0.0, 10.0],
        );
        let end = columns[1].sample().unwrap();
        let last = end.last().unwrap();
        assert!((last[0] + 5.0).abs() < 1e-6 && (last[1] - 10.0).abs() < 1e-6);
    }

    #[test]
    fn letters_skip_i_and_o() {
        assert_eq!(letter_label(0), "A");
        assert_eq!(letter_label(7), "H");
        assert_eq!(letter_label(8), "J");
        assert_eq!(letter_label(13), "P");
        assert_eq!(letter_label(23), "Z");
        assert_eq!(letter_label(24), "AA");
    }

    #[test]
    fn labels_count_on_and_skip_i_and_o_when_asked() {
        assert_eq!(label_after("1", 2, true).as_deref(), Some("3"));
        assert_eq!(label_after("A", 7, true).as_deref(), Some("H"));
        assert_eq!(label_after("H", 1, true).as_deref(), Some("J"));
        assert_eq!(label_after("H", 1, false).as_deref(), Some("I"));
        assert_eq!(label_after("g", 1, true).as_deref(), Some("h"));
        assert_eq!(label_after("I", 1, true), None);
        assert_eq!(label_after("G3", 1, true), None);
    }

    #[test]
    fn a_grid_turned_by_an_angle_keeps_its_spacing() {
        let base = [1000.0, 2000.0, 0.0];
        let p = at(base, 0.0, 6000.0, 0.0);
        assert!((p[0] - 7000.0).abs() < 1e-9 && (p[1] - 2000.0).abs() < 1e-9);
        let q = at(base, std::f64::consts::FRAC_PI_2, 6000.0, 0.0);
        assert!((q[0] - 1000.0).abs() < 1e-9 && (q[1] - 8000.0).abs() < 1e-9);
    }
}
