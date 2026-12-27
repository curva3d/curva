//! Chains of linear dimensions: dimensions that run one after another, each starting where the last
//! ends. Joining two makes one dimension whose value is the sum; splitting one at a point inside it
//! makes two. Both keep the dimension line, the style and the plane.

use super::{Dimension, DimensionKind};

const SAME: f64 = 1e-6;

fn same_point(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < SAME)
}

fn same_plane(a: &Dimension, b: &Dimension) -> bool {
    a.kind == b.kind && a.style == b.style && same_point(a.x, b.x) && same_point(a.y, b.y)
}

/// The joined dimension when `a` ends where `b` starts, on the same plane and kind: from `a`'s start
/// to `b`'s end, on `a`'s dimension line, with the text left to be set again. `None` otherwise.
#[must_use]
pub fn join_chain(a: &Dimension, b: &Dimension) -> Option<Dimension> {
    if !same_plane(a, b) || !same_point(a.second, b.first) {
        return None;
    }
    Some(Dimension {
        first: a.first,
        second: b.second,
        text: None,
        text_offset: None,
        ..a.clone()
    })
}

/// The two dimensions a dimension makes when split at `at`, a point on the line between its
/// measured points (projected onto its measuring direction). `None` when `at` is outside them.
#[must_use]
pub fn split_chain(d: &Dimension, at: [f64; 3]) -> Option<(Dimension, Dimension)> {
    let along = d.direction();
    let span: [f64; 3] = std::array::from_fn(|i| d.second[i] - d.first[i]);
    let length: f64 = (0..3).map(|i| span[i] * along[i]).sum();
    let reach: f64 = (0..3).map(|i| (at[i] - d.first[i]) * along[i]).sum();
    if length.abs() < SAME || reach <= SAME || reach >= length - SAME {
        return None;
    }
    let cut: [f64; 3] = std::array::from_fn(|i| d.first[i] + along[i] * reach);
    let part = |first, second| Dimension {
        first,
        second,
        text: None,
        text_offset: None,
        ..d.clone()
    };
    Some((part(d.first, cut), part(cut, d.second)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(first: f64, second: f64) -> Dimension {
        Dimension {
            kind: DimensionKind::Horizontal,
            first: [first, 0.0, 0.0],
            second: [second, 0.0, 0.0],
            line: [0.0, 300.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: Some("Hall <>".to_owned()),
            text_offset: Some([0.0, 50.0]),
        }
    }

    fn value(d: &Dimension) -> f64 {
        let along = d.direction();
        (0..3)
            .map(|i| (d.second[i] - d.first[i]) * along[i])
            .sum::<f64>()
            .abs()
    }

    #[test]
    fn two_dimensions_join_into_their_sum() {
        let a = span(0.0, 2000.0);
        let b = span(2000.0, 3500.0);
        let joined = join_chain(&a, &b).expect("they run one after another");
        assert!((value(&joined) - 3500.0).abs() < 1e-9);
        assert_eq!(joined.line, a.line);
        assert_eq!(joined.text, None, "the text is set again");
    }

    #[test]
    fn dimensions_that_do_not_meet_do_not_join() {
        assert!(join_chain(&span(0.0, 2000.0), &span(2500.0, 3500.0)).is_none());
    }

    #[test]
    fn a_point_inside_one_makes_two_that_add_up() {
        let d = span(0.0, 3500.0);
        let (left, right) = split_chain(&d, [2000.0, 0.0, 0.0]).expect("inside");
        assert!((value(&left) - 2000.0).abs() < 1e-9);
        assert!((value(&right) - 1500.0).abs() < 1e-9);
        assert_eq!(left.line, d.line);
    }

    #[test]
    fn a_point_outside_does_not_split() {
        assert!(split_chain(&span(0.0, 3500.0), [4000.0, 0.0, 0.0]).is_none());
        assert!(split_chain(&span(0.0, 3500.0), [0.0, 0.0, 0.0]).is_none());
    }
}
