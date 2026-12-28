//! The one selected ramp, changed by its grips, its dimensions or its rows in Properties: a corner or
//! an end is moved in plan, one flight slides sideways with its two ends so the flights either side
//! stay joined at them, or a size is set. Each change is checked before it is written: a slope
//! steeper than the steepest allowed, or a corner there is no room for, is refused with its reason,
//! and the ramp stays as it was. A change that passes is one undo step.

use curva_architecture::ramp_object::{self, RAMP_TYPE, Ramp};
use curva_architecture::ramp_path;
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

/// Why a change is refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Refusal {
    /// The object is not a ramp or is locked, or its path has no such point or flight.
    NoSuchPart,
    /// The ramp cannot be made that way.
    Ramp(ramp_object::Refusal),
}

/// A ramp's settings in the model's unit, and its path; `None` when the object is not a ramp.
#[must_use]
pub(crate) fn ramp_of(doc: &Document, id: u64) -> Option<(Ramp, Vec<Point>)> {
    let object = doc.opo_object(id).filter(|o| o.opo_type == RAMP_TYPE)?;
    let ramp = Ramp::of(&object.values, doc.state().unit.millimetres());
    Some((ramp, object.inputs.get(PATH)?.clone()))
}

fn found(doc: &Document, id: u64) -> Result<(Ramp, Vec<Point>), Refusal> {
    ramp_of(doc, id).ok_or(Refusal::NoSuchPart)
}

/// Gives a ramp these settings and this path as one undo step, once they pass the checks. Only the
/// values that changed are written.
fn write(doc: &mut Document, id: u64, ramp: Ramp, path: Vec<Point>) -> Result<(), Refusal> {
    let state = doc.state();
    let object = state.objects.iter().find(|o| o.id == id);
    if object.is_none_or(|o| o.locked || state.layer_locked(o.layer)) {
        return Err(Refusal::NoSuchPart);
    }
    ramp.check(&path).map_err(Refusal::Ramp)?;
    let (was, _) = found(doc, id)?;
    let unit = doc.state().unit.millimetres();
    let (before, after) = (was.values(unit), ramp.values(unit));
    doc.edit_opo(id, |object| {
        for (name, value) in after {
            if before.get(&name) != Some(&value) {
                object.values.insert(name, value);
            }
        }
        object.inputs.insert(PATH.to_owned(), path);
    });
    Ok(())
}

/// Whether an object with a value just typed for it can be: for a ramp, that it passes the checks.
/// Any other object takes any value.
pub(crate) fn allows(object: &OpoObject, unit: f64) -> Result<(), Refusal> {
    match object.inputs.get(PATH) {
        Some(path) if object.opo_type == RAMP_TYPE => Ramp::of(&object.values, unit)
            .check(path)
            .map_err(Refusal::Ramp),
        _ => Ok(()),
    }
}

/// Sets a flight's length, in the model's unit, by moving one of its ends along it. The end that
/// moves is the start when `near` is 0, else the end, as a typed size moves a polyline's segment.
///
/// # Errors
/// [`Refusal::NoSuchPart`] for no flight `leg` or a length not above zero, or the refusal of the
/// checks.
pub(crate) fn set_flight_length(
    doc: &mut Document,
    id: u64,
    leg: usize,
    length: f64,
    near: usize,
) -> Result<(), Refusal> {
    let (ramp, mut path) = found(doc, id)?;
    if leg + 1 >= path.len() || !length.is_finite() || length <= 0.0 {
        return Err(Refusal::NoSuchPart);
    }
    let (moving, fixed) = if near == 0 {
        (leg, leg + 1)
    } else {
        (leg + 1, leg)
    };
    let (dx, dy) = (
        path[moving][0] - path[fixed][0],
        path[moving][1] - path[fixed][1],
    );
    let now = dx.hypot(dy);
    if now <= f64::EPSILON {
        return Err(Refusal::NoSuchPart);
    }
    path[moving][0] = path[fixed][0] + dx * length / now;
    path[moving][1] = path[fixed][1] + dy * length / now;
    write(doc, id, ramp, path)
}

/// Sets a ramp's rise, in the model's unit.
///
/// # Errors
/// The refusal of the checks.
pub(crate) fn set_rise(doc: &mut Document, id: u64, rise: f64) -> Result<(), Refusal> {
    let (ramp, path) = found(doc, id)?;
    write(doc, id, Ramp { rise, ..ramp }, path)
}

/// The side of a ramp a width is pulled from, looking up it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Side {
    Left,
    Right,
}

impl Side {
    /// How far to its left a side is: 1 for the left, -1 for the right.
    pub(crate) fn sign(self) -> f64 {
        match self {
            Side::Left => 1.0,
            Side::Right => -1.0,
        }
    }
}

