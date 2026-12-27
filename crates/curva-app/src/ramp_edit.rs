//! The path of the one selected ramp, changed by its grips: a corner or an end is moved in plan, or one
//! flight slides sideways with its two ends, so the flights either side stay joined at them. Each change is
//! checked before it is written: a slope steeper than the steepest allowed, or a corner that turns the path
//! back on itself, is refused with its reason, and the ramp keeps its last good path. A change that passes is
//! one undo step.

use curva_architecture::ramp_object::{self, MAX_PERCENT, RAMP_TYPE, Values};
use curva_document::Document;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// Why a path change is refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Refusal {
    /// The object is not a ramp.
    NotARamp,
    /// The path has no point or flight at that place.
    NoSuchPoint,
    /// The slope would be steeper than the steepest allowed, in percent.
    TooSteep(f64),
    /// A corner turns the path back on itself, leaving a flight with no run.
    TurnsBack,
}

/// The path of a ramp, or `None` when the object is not a ramp.
#[must_use]
pub(crate) fn ramp_path(doc: &Document, ramp: u64) -> Option<Vec<Point>> {
    let object = doc.opo_object(ramp).filter(|o| o.opo_type == RAMP_TYPE)?;
    object.inputs.get(PATH).cloned()
}

/// Checks a path against a ramp's rise and width, in model units: its corners fit, and its slope is within
/// the steepest allowed.
fn check(values: &Values, unit: f64, path: &[Point]) -> Result<(), Refusal> {
    let model = ramp_object::in_model_units(values, unit);
    let width = ramp_object::number(&model, "width").unwrap_or(0.0);
    if !ramp_object::corners_fit(path, width) {
        return Err(Refusal::TurnsBack);
    }
    match ramp_object::slope(&model, path) {
        Some(slope) if slope * 100.0 > MAX_PERCENT => Err(Refusal::TooSteep(slope * 100.0)),
        _ => Ok(()),
    }
}

/// Writes a new path for a ramp as one undo step, once the change passes the checks.
///
/// # Errors
/// [`Refusal::NotARamp`] for another object, or the reason the path is refused; the ramp is left as it was.
pub(crate) fn set_path(doc: &mut Document, ramp: u64, path: Vec<Point>) -> Result<(), Refusal> {
    let unit = doc.state().unit.millimetres();
    let values = doc
        .opo_object(ramp)
        .filter(|o| o.opo_type == RAMP_TYPE)
        .map(|o| o.values.clone())
        .ok_or(Refusal::NotARamp)?;
    check(&values, unit, &path)?;
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    doc.edit_opo(ramp, |o| {
        o.inputs.insert(PATH.to_owned(), path);
    });
    doc.squash_undo(mark, before);
    Ok(())
}

/// Moves one point of a ramp's path (a corner, or an end) to `to`, as one undo step.
///
/// # Errors
/// The refusal of [`set_path`], or [`Refusal::NoSuchPoint`] when the path has no point at `index`.
pub(crate) fn move_point(
    doc: &mut Document,
    ramp: u64,
    index: usize,
    to: Point,
) -> Result<(), Refusal> {
    let mut path = ramp_path(doc, ramp).ok_or(Refusal::NotARamp)?;
    *path.get_mut(index).ok_or(Refusal::NoSuchPoint)? = to;
    set_path(doc, ramp, path)
}

/// Slides one flight of a ramp's path sideways by `offset`: both of its ends move, so the flights either side
/// stay joined at them. As one undo step.
///
/// # Errors
/// The refusal of [`set_path`], or [`Refusal::NoSuchPoint`] when the path has no flight `leg`.
pub(crate) fn slide_flight(
    doc: &mut Document,
    ramp: u64,
    leg: usize,
    offset: Point,
) -> Result<(), Refusal> {
    let mut path = ramp_path(doc, ramp).ok_or(Refusal::NotARamp)?;
    if leg + 1 >= path.len() {
        return Err(Refusal::NoSuchPoint);
    }
    for end in [leg, leg + 1] {
        path[end][0] += offset[0];
        path[end][1] += offset[1];
    }
    set_path(doc, ramp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::ramp_object::new_values;
    use curva_document::Unit;
    use curva_document::opo::OpoObject;

    /// A ramp of 1200 mm width, 3000 mm rise, along the given path in model units.
    fn ramp_on(doc: &mut Document, path: Vec<Point>) -> u64 {
        let mut object = OpoObject::new(RAMP_TYPE).with_input(PATH, path);
        object.values = new_values(1200.0, 150.0, 3000.0);
        doc.add_opo(object)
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
        assert!(matches!(result, Err(Refusal::TooSteep(p)) if p > 12.0));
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
        assert_eq!(slide_flight(&mut doc, ramp, 0, [0.0, 500.0, 0.0]), Ok(()));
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
        assert_eq!(result, Err(Refusal::TurnsBack));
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
        assert!(matches!(result, Err(Refusal::TooSteep(_))));
    }

    #[test]
    fn a_point_that_is_not_on_the_path_is_refused() {
        let mut doc = Document::default();
        let ramp = ramp_on(&mut doc, straight(50000.0));
        assert_eq!(
            move_point(&mut doc, ramp, 5, [1.0; 3]),
            Err(Refusal::NoSuchPoint)
        );
        assert_eq!(
            slide_flight(&mut doc, ramp, 1, [0.0, 1.0, 0.0]),
            Err(Refusal::NoSuchPoint)
        );
    }
}
