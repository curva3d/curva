//! The arithmetic of a guide grid: the spacings of its lines, typed as one equal spacing or as a
//! list, and the labels of its second set, which skip I and O.

/// The letters a grid labels with, in order: the alphabet without I and O, so that no label is
/// easily taken for a figure.
const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";

/// The most lines a grid makes in one set.
const MAX_LINES: usize = 100;

/// The offsets of `count` equal lines, `spacing` apart, the first at 0.
pub(crate) fn equal_offsets(count: usize, spacing: f64) -> Vec<f64> {
    (0..count).map(|k| k as f64 * spacing).collect()
}

/// The offsets of lines whose gaps are typed as a list, such as `6000, 7200, 6000`: the first line
/// at 0, each gap added to the last. `None` when a gap is not a positive number, or there are
/// none, or more than [`MAX_LINES`] lines would result.
pub(crate) fn listed_offsets(words: &str) -> Option<Vec<f64>> {
    let gaps = words
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().ok().filter(|g| g.is_finite() && *g > 0.0))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_spacing_puts_the_lines_one_spacing_apart_from_zero() {
        assert_eq!(equal_offsets(3, 6000.0), vec![0.0, 6000.0, 12000.0]);
        assert!(equal_offsets(0, 6000.0).is_empty());
    }

    #[test]
    fn a_typed_list_of_gaps_makes_one_more_line_than_gaps() {
        assert_eq!(
            listed_offsets("6000, 7200, 6000"),
            Some(vec![0.0, 6000.0, 13200.0, 19200.0])
        );
        assert_eq!(listed_offsets("3000 4500"), Some(vec![0.0, 3000.0, 7500.0]));
    }

    #[test]
    fn a_list_with_a_bad_or_empty_gap_is_refused() {
        assert_eq!(listed_offsets(""), None);
        assert_eq!(listed_offsets("6000, x"), None);
        assert_eq!(listed_offsets("6000, 0"), None);
        assert_eq!(listed_offsets("6000, -100"), None);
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
}
