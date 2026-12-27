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
    /// The rise is not above zero.
    NoRise,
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
    write(doc, ramp, path, &[])
}

/// The values of a ramp, or a refusal when the object is not one.
fn values_of(doc: &Document, ramp: u64) -> Result<Values, Refusal> {
    doc.opo_object(ramp)
        .filter(|o| o.opo_type == RAMP_TYPE)
        .map(|o| o.values.clone())
        .ok_or(Refusal::NotARamp)
}

/// Writes a path and the given values as one undo step, once the change passes the checks. Each value is a name
/// and a number in millimetres (for a length).
fn write(
    doc: &mut Document,
    ramp: u64,
    path: Vec<Point>,
    changes: &[(&str, f64)],
) -> Result<(), Refusal> {
    let unit = doc.state().unit.millimetres();
    let mut values = values_of(doc, ramp)?;
    for (name, value) in changes {
        values.insert((*name).to_owned(), serde_json::json!(value));
    }
    check(&values, unit, &path)?;
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    doc.edit_opo(ramp, |o| {
        for (name, value) in changes {
            o.values
                .insert((*name).to_owned(), serde_json::json!(value));
        }
        o.inputs.insert(PATH.to_owned(), path);
    });
    doc.squash_undo(mark, before);
    Ok(())
}

/// Sets a flight's length in millimetres by moving one of its ends along the flight, as one undo step. The end
/// that moves is the start when `near` is 0, else the end, as a typed size moves a polyline's segment.
///
/// # Errors
/// [`Refusal::NoSuchPoint`] for no flight `leg` or a length not above zero, or the refusal of the checks.
pub(crate) fn set_flight_length(
    doc: &mut Document,
    ramp: u64,
    leg: usize,
    mm: f64,
    near: usize,
) -> Result<(), Refusal> {
    let unit = doc.state().unit.millimetres();
    let mut path = ramp_path(doc, ramp).ok_or(Refusal::NotARamp)?;
    if leg + 1 >= path.len() || !mm.is_finite() || mm <= 0.0 {
        return Err(Refusal::NoSuchPoint);
    }
    let (moving, fixed) = if near == 0 {
        (leg, leg + 1)
    } else {
        (leg + 1, leg)
    };
    let delta: [f64; 3] = std::array::from_fn(|k| path[moving][k] - path[fixed][k]);
    let len = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
    if len <= f64::EPSILON {
        return Err(Refusal::NoSuchPoint);
    }
    let scale = mm / unit / len;
    path[moving] = std::array::from_fn(|k| path[fixed][k] + delta[k] * scale);
    set_path(doc, ramp, path)
}

/// Sets a ramp's rise, in millimetres, as one undo step, once the change passes the checks.
///
/// # Errors
/// [`Refusal::NoRise`] for a rise not above zero, or the refusal of the checks; the ramp is left as it was.
pub(crate) fn set_rise(doc: &mut Document, ramp: u64, rise_mm: f64) -> Result<(), Refusal> {
    if rise_mm.is_nan() || rise_mm <= 0.0 {
        return Err(Refusal::NoRise);
    }
    let path = ramp_path(doc, ramp).ok_or(Refusal::NotARamp)?;
    write(doc, ramp, path, &[("rise", rise_mm)])
}

/// The highest rise a ramp's path can take at the steepest slope allowed, in model units.
#[must_use]
pub(crate) fn max_rise(doc: &Document, ramp: u64) -> Option<f64> {
    let unit = doc.state().unit.millimetres();
    let values = values_of(doc, ramp).ok()?;
    let path = ramp_path(doc, ramp)?;
    let model = ramp_object::in_model_units(&values, unit);
    Some(ramp_object::sloped_of(&model, &path) * MAX_PERCENT / 100.0)
}

/// Sets a ramp's width from its right side, as one undo step: the width becomes `width_mm` and the path moves
/// sideways by half the change to its right, so the left side stays where it was. A bent path moves each point
/// along the joined offset of its flights, so every flight moves the same distance.
///
/// # Errors
/// [`Refusal::TurnsBack`] when the path has no joined offset, or the refusal of the checks; the ramp is left as
/// it was.
pub(crate) fn set_width_from_right(
    doc: &mut Document,
    ramp: u64,
    width_mm: f64,
) -> Result<(), Refusal> {
    set_width_on_side(doc, ramp, width_mm, 1.0)
}

/// Sets a ramp's width from its left side, as one undo step: the mirror of [`set_width_from_right`], so the right
/// side stays where it was.
///
/// # Errors
/// As [`set_width_from_right`].
pub(crate) fn set_width_from_left(
    doc: &mut Document,
    ramp: u64,
    width_mm: f64,
) -> Result<(), Refusal> {
    set_width_on_side(doc, ramp, width_mm, -1.0)
}

