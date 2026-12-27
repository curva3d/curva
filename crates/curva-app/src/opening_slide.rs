//! Moving an opening along its wall: the part the neighbour distances need, which sets the
//! opening's distance from its host's end. The slide grip comes in its own piece.

use crate::*;
use curva_architecture::doors::is_opening;

/// Sets a door's or window's distance along its wall to its centre, in the model's units. False when `id` is not
/// an opening in a wall, or the change is refused.
pub(crate) fn commit_slide(doc: &mut Document, id: u64, distance: f64) -> bool {
    if !doc
        .opo_object(id)
        .is_some_and(|o| is_opening(&o.opo_type) && o.host.is_some())
    {
        return false;
    }
    doc.edit_opo(id, |o| {
        if let Some(host) = o.host.as_mut() {
            host.distance = distance;
        }
    });
    true
}
