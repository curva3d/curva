//! Chains of linear dimensions: dimensions that run one after another, each starting where the last
//! ends. Joining two makes one dimension whose value is the sum; splitting one at a point inside it
//! makes two. Both keep the dimension line, the style and the plane.

use super::Dimension;

const SAME: f64 = 1e-6;

fn same_point(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < tolerance)
}

fn same_plane(a: &Dimension, b: &Dimension, tolerance: f64) -> bool {
    a.kind == b.kind
        && a.style == b.style
        && same_point(a.x, b.x, tolerance)
        && same_point(a.y, b.y, tolerance)
}

/// The joined dimension when `a` ends where `b` starts, on the same plane and kind: from `a`'s start
/// to `b`'s end, on `a`'s dimension line, with the text left to be set again. `None` otherwise. Two
/// points count as one within `tolerance`, the document's unit tolerance in model units.
#[must_use]
pub fn join_chain(a: &Dimension, b: &Dimension, tolerance: f64) -> Option<Dimension> {
    if !same_plane(a, b, tolerance) || !same_point(a.second, b.first, tolerance) {
        return None;
    }
    let joined = Dimension {
        first: a.first,
        second: b.second,
        text: None,
        text_offset: None,
        ..a.clone()
    };
    // Only when they run on one line does the joined value equal the sum; a bend does not add up.
    ((joined.value() - (a.value() + b.value())).abs() < tolerance).then_some(joined)
}

/// The two dimensions a dimension makes when split at `at`, a point on the line between its
/// measured points (projected onto its measuring direction). `None` when `at` is outside them.
#[must_use]
pub fn split_chain(d: &Dimension, at: [f64; 3]) -> Option<(Dimension, Dimension)> {
    let along = d.direction();
    let span: [f64; 3] = std::array::from_fn(|i| d.second[i] - d.first[i]);
    // A dimension clicked from right to left has a negative length along its direction.
    let signed: f64 = (0..3).map(|i| span[i] * along[i]).sum();
    let sign = if signed < 0.0 { -1.0 } else { 1.0 };
    let length = signed.abs();
    let reach_signed: f64 = (0..3).map(|i| (at[i] - d.first[i]) * along[i]).sum();
    let reach = reach_signed * sign;
    if length < SAME || reach <= SAME || reach >= length - SAME {
        return None;
    }
    let cut: [f64; 3] = std::array::from_fn(|i| d.first[i] + along[i] * reach_signed);
    let part = |first, second| Dimension {
        first,
        second,
        text: None,
        text_offset: None,
        ..d.clone()
    };
    Some((part(d.first, cut), part(cut, d.second)))
}

impl crate::Document {
    fn linear_dimension(
        &self,
        id: u64,
    ) -> Option<(
        Dimension,
        u64,
        Option<crate::tie::Tie>,
        Option<crate::tie::Tie>,
    )> {
        let object = self.state().objects.iter().find(|o| o.id == id)?;
        match &object.shape {
            crate::Shape::Annotation(super::Annotation::Dimension(d)) => {
                let ties = self.ties_of(id);
                let first = ties.first().cloned().flatten();
                let second = ties.get(1).cloned().flatten();
                Some((d.clone(), object.layer, first, second))
            }
            _ => None,
        }
    }

    /// Whether `id` is a linear dimension, which the chain commands need.
    #[must_use]
    pub fn is_linear_dimension(&self, id: u64) -> bool {
        self.linear_dimension(id).is_some()
    }

    /// Joins two neighbouring dimensions into one, as one undo step. The joined dimension keeps the
    /// ties of the points that remain: the first one's start and the second one's end. Refused with a
    /// message key when they are not two dimensions that run one after another. Returns the new id.
    pub fn join_dimensions(&mut self, a: u64, b: u64) -> Result<u64, &'static str> {
        let (da, layer, a_first, a_second) = self.linear_dimension(a).ok_or(NOT_DIMENSIONS)?;
        let (db, _, b_first, b_second) = self.linear_dimension(b).ok_or(NOT_DIMENSIONS)?;
        // Picked in either order: the one that starts where the other ends goes first.
        let tolerance = self.state().unit.tolerance();
        let (joined, ties) = if let Some(joined) = join_chain(&da, &db, tolerance) {
            (joined, ties_list(a_first, b_second))
        } else {
            let joined = join_chain(&db, &da, tolerance).ok_or(NOT_CHAIN)?;
            (joined, ties_list(b_first, a_second))
        };
        let before = self.state().clone();
        self.remove(&[a, b]);
        let id = self.add_shape_on(
            crate::Shape::Annotation(super::Annotation::Dimension(joined)),
            Some(layer),
        );
        self.set_ties(id, ties);
        self.record_change(before);
        Ok(id)
    }

    /// Splits a dimension at `at`, a point between its ends, into two that add up, as one undo step.
    /// The first keeps the start tie and the second the end tie. Refused with a message key when `at`
    /// is not between the ends. Returns the two new ids.
    pub fn split_dimension(&mut self, id: u64, at: [f64; 3]) -> Result<(u64, u64), &'static str> {
        let (d, layer, first, second) = self.linear_dimension(id).ok_or(NOT_DIMENSIONS)?;
        let (left, right) = split_chain(&d, at).ok_or(OUTSIDE)?;
        let before = self.state().clone();
        self.remove(&[id]);
        let left = self.add_shape_on(
            crate::Shape::Annotation(super::Annotation::Dimension(left)),
            Some(layer),
        );
        self.set_ties(left, ties_list(first, None));
        let right = self.add_shape_on(
            crate::Shape::Annotation(super::Annotation::Dimension(right)),
            Some(layer),
        );
        self.set_ties(right, ties_list(None, second));
        self.record_change(before);
        Ok((left, right))
    }
}