/// Sets a ramp's width, in the model's unit, by pulling one side: the path moves half the change
/// towards it, so the other side stays where it was.
///
/// # Errors
/// The refusal of the checks.
pub(crate) fn set_width(
    doc: &mut Document,
    id: u64,
    width: f64,
    side: Side,
) -> Result<(), Refusal> {
    let (ramp, path) = found(doc, id)?;
    let by = side.sign() * (width - ramp.width) / 2.0;
    let none = Refusal::Ramp(ramp_object::Refusal::NoRoomForCorner);
    let path = ramp_path::offset(&path, by).ok_or(none)?;
    write(doc, id, Ramp { width, ..ramp }, path)
}

/// Moves one point of a ramp's path (a corner, or an end) to `to`, seen in plan.
///
/// # Errors
/// [`Refusal::NoSuchPart`] when the path has no point at `index`, or the refusal of the checks.
pub(crate) fn move_point(
    doc: &mut Document,
    id: u64,
    index: usize,
    to: Point,
) -> Result<(), Refusal> {
    let (ramp, mut path) = found(doc, id)?;
    let point = path.get_mut(index).ok_or(Refusal::NoSuchPart)?;
    (point[0], point[1]) = (to[0], to[1]);
    write(doc, id, ramp, path)
}

/// Slides one flight of a ramp's path by `offset` in plan: both of its ends move, so the flights
/// either side stay joined at them.
///
/// # Errors
/// [`Refusal::NoSuchPart`] when the path has no flight `leg`, or the refusal of the checks.
pub(crate) fn slide_flight(
    doc: &mut Document,
    id: u64,
    leg: usize,
    offset: [f64; 2],
) -> Result<(), Refusal> {
    let (ramp, mut path) = found(doc, id)?;
    if leg + 1 >= path.len() {
        return Err(Refusal::NoSuchPart);
    }
    for end in [leg, leg + 1] {
        path[end][0] += offset[0];
        path[end][1] += offset[1];
    }
    write(doc, id, ramp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::ramp_object::Refusal as No;
    use curva_document::Unit;

    /// A ramp of 1200 mm width, 3000 mm rise, the type's own, along the given path in model units.
    fn ramp_on(doc: &mut Document, path: Vec<Point>) -> u64 {
        doc.add_opo(OpoObject::new(RAMP_TYPE).with_input(PATH, path))
    }

    fn ramp_path(doc: &Document, id: u64) -> Option<Vec<Point>> {
        ramp_of(doc, id).map(|(_, path)| path)
    }

    /// A straight ramp of `run` along x, from the origin.
    fn straight(run: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [run, 0.0, 0.0]]
    }

    #[test]
    fn moving_an_end_within_the_slope_is_one_undo_step() {
        let mut doc = Document::default();
        let ramp = ramp_on(&mut doc, straight(50000.0));
        let mark = doc.undo_mark();
        assert_eq!(move_point(&mut doc, ramp, 1, [60000.0, 0.0, 0.0]), Ok(()));
        assert_eq!(doc.undo_mark(), mark + 1, "one undo step for the drag");
        assert_eq!(
            ramp_path(&doc, ramp),
            Some(vec![[0.0; 3], [60000.0, 0.0, 0.0]])
        );
        assert!(doc.undo());
        assert_eq!(ramp_path(&doc, ramp), Some(straight(50000.0)));
    }

    #[test]
    fn an_end_pulled_too_near_is_refused_and_the_last_good_path_stays() {
        let mut doc = Document::default();
        let ramp = ramp_on(&mut doc, straight(50000.0));
        // 3000 mm over 20000 mm is 15 percent: above the steepest allowed.
        let result = move_point(&mut doc, ramp, 1, [20000.0, 0.0, 0.0]);
        assert!(matches!(result, Err(Refusal::Ramp(No::TooSteep(p))) if p > 12.0));
        assert_eq!(ramp_path(&doc, ramp), Some(straight(50000.0)));
    }

    #[test]
    fn a_flight_slides_sideways_with_its_ends_and_neighbours_stay_joined() {
        let mut doc = Document::default();
        let path = vec![
            [0.0, 0.0, 0.0],
            [20000.0, 0.0, 0.0],
            [20000.0, 20000.0, 0.0],
        ];
        let ramp = ramp_on(&mut doc, path);
        assert_eq!(slide_flight(&mut doc, ramp, 0, [0.0, 500.0]), Ok(()));
        let moved = ramp_path(&doc, ramp).expect("a path");
        assert_eq!(moved[0], [0.0, 500.0, 0.0]);
        assert_eq!(moved[1], [20000.0, 500.0, 0.0]);
        assert_eq!(
            moved[2],
            [20000.0, 20000.0, 0.0],
            "the next flight's far end holds"
        );
    }

    #[test]
    fn a_path_is_refused_when_its_corner_turns_back() {
        let mut doc = Document::default();
        let ramp = ramp_on(
            &mut doc,
            vec![[0.0; 3], [30000.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
        );
        let before = ramp_path(&doc, ramp);
        let result = move_point(&mut doc, ramp, 2, [0.0, 0.0, 0.0]);
        assert_eq!(result, Err(Refusal::Ramp(No::NoRoomForCorner)));
        assert_eq!(ramp_path(&doc, ramp), before);
    }

    #[test]
    fn the_same_limits_hold_in_metres_as_in_millimetres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let ramp = ramp_on(&mut doc, straight(50.0));
        // The ramp's values are millimetres: 3000 mm over 20 m is 15 percent.
        assert_eq!(move_point(&mut doc, ramp, 1, [50.0, 0.0, 0.0]), Ok(()));
        let result = move_point(&mut doc, ramp, 1, [20.0, 0.0, 0.0]);
        assert!(matches!(result, Err(Refusal::Ramp(No::TooSteep(_)))));
    }

    /// The left edge of a straight ramp: the path offset by half its width to the left, which is the side the
    /// builder calls positive.
    fn left_edge(doc: &Document, ramp: u64) -> Vec<Point> {
        let width = ramp_of(doc, ramp).expect("a ramp").0.width;
        ramp_path(doc, ramp)
            .expect("a path")
            .iter()
            .map(|p| [p[0], p[1] + width / 2.0, p[2]])
            .collect()
    }

    #[test]
    fn widening_from_the_right_keeps_the_left_edge_where_it_was() {
        let mut doc = Document::default();
        let ramp = ramp_on(&mut doc, straight(50000.0));
        let before = left_edge(&doc, ramp);
        assert_eq!(set_width(&mut doc, ramp, 1500.0, Side::Right), Ok(()));
        assert_eq!(left_edge(&doc, ramp), before, "the left edge does not move");
        assert_eq!(
            ramp_path(&doc, ramp),
            Some(vec![[0.0, -150.0, 0.0], [50000.0, -150.0, 0.0]])
        );
    }

    #[test]
    fn a_bent_path_moves_each_flight_the_same_distance_and_its_corner_stays_joined() {
        let mut doc = Document::default();
        let path = vec![
            [0.0, 0.0, 0.0],
            [20000.0, 0.0, 0.0],
            [20000.0, 20000.0, 0.0],
        ];
        let ramp = ramp_on(&mut doc, path);
        assert_eq!(set_width(&mut doc, ramp, 1500.0, Side::Right), Ok(()));
        let moved = ramp_path(&doc, ramp).expect("a path");
        assert_eq!(moved[0], [0.0, -150.0, 0.0]);
        assert_eq!(moved[1], [20150.0, -150.0, 0.0]);
        assert_eq!(moved[2], [20150.0, 20000.0, 0.0]);
    }

    #[test]
    fn widening_in_metres_moves_the_path_by_the_same_half_change() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let ramp = ramp_on(&mut doc, straight(50.0));
        assert_eq!(set_width(&mut doc, ramp, 1.5, Side::Right), Ok(()));
        let moved = ramp_path(&doc, ramp).expect("a path");
        assert!((moved[0][1] + 0.15).abs() < 1e-9, "{moved:?}");
    }

    #[test]
    fn a_typed_flight_length_moves_one_end_and_the_steep_one_is_refused() {
        let mut doc = Document::default();
        let ramp = ramp_on(
            &mut doc,
            vec![[0.0; 3], [20000.0, 0.0, 0.0], [20000.0, 20000.0, 0.0]],
        );
        assert_eq!(set_flight_length(&mut doc, ramp, 0, 15000.0, 1), Ok(()));
        assert_eq!(
            ramp_path(&doc, ramp).expect("a path")[1],
            [15000.0, 0.0, 0.0]
        );
        // 3000 mm over a run of 20000 is 15 percent: the one flight keeps its length.
        let straight_one = ramp_on(&mut doc, straight(30000.0));
        let result = set_flight_length(&mut doc, straight_one, 0, 20000.0, 1);
        assert!(matches!(result, Err(Refusal::Ramp(No::TooSteep(_)))));
        assert_eq!(ramp_path(&doc, straight_one), Some(straight(30000.0)));
    }

    #[test]
    fn a_typed_flight_length_in_metres_is_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let ramp = ramp_on(
            &mut doc,
            vec![[0.0; 3], [20.0, 0.0, 0.0], [20.0, 20.0, 0.0]],
        );
        assert_eq!(set_flight_length(&mut doc, ramp, 0, 15.0, 1), Ok(()));
        let moved = ramp_path(&doc, ramp).expect("a path");
        assert!((moved[1][0] - 15.0).abs() < 1e-9, "{moved:?}");
    }

    #[test]
    fn widening_from_the_left_keeps_the_right_edge_where_it_was() {
        let mut doc = Document::default();
        let ramp = ramp_on(&mut doc, straight(50000.0));
        let right_edge = |doc: &Document| -> Vec<Point> {
            let width = ramp_of(doc, ramp).expect("a ramp").0.width;
            ramp_path(doc, ramp)
                .expect("a path")
                .iter()
                .map(|p| [p[0], p[1] - width / 2.0, p[2]])
                .collect()
        };
        let before = right_edge(&doc);
        assert_eq!(set_width(&mut doc, ramp, 1500.0, Side::Left), Ok(()));
        assert_eq!(right_edge(&doc), before, "the right edge does not move");
        assert_eq!(
            ramp_path(&doc, ramp),
            Some(vec![[0.0, 150.0, 0.0], [50000.0, 150.0, 0.0]])
        );
    }

    /// Pulled 100 mm outward, an edge moves by 100 and the other edge stays, whichever is pulled:
    /// the ramp is 100 wider and its path 50 over. Its rise stays.
    #[test]
    fn a_side_pulled_out_moves_that_edge_and_leaves_the_other() {
        for (side, moved, still) in [(Side::Right, -1.0, 1.0), (Side::Left, 1.0, -1.0)] {
            let mut doc = Document::default();
            let id = ramp_on(&mut doc, straight(50000.0));
            let edge = |doc: &Document, side: f64| {
                let (ramp, path) = ramp_of(doc, id).expect("a ramp");
                path[0][1] + side * ramp.width / 2.0
            };
            let before = (edge(&doc, moved), edge(&doc, still));
            let mark = doc.undo_mark();
            assert_eq!(set_width(&mut doc, id, 1300.0, side), Ok(()));
            assert_eq!(doc.undo_mark(), mark + 1, "one undo step");
            assert!((edge(&doc, moved) - before.0 - moved * 100.0).abs() < 1e-6);
            assert!((edge(&doc, still) - before.1).abs() < 1e-6);
            let (ramp, path) = ramp_of(&doc, id).expect("a ramp");
            assert!((path[0][1] - moved * 50.0).abs() < 1e-6);
            assert!((ramp.rise - 3000.0).abs() < 1e-6);
        }
    }

    #[test]
    fn sliding_a_flight_is_one_undo_step() {
        let mut doc = Document::default();
        let id = ramp_on(&mut doc, straight(50000.0));
        let mark = doc.undo_mark();
        assert_eq!(slide_flight(&mut doc, id, 0, [0.0, 200.0]), Ok(()));
        assert_eq!(doc.undo_mark(), mark + 1);
        assert!(doc.undo());
        assert_eq!(ramp_path(&doc, id), Some(straight(50000.0)));
    }

    /// A ramp locked after it was chosen, itself or by its layer, takes no change.
    #[test]
    fn a_locked_ramp_refuses_every_change() {
        for by_layer in [false, true] {
            let mut doc = Document::default();
            let spare = doc.add_layer("Spare".to_owned());
            let id = ramp_on(&mut doc, straight(50000.0));
            let layer = doc.state().objects[0].layer;
            if by_layer {
                doc.set_current_layer(spare);
                doc.set_layer_locked(layer, true);
            } else {
                doc.lock(&[id]);
            }
            let no = Err(Refusal::NoSuchPart);
            assert_eq!(move_point(&mut doc, id, 1, [60000.0, 0.0, 0.0]), no);
            assert_eq!(slide_flight(&mut doc, id, 0, [0.0, 200.0]), no);
            assert_eq!(set_width(&mut doc, id, 1300.0, Side::Left), no);
            assert_eq!(set_rise(&mut doc, id, 2000.0), no);
            assert_eq!(ramp_path(&doc, id), Some(straight(50000.0)));
        }
    }

    /// A row in Properties goes through the same checks.
    #[test]
    fn a_value_typed_for_a_ramp_that_makes_it_too_steep_is_refused() {
        let mut object = OpoObject::new(RAMP_TYPE).with_input(PATH, straight(50.0));
        assert_eq!(allows(&object, 1000.0), Ok(()));
        object.values.insert("rise".to_owned(), 7.0.into());
        assert!(matches!(
            allows(&object, 1000.0),
            Err(Refusal::Ramp(No::TooSteep(_)))
        ));
    }

    #[test]
    fn a_point_that_is_not_on_the_path_is_refused() {
        let mut doc = Document::default();
        let ramp = ramp_on(&mut doc, straight(50000.0));
        assert_eq!(
            move_point(&mut doc, ramp, 5, [1.0; 3]),
            Err(Refusal::NoSuchPart)
        );
        assert_eq!(
            slide_flight(&mut doc, ramp, 1, [0.0, 1.0]),
            Err(Refusal::NoSuchPart)
        );
    }
}
