//! A stair's side grips (item one of `check/stair-edit`): one grip on each side of its first flight, which sets that
//! side's width alone while the other side stays. Widths are kept in metres, as the stair's own values are; a side
//! narrower than [`MIN_SIDE_M`] is refused, and the stair keeps its width.

use curva_architecture::stairs;
use curva_commands::Message;
use curva_document::Document;
use curva_kernel::Point;

/// The narrowest a side of a stair may be, in metres.
pub(crate) const MIN_SIDE_M: f64 = 0.5;

/// The key of the left side's width, in metres.
const LEFT: &str = "left_width";
/// The key of the right side's width, in metres.
const RIGHT: &str = "right_width";

/// Metres in one model unit, for a model whose unit is `unit_mm` millimetres.
fn metres_per_unit(unit_mm: f64) -> f64 {
    unit_mm / 1000.0
}

/// The unit normal of the first flight, on its left or on its right, in plan.
fn side_normal(path: &[Point], left: bool) -> Option<[f64; 2]> {
    let (a, b) = (path.first()?, path.get(1)?);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if len < 1e-9 {
        return None;
    }
    let n = [-dy / len, dx / len];
    Some(if left { n } else { [-n[0], -n[1]] })
}

/// The middle of the first flight, in plan.
fn middle(path: &[Point]) -> Option<[f64; 2]> {
    let (a, b) = (path.first()?, path.get(1)?);
    Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
}

/// Where a side's grip sits: the middle of the first flight, out from the centre line by that side's width.
pub(crate) fn side_grip(path: &[Point], left: bool, width_m: f64, unit_mm: f64) -> Option<Point> {
    let n = side_normal(path, left)?;
    let m = middle(path)?;
    let out = width_m / metres_per_unit(unit_mm);
    Some([m[0] + n[0] * out, m[1] + n[1] * out, path[0][2]])
}

/// The width a pointer sets for a side: how far the pointer is from the centre line, along that side, in metres.
pub(crate) fn width_at(path: &[Point], left: bool, at: Point, unit_mm: f64) -> Option<f64> {
    let n = side_normal(path, left)?;
    let m = middle(path)?;
    let across = (at[0] - m[0]) * n[0] + (at[1] - m[1]) * n[1];
    Some(across * metres_per_unit(unit_mm))
}

/// Sets one side's width in metres, as one undo step, and leaves the other side as it was. `Ok(false)` when `id`
/// is not a stair; `Err` when the side is narrower than [`MIN_SIDE_M`], and the stair stays as it was.
pub(crate) fn set_side_width(
    doc: &mut Document,
    id: u64,
    left: bool,
    metres: f64,
) -> Result<bool, Message> {
    let is_stair = doc
        .opo_object(id)
        .is_some_and(|o| stairs::is_stair(&o.opo_type));
    if !is_stair {
        return Ok(false);
    }
    if metres < MIN_SIDE_M {
        return Err(Message::with(
            "warn.stair.side_width",
            vec![format!("{MIN_SIDE_M:.2}")],
        ));
    }
    let key = if left { LEFT } else { RIGHT };
    doc.edit_opo(id, |stair| {
        stair.values.insert(key.to_owned(), metres.into());
    });
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::stairs::PATH;
    use curva_document::opo::OpoObject;

    /// A straight stair along x, 1 m wide, its first flight 4 m long, in the given model unit.
    fn one_stair(length: f64) -> (Document, u64) {
        let mut doc = Document::default();
        let mut stair = OpoObject::new(stairs::STRAIGHT)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]);
        stair.values.insert(LEFT.to_owned(), 0.5.into());
        stair.values.insert(RIGHT.to_owned(), 0.5.into());
        let id = doc.add_opo(stair);
        (doc, id)
    }

    #[test]
    fn in_millimetres_each_grip_sits_on_its_side_of_the_centre_line() {
        let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let left = side_grip(&path, true, 0.5, 1.0).expect("a left grip");
        let right = side_grip(&path, false, 0.5, 1.0).expect("a right grip");
        assert_eq!((left[0], left[1]), (2000.0, 500.0));
        assert_eq!((right[0], right[1]), (2000.0, -500.0));
    }

    #[test]
    fn in_metres_the_same_grips_sit_half_a_metre_out() {
        let path = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
        let left = side_grip(&path, true, 0.5, 1000.0).expect("a left grip");
        assert!((left[0] - 2.0).abs() < 1e-9 && (left[1] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_pointer_sets_the_width_of_its_own_side_in_metres() {
        let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let left = width_at(&path, true, [2000.0, 1000.0, 0.0], 1.0).expect("a width");
        let right = width_at(&path, false, [2000.0, -750.0, 0.0], 1.0).expect("a width");
        assert!((left - 1.0).abs() < 1e-9);
        assert!((right - 0.75).abs() < 1e-9);
    }

    #[test]
    fn setting_one_side_leaves_the_other_as_it_was_in_both_units() {
        for (length, unit) in [(4000.0, 1.0), (4.0, 1000.0)] {
            let (mut doc, id) = one_stair(length);
            assert!(matches!(set_side_width(&mut doc, id, true, 0.8), Ok(true)), "unit {unit}");
            let values = &doc.opo_object(id).expect("the stair").values;
            assert_eq!(values.get(LEFT).and_then(|v| v.as_f64()), Some(0.8));
            assert_eq!(values.get(RIGHT).and_then(|v| v.as_f64()), Some(0.5));
        }
    }

    #[test]
    fn a_side_narrower_than_the_minimum_is_refused_and_the_stair_keeps_its_width() {
        let (mut doc, id) = one_stair(4000.0);
        assert!(set_side_width(&mut doc, id, false, 0.3).is_err());
        let values = &doc.opo_object(id).expect("the stair").values;
        assert_eq!(values.get(RIGHT).and_then(|v| v.as_f64()), Some(0.5));
    }
}