/// Message keys for why a chain edit is refused.
pub const NOT_DIMENSIONS: &str = "error.dim_chain.not_dimensions";
pub const NOT_CHAIN: &str = "error.dim_chain.not_chain";
pub const OUTSIDE: &str = "error.dim_chain.outside";

fn ties_list(
    first: Option<crate::tie::Tie>,
    second: Option<crate::tie::Tie>,
) -> Vec<Option<crate::tie::Tie>> {
    if first.is_none() && second.is_none() {
        Vec::new()
    } else {
        vec![first, second]
    }
}

#[cfg(test)]
mod tests {
    use super::super::DimensionKind;
    use super::*;

    const MM: f64 = 0.01;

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
        let joined = join_chain(&a, &b, MM).expect("they run one after another");
        assert!((value(&joined) - 3500.0).abs() < 1e-9);
        assert_eq!(joined.line, a.line);
        assert_eq!(joined.text, None, "the text is set again");
    }

    #[test]
    fn dimensions_that_do_not_meet_do_not_join() {
        assert!(join_chain(&span(0.0, 2000.0), &span(2500.0, 3500.0), MM).is_none());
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

    #[test]
    fn a_dimension_clicked_from_right_to_left_splits_too() {
        let d = span(3500.0, 0.0);
        let (left, right) = split_chain(&d, [2000.0, 0.0, 0.0]).expect("inside");
        assert!((value(&left) - 1500.0).abs() < 1e-9);
        assert!((value(&right) - 2000.0).abs() < 1e-9);
        assert_eq!(left.first, d.first);
        assert_eq!(right.second, d.second);
    }

    #[test]
    fn a_bent_pair_does_not_join() {
        let mut a = span(0.0, 2000.0);
        a.kind = DimensionKind::Aligned;
        a.second = [2000.0, 1000.0, 0.0];
        let mut b = span(2000.0, 3500.0);
        b.kind = DimensionKind::Aligned;
        b.first = a.second;
        b.second = [3500.0, 1000.0, 0.0];
        assert!(
            join_chain(&a, &b, MM).is_none(),
            "the bend makes the sum wrong"
        );
    }

    #[test]
    fn joining_in_the_document_makes_one_undo_step_and_keeps_the_ends_ties() {
        let mut doc = crate::Document::default();
        let a = doc.add_annotation(super::super::Annotation::Dimension(span(0.0, 2000.0)));
        let b = doc.add_annotation(super::super::Annotation::Dimension(span(2000.0, 3500.0)));
        let _ = doc.join_dimensions(a, b).expect("a chain");
        assert_eq!(doc.state().objects.len(), 1);
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 2, "one step back to two");
    }

    #[test]
    fn points_a_hair_apart_join_in_millimetres_and_metres_by_the_units_tolerance() {
        // Millimetres: a gap of 0.004 is inside 0.01 mm; 0.02 is outside it.
        let a = span(0.0, 2000.0);
        assert!(join_chain(&a, &span(2000.004, 3500.0), MM).is_some());
        assert!(join_chain(&a, &span(2000.02, 3500.0), MM).is_none());
        // Metres: 0.0004 m is inside 0.001 m; 0.002 m is outside it.
        let metre = 0.001;
        let a = span(0.0, 2.0);
        assert!(join_chain(&a, &span(2.0004, 3.5), metre).is_some());
        assert!(join_chain(&a, &span(2.002, 3.5), metre).is_none());
    }

    #[test]
    fn the_document_joins_with_its_own_unit_tolerance() {
        let mut doc = crate::Document::default();
        doc.set_unit(crate::Unit::Metres, false);
        let a = doc.add_annotation(super::super::Annotation::Dimension(span(0.0, 2.0)));
        let b = doc.add_annotation(super::super::Annotation::Dimension(span(2.0004, 3.5)));
        assert!(doc.join_dimensions(a, b).is_ok());
    }

    #[test]
    fn only_linear_dimensions_count_as_dimensions_for_the_chain_commands() {
        let mut doc = crate::Document::default();
        let id = doc.add_annotation(super::super::Annotation::Dimension(span(0.0, 2000.0)));
        assert!(doc.is_linear_dimension(id));
        assert!(!doc.is_linear_dimension(id + 1000));
    }

    #[test]
    fn a_split_refused_outside_changes_nothing() {
        let mut doc = crate::Document::default();
        let id = doc.add_annotation(super::super::Annotation::Dimension(span(0.0, 3500.0)));
        assert_eq!(
            doc.split_dimension(id, [4000.0, 0.0, 0.0]),
            Err(super::OUTSIDE)
        );
        assert_eq!(doc.state().objects.len(), 1);
    }
}
