//! Edits of an object's outline or hole, through [`crate::loop_edit`]: each takes the slot's edges,
//! makes the edit on them, and writes the result back as one edit of the object (one undo step).
//! The slab's own commands and its handles both use these, so an arc stays an arc and a circle
//! stays a circle however the outline is changed.

use crate::Document;
use crate::loops::StoredEdge;
use crate::opo::OpoObject;

impl OpoObject {
    /// A slot as its edges: the stored loop while it matches the points, otherwise the drawn points
    /// read as straight sides around the ring (closed, the last side back to the first point).
    #[must_use]
    pub fn slot_loop(&self, slot: &str) -> Vec<StoredEdge> {
        if let Some(edges) = self.matching_loop(slot) {
            return edges.clone();
        }
        let Some(points) = self.inputs.get(slot) else {
            return Vec::new();
        };
        let n = points.len();
        (0..n)
            .map(|i| StoredEdge::Line {
                start: points[i],
                end: points[(i + 1) % n],
            })
            .collect()
    }
}

/// Applies `edit` to the edges of `slot` of object `id`, and keeps the result. The error is the
/// plain reason from [`crate::loop_edit`] when the edit cannot be made, or a reason when the object
/// has no such slot; nothing is changed then.
///
/// # Errors
///
/// When there is no object `id`, the slot is empty, or `edit` refuses.
pub fn edit_slot(
    doc: &mut Document,
    id: u64,
    slot: &str,
    edit: impl FnOnce(&[StoredEdge]) -> Result<Vec<StoredEdge>, &'static str>,
) -> Result<(), &'static str> {
    let object = doc.opo_object(id).ok_or("there is no such object")?;
    if !object.inputs.contains_key(slot) {
        return Err("the object has no such outline");
    }
    let edges = object.slot_loop(slot);
    let new = edit(&edges)?;
    let slot = slot.to_owned();
    doc.edit_opo(id, |object| object.set_slot_loop(&slot, new));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loop_edit;
    use crate::opo::OpoObject;
    use crate::{Document, Shape};
    use curva_kernel::Point;

    fn slab_with(points: Vec<Point>) -> (Document, u64) {
        let mut doc = Document::default();
        let mut slab = OpoObject::new("slab");
        slab.set_slot_loop(BOUNDARY, loop_from(&points));
        let id = doc.add_shape(Shape::Opo(slab));
        (doc, id)
    }

    fn loop_from(points: &[Point]) -> Vec<StoredEdge> {
        let n = points.len();
        (0..n)
            .map(|i| StoredEdge::Line {
                start: points[i],
                end: points[(i + 1) % n],
            })
            .collect()
    }

    const BOUNDARY: &str = "boundary";

    fn triangle() -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0], [6000.0, 4000.0, 0.0]]
    }

    #[test]
    fn a_straight_outline_stays_straight_when_a_corner_moves() {
        let (mut doc, id) = slab_with(triangle());
        edit_slot(&mut doc, id, BOUNDARY, |e| {
            loop_edit::move_corner(e, 1, [7000.0, 0.0, 0.0])
        })
        .unwrap();
        let slab = doc.opo_object(id).unwrap();
        assert!(
            !slab.curves.contains_key(BOUNDARY),
            "straight sides keep only their points"
        );
        assert_eq!(slab.inputs[BOUNDARY][1], [7000.0, 0.0, 0.0]);
    }

    #[test]
    fn an_arc_stays_an_arc_when_its_neighbour_corner_moves() {
        let mut doc = Document::default();
        let mut slab = OpoObject::new("slab");
        let arc = StoredEdge::Arc {
            start: [6000.0, 0.0, 0.0],
            through: [4500.0, 3000.0, 0.0],
            end: [6000.0, 4000.0, 0.0],
        };
        let edges = vec![
            StoredEdge::Line {
                start: [0.0, 0.0, 0.0],
                end: [6000.0, 0.0, 0.0],
            },
            arc,
            StoredEdge::Line {
                start: [6000.0, 4000.0, 0.0],
                end: [0.0, 0.0, 0.0],
            },
        ];
        slab.set_slot_loop(BOUNDARY, edges);
        let id = doc.add_shape(Shape::Opo(slab));
        edit_slot(&mut doc, id, BOUNDARY, |e| {
            loop_edit::move_corner(e, 0, [0.0, -500.0, 0.0])
        })
        .unwrap();
        let loop_now = doc.opo_object(id).unwrap().slot_loop(BOUNDARY);
        assert!(
            matches!(loop_now[1], StoredEdge::Arc { .. }),
            "{loop_now:?}"
        );
    }

    #[test]
    fn a_refused_edit_changes_nothing() {
        let (mut doc, id) = slab_with(triangle());
        let before = doc.opo_object(id).unwrap().inputs[BOUNDARY].clone();
        let refused = edit_slot(&mut doc, id, BOUNDARY, |e| loop_edit::remove_corner(e, 9));
        assert!(refused.is_err());
        assert_eq!(doc.opo_object(id).unwrap().inputs[BOUNDARY], before);
    }

    #[test]
    fn a_missing_slot_is_refused() {
        let (mut doc, id) = slab_with(triangle());
        assert!(edit_slot(&mut doc, id, "hole 0", |e| Ok(e.to_vec())).is_err());
    }
}