/// Sets a ramp's width by pulling one side: `side` is 1 for the right and -1 for the left. The path moves by half
/// the change towards the side pulled.
fn set_width_on_side(
    doc: &mut Document,
    ramp: u64,
    width_mm: f64,
    side: f64,
) -> Result<(), Refusal> {
    let unit = doc.state().unit.millimetres();
    let values = values_of(doc, ramp)?;
    let path = ramp_path(doc, ramp).ok_or(Refusal::NotARamp)?;
    let old =
        ramp_object::number(&ramp_object::in_model_units(&values, unit), "width").unwrap_or(0.0);
    let half = side * (width_mm / unit - old) / 2.0;
    let moved = offset_path(&path, half).ok_or(Refusal::TurnsBack)?;
    write(doc, ramp, moved, &[("width", width_mm)])
}

/// The path moved sideways by `distance` to its right (the side a right-hand grip is on), each point along the
/// joined offset of the flights either side of it. `None` for a piece with no length or a turn back.
fn offset_path(path: &[Point], distance: f64) -> Option<Vec<Point>> {
    let mut normals = Vec::new();
    for pair in path.windows(2) {
        let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
        let length = dx.hypot(dy);
        if length <= 0.0 {
            return None;
        }
        normals.push([dy / length, -dx / length]);
    }
    (0..path.len())
        .map(|i| {
            let before = i.checked_sub(1).and_then(|j| normals.get(j).copied());
            let after = normals.get(i).copied();
            let [x, y] = match (before, after) {
                (Some(a), Some(b)) => {
                    let k = 1.0 + a[0] * b[0] + a[1] * b[1];
                    if k <= 1e-9 {
                        return None;
                    }
                    [(a[0] + b[0]) / k, (a[1] + b[1]) / k]
                }
                (Some(only), None) | (None, Some(only)) => only,
                (None, None) => return None,
            };
            Some([
                path[i][0] + x * distance,
                path[i][1] + y * distance,
                path[i][2],
            ])
        })
        .collect()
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

    /// The left edge of a straight ramp: the path offset by half its width to the left, which is the side the
    /// builder calls positive.
    fn left_edge(doc: &Document, ramp: u64) -> Vec<Point> {
        let width = ramp_object::number(&doc.opo_object(ramp).expect("a ramp").values, "width")
            .expect("a width");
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
        assert_eq!(set_width_from_right(&mut doc, ramp, 1500.0), Ok(()));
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
        assert_eq!(set_width_from_right(&mut doc, ramp, 1500.0), Ok(()));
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
        assert_eq!(set_width_from_right(&mut doc, ramp, 1500.0), Ok(()));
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
        // Shortening the rise's run to 2000 mm at 3000 mm rise is far above the steepest allowed.
        let result = set_flight_length(&mut doc, ramp, 0, 2000.0, 1);
        assert!(matches!(result, Err(Refusal::TooSteep(_))));
        assert_eq!(
            ramp_path(&doc, ramp).expect("a path")[1],
            [15000.0, 0.0, 0.0]
        );
    }

    #[test]
    fn a_typed_flight_length_in_metres_is_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let ramp = ramp_on(
            &mut doc,
            vec![[0.0; 3], [20.0, 0.0, 0.0], [20.0, 20.0, 0.0]],
        );
        assert_eq!(set_flight_length(&mut doc, ramp, 0, 15000.0, 1), Ok(()));
        let moved = ramp_path(&doc, ramp).expect("a path");
        assert!((moved[1][0] - 15.0).abs() < 1e-9, "{moved:?}");
    }

    #[test]
    fn widening_from_the_left_keeps_the_right_edge_where_it_was() {
        let mut doc = Document::default();
        let ramp = ramp_on(&mut doc, straight(50000.0));
        let right_edge = |doc: &Document| -> Vec<Point> {
            let width = ramp_object::number(&doc.opo_object(ramp).expect("a ramp").values, "width")
                .expect("a width");
            ramp_path(doc, ramp)
                .expect("a path")
                .iter()
                .map(|p| [p[0], p[1] - width / 2.0, p[2]])
                .collect()
        };
        let before = right_edge(&doc);
        assert_eq!(set_width_from_left(&mut doc, ramp, 1500.0), Ok(()));
        assert_eq!(right_edge(&doc), before, "the right edge does not move");
        assert_eq!(
            ramp_path(&doc, ramp),
            Some(vec![[0.0, 150.0, 0.0], [50000.0, 150.0, 0.0]])
        );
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
