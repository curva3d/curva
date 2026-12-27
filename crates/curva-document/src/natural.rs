//! Natural order for numbers and names: runs of digits compare by their value, so `2` comes before
//! `10` and `1.2` before `1.10`; other text compares as text. The tables, the tags and the sheets
//! sort what they number with this one order.

use std::cmp::Ordering;

/// One run of a string: digits, which compare by value, or other text, which compares as text.
#[derive(Debug, PartialEq, Eq)]
enum Run<'a> {
    Digits(&'a str),
    Text(&'a str),
}

/// The runs of `s`, in order.
fn runs(s: &str) -> Vec<Run<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut digits: Option<bool> = None;
    for (at, c) in s.char_indices() {
        let is_digit = c.is_ascii_digit();
        if digits.is_some_and(|d| d != is_digit) {
            out.push(run_of(&s[start..at], digits == Some(true)));
            start = at;
        }
        digits = Some(is_digit);
    }
    if digits.is_some() {
        out.push(run_of(&s[start..], digits == Some(true)));
    }
    out
}

fn run_of(text: &str, digits: bool) -> Run<'_> {
    if digits { Run::Digits(text) } else { Run::Text(text) }
}

/// Two digit runs by value, however many zeros they start with.
fn digits_order(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

/// The natural order of two strings: their runs in turn, digits by value and text as text, and a
/// shorter string first when one is the start of the other.
#[must_use]
pub fn natural_order(a: &str, b: &str) -> Ordering {
    let (ra, rb) = (runs(a), runs(b));
    for (x, y) in ra.iter().zip(rb.iter()) {
        let order = match (x, y) {
            (Run::Digits(p), Run::Digits(q)) => digits_order(p, q),
            (Run::Text(p), Run::Text(q)) => p.cmp(q),
            (Run::Digits(_), Run::Text(_)) => Ordering::Less,
            (Run::Text(_), Run::Digits(_)) => Ordering::Greater,
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    ra.len().cmp(&rb.len())
}

#[cfg(test)]
mod tests {
    use super::natural_order;
    use std::cmp::Ordering::{Equal, Greater, Less};

    #[test]
    fn numbers_compare_by_value_and_points_by_their_parts() {
        assert_eq!(natural_order("2", "10"), Less);
        assert_eq!(natural_order("1.2", "1.10"), Less);
        assert_eq!(natural_order("1.10", "1.9"), Greater);
        assert_eq!(natural_order("D-1.01", "D-1.10"), Less);
        assert_eq!(natural_order("007", "7"), Equal);
    }

    #[test]
    fn text_compares_as_text_and_a_number_run_comes_first() {
        assert_eq!(natural_order("Ground", "Upper"), Less);
        assert_eq!(natural_order("1 Ground", "Ground"), Less);
    }
}
