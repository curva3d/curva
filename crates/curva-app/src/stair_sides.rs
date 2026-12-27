//! A stair's side grips (item one of `check/stair-edit`): one grip on each side of its first flight, which sets that
//! side's width alone while the other side stays. Widths are kept in metres, as the stair's own values are. The
//! minimum counts for the whole width: a side may go down to the centre line, but the two sides together must be at
//! least [`MIN_TOTAL_M`], or the drag is refused and the stair keeps its width.

use curva_architecture::stairs;
use curva_commands::Message;
use curva_document::Document;
use curva_kernel::Point;

/// The narrowest a whole stair may be, in metres, counting both sides.
pub(crate) const MIN_TOTAL_M: f64 = 0.5;

/// The key of the left side's width, in metres.
const LEFT: &str = "left_width";
/// The key of the right side's width, in metres.
const RIGHT: &str = "right_width";

/// The width a side is taken to have when the stair has no value written for it: half a metre.
const DEFAULT_SIDE_M: f64 = 0.5;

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

/// The width of one side of a stair, in metres, as the stair has it.
fn side_of(values: &serde_json::Map<String, serde_json::Value>, key: &str) -> f64 {
    values
        .get(key)
        .and_then(|v| v.as_f64())
        .unwrap_or(DEFAULT_SIDE_M)
}

/// Sets one side's width in metres, as one undo step, and leaves the other side as it was. `Ok(false)` when `id`
/// is not a stair. `Err` when the side would be negative, or the whole stair would be narrower than
/// [`MIN_TOTAL_M`]; the stair then stays as it was.
pub(crate) fn set_side_width(
    doc: &mut Document,
    id: u64,
    left: bool,
    metres: f64,
) -> Result<bool, Message> {
    let Some(stair) = doc
        .opo_object(id)
        .filter(|o| stairs::is_stair(&o.opo_type))
    else {
        return Ok(false);
    };
    let (key, other) = if left { (LEFT, RIGHT) } else { (RIGHT, LEFT) };
    let total = metres + side_of(&stair.values, other);
    if metres < 0.0 || total < MIN_TOTAL_M {
        return Err(Message::with(
            "warn.stair.side_width",
            vec![format!("{MIN_TOTAL_M:.2}")],
        ));
    }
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

    /// A straight stair along x, with the given sides in metres, its first flight the given length.
    fn stair_with_sides(length: f64, left: f64, right: f64) -> (Document, u64) {
        let mut doc = Document::default();
        let mut stair = OpoObject::new(stairs::STRAIGHT)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]);
        stair.values.insert(LEFT.to_owned(), left.into());
        stair.values.insert(RIGHT.to_owned(), right.into());
        let id = doc.add_opo(stair);
        (doc, id)
    }

    fn side(doc: &Document, id: u64, key: &str) -> Option<f64> {
        doc.opo_object(id)
            .and_then(|o| o.values.get(key))
            .and_then(|v| v.as_f64())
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
            let (mut doc, id) = stair_with_sides(length, 0.5, 0.5);
            assert!(
                matches!(set_side_width(&mut doc, id, true, 0.8), Ok(true)),
                "unit {unit}"
            );
            assert_eq!(side(&doc, id, LEFT), Some(0.8));
            assert_eq!(side(&doc, id, RIGHT), Some(0.5));
        }
    }

    #[test]
    fn an_eight_hundred_stair_pulled_in_to_seven_hundred_from_one_side_is_accepted() {
        // 800 mm between walls: 400 mm each side of the centre line. Pull the left side in to 300 mm,
        // so the whole stair is 700 mm; the right side stays at 400 mm.
        let (mut doc, id) = stair_with_sides(4.0, 0.4, 0.4);
        assert!(matches!(set_side_width(&mut doc, id, true, 0.3), Ok(true)));
        assert_eq!(side(&doc, id, LEFT), Some(0.3));
        assert_eq!(side(&doc, id, RIGHT), Some(0.4));
    }

    #[test]
    fn a_side_may_reach_the_centre_line_while_the_whole_stays_at_least_half_a_metre() {
        let (mut doc, id) = stair_with_sides(4.0, 0.5, 0.5);
        assert!(matches!(set_side_width(&mut doc, id, false, 0.0), Ok(true)));
        assert_eq!(side(&doc, id, RIGHT), Some(0.0));
    }

    #[test]
    fn a_stair_narrower_than_half_a_metre_in_all_is_refused_and_keeps_its_width() {
        let (mut doc, id) = stair_with_sides(4.0, 0.5, 0.0);
        assert!(set_side_width(&mut doc, id, true, 0.45).is_err());
        assert_eq!(side(&doc, id, LEFT), Some(0.5));
    }

    #[test]
    fn a_negative_side_is_refused() {
        let (mut doc, id) = stair_with_sides(4.0, 0.5, 0.5);
        assert!(set_side_width(&mut doc, id, false, -0.1).is_err());
        assert_eq!(side(&doc, id, RIGHT), Some(0.5));
    }
}
