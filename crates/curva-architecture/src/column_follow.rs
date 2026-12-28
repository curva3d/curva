//! A column follows the underside of an object above it. Its top is the lowest point of that
//! underside under the column's footprint, so nothing pokes through the object. A sloping
//! underside is not cut along its slope: a column's top is a height, and OPO cuts a column only
//! square, so the lowest point is used and the gap under the rest of the slope is left, as the
//! notes of the command say. Each column is worked out on its own, from its own footprint.

use crate::convert::MM;
use crate::top_line::top_line_under;
use crate::wall_follow::solids_of;
use curva_document::State;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// The height, in millimetres above the column's foot, of the top of a column that follows the
/// object `target`. `foot` is the column's base in millimetres, `width` and `depth` its section
/// in millimetres (the wider of the two runs across the footprint), and `own` its own height. None
/// where the object does not cover the column, or it has no solids; the caller then keeps `own`.
#[must_use]
pub fn column_top(state: &State, target: u64, foot: Point, section: f64, own: f64) -> Option<f64> {
    let solids = solids_of(state, target);
    if solids.is_empty() || section <= 0.0 {
        return None;
    }
    let half = section / 2.0;
    let a = [foot[0] - half, foot[1], foot[2]];
    let b = [foot[0] + half, foot[1], foot[2]];
    let line = top_line_under(&solids, a, b, own)?;
    line.iter()
        .map(|p| p[1] * MM)
        .fold(None, |lowest: Option<f64>, h| {
            Some(lowest.map_or(h, |l| l.min(h)))
        })
}

/// The height in millimetres above a column's foot of the top of the column when it follows the
/// object `target`: its foot and section come from the column's own path and values, its own
/// height is the fallback. None where the object does not cover it (the caller keeps the column's
/// own height). `unit` is millimetres per model unit.
#[must_use]
pub fn column_follow_height(
    state: &State,
    target: u64,
    column: &curva_document::opo::OpoObject,
    unit: f64,
) -> Option<f64> {
    let foot = *column.inputs.get(PATH)?.first()?;
    let metres = |key: &str| {
        column
            .values
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
    };
    let section = metres("width").max(metres("depth")) * MM;
    let own = metres("height") * MM;
    column_top(state, target, foot.map(|c| c * unit), section, own)
}

/// The path of a beam that follows `target`, in model units: each end is raised or lowered so that
/// the beam's top sits under the object's underside at that end, the axis being half the beam's
/// depth below it. Each end is worked out on its own, from the underside under its own foot. An
/// end the object does not cover keeps its height. Justification is not used yet: a beam with a
/// different justification is placed by this same rule.
#[must_use]
pub fn beam_follow_path(
    state: &State,
    target: u64,
    beam: &curva_document::opo::OpoObject,
    unit: f64,
) -> Option<Vec<Point>> {
    let path = beam.inputs.get(PATH)?;
    if path.len() != 2 {
        return None;
    }
    let metres = |key: &str| {
        beam.values
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
    };
    let width = metres("width") * MM;
    let depth = metres("depth") * MM;
    let mut out = path.clone();
    for (end, point) in path.iter().enumerate() {
        let foot = point.map(|c| c * unit);
        // An end the object does not cover gets a height far above any object: it is kept.
        if let Some(top) =
            column_top(state, target, foot, width, COVERED_NONE).filter(|t| *t < COVERED_NONE / 2.0)
        {
            // The beam hangs from the underside by its justification: its top at the underside, its
            // centre half its depth below, or its bottom its depth below.
            let hang = match beam
                .values
                .get("justification_v")
                .and_then(serde_json::Value::as_str)
            {
                Some("top") => 0.0,
                Some("bottom") => depth,
                _ => depth / 2.0,
            };
            let axis = foot[2] + top - hang;
            out[end][2] = axis / unit;
        }
    }
    Some(out)
}

/// The own height given to the solver for a run the object does not cover: a height no object
/// reaches, so an uncovered run is told apart from a covered one.
const COVERED_NONE: f64 = 1.0e9;
