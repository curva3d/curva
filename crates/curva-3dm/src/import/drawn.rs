//! Objects another program changed in a way an OPO object cannot follow: they stay as drawn there,
//! and the import report says so.

use super::*;

/// The report line for an OPO object that stays as drawn, if it does: a door in a wall that
/// stayed as drawn, or an object stretched unevenly in the other program.
pub(super) fn note(state: &State, wall: Option<u64>, object: u64, key: &str) -> Option<String> {
    let placement_of = |id: u64| {
        state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| match &o.shape {
                Shape::Instance(instance) => Some(instance.placement),
                _ => None,
            })
    };
    if wall.and_then(placement_of).is_some_and(|p| !evenly(&p)) {
        return Some(format!(
            "{key} in a wall that stayed as drawn in another program: kept as drawn too"
        ));
    }
    if placement_of(object).is_some_and(|p| !evenly(&p)) {
        return Some(format!(
            "{key} changed in another program, unevenly stretched: kept as drawn there, not as an OPO object"
        ));
    }
    None
}

/// Whether a placement moves, turns and scales evenly only: its three axes are at right angles
/// and of one length (a mirror included). Any other placement stretches the object unevenly.
fn evenly(p: &[[f64; 4]; 4]) -> bool {
    let dot = |a: [f64; 4], b: [f64; 4]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (x, y, z) = (p[0], p[1], p[2]);
    let len = dot(x, x);
    if len <= 1e-18 {
        return false;
    }
    let tol = 1e-6 * len;
    (dot(y, y) - len).abs() <= tol
        && (dot(z, z) - len).abs() <= tol
        && dot(x, y).abs() <= tol
        && dot(y, z).abs() <= tol
        && dot(x, z).abs() <= tol
}
