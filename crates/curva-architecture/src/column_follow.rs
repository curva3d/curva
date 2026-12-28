//! A column follows the underside of an object above it. Its top is the lowest point of that
//! underside under the column's footprint, so nothing pokes through the object. A sloping
//! underside is not cut along its slope: a column's top is a height, and OPO cuts a column only
//! square, so the lowest point is used and the gap under the rest of the slope is left, as the
//! notes of the command say. Each column is worked out on its own, from its own footprint.

use crate::convert::MM;
use crate::top_line::top_line_under;
use crate::wall_follow::solids_of;
use curva_document::State;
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
