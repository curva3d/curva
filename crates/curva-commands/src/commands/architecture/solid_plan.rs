//! Which picked walls a picked solid goes to. A solid joins or is cut from each picked wall it
//! touches; a solid that touches no picked wall is refused with a reason, rather than left out
//! of the wall without a word (spec `docs/specs/architecture-solids.md`).

use crate::Message;
use crate::commands::bodies_of;
use curva_architecture::solids::{Boxed, touch};
use curva_document::Document;
use curva_kernel::Body;

/// The reason a pick is refused when a solid touches none of the walls picked.
pub(crate) const NOT_TOUCHING: &str = "error.solids.not_touching";

/// For each picked wall that takes solids, the indices into `solids` of those it takes. A solid
/// that touches no picked wall, or whose box cannot be read, refuses the whole pick with
/// `refusal`.
pub(crate) fn touching(
    doc: &Document,
    walls: &[u64],
    solids: &[(u64, Body)],
    refusal: &'static str,
) -> Result<Vec<(u64, Vec<usize>)>, Message> {
    let wall_boxes: Vec<(u64, Option<Boxed>)> = bodies_of(doc, walls)
        .iter()
        .map(|(id, body)| (*id, body.bounds().ok()))
        .collect();
    let mut per_wall: Vec<(u64, Vec<usize>)> =
        wall_boxes.iter().map(|(id, _)| (*id, Vec::new())).collect();
    for (k, (_, solid)) in solids.iter().enumerate() {
        let Ok(boxed) = solid.bounds() else {
            return Err(Message::new(refusal));
        };
        let mut touched = false;
        for (slot, (_, wall_box)) in per_wall.iter_mut().zip(&wall_boxes) {
            if wall_box.is_some_and(|w| touch(&w, &boxed)) {
                slot.1.push(k);
                touched = true;
            }
        }
        if !touched {
            return Err(Message::new(refusal));
        }
    }
    per_wall.retain(|(_, taken)| !taken.is_empty());
    Ok(per_wall)
}

/// The reason a pick is refused when a wall or solid is on a locked layer.
pub(crate) const LOCKED: &str = "error.solids.locked";

/// Refuses the pick, naming the first of `ids` that is on a locked layer. A locked object is
/// refused by name here, not left out by the picker.
pub(crate) fn refuse_locked(doc: &Document, ids: &[u64]) -> Result<(), Message> {
    let state = doc.state();
    for object in state.objects.iter().filter(|o| ids.contains(&o.id)) {
        if state.layer_locked(object.layer) {
            return Err(Message::with(LOCKED, vec![object.id.to_string()]));
        }
    }
    Ok(())
}
