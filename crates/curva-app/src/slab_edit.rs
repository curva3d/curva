//! A slab's corner grips (spec `docs/specs/slabs.md`): the corners of its outline and holes.
//! The points of a stair's path are carried here too ([`crate::stair_edit`]).
//! Dragging one moves that corner of that slab; the walls under it stay where they are.

use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_document::Document;
use curva_document::opo::OpoObject;
use curva_kernel::{Body, Curve, Point};

/// The slab's inputs that hold corners: its outline, then each hole.
fn rings(slab: &OpoObject) -> impl Iterator<Item = (&String, &Vec<Point>)> {
    slab.inputs
        .iter()
        .filter(|(slot, _)| *slot == BOUNDARY || slot.starts_with("hole "))
}

/// The input that holds the outline of an object, for each kind that has one. A kind with an
/// outline (a roof, once it is on main) adds a line here, and its handles and edits follow.
pub(crate) fn outline_slot(opo_type: &str) -> Option<&'static str> {
    (opo_type == SLAB_TYPE).then_some(BOUNDARY)
}

/// The slab with the corner at `from` moved to `to`.
fn moved(slab: &OpoObject, from: Point, to: Point) -> OpoObject {
    let mut slab = slab.clone();
    for p in slab.inputs.values_mut().flatten() {
        if *p == from {
            *p = to;
        }
    }
    slab
}

/// Moves a corner of a slab, as one undo step. False when the object is not a slab or the corner
/// did not move.
pub(crate) fn move_corner(doc: &mut Document, id: u64, from: Point, to: Point) -> bool {
    if crate::stair_edit::is_stair(doc, id) {
        return crate::stair_edit::move_point(doc, id, from, to);
    }
    let is_slab = doc.opo_object(id).is_some_and(|o| o.opo_type == SLAB_TYPE);
    if !is_slab || from == to {
        return false;
    }
    doc.edit_opo(id, |slab| *slab = moved(slab, from, to));
    true
}

/// What the drag shows while it lasts: the outline and holes as lines, and the solids when the
/// outline is one a slab can have.
pub(crate) fn preview(doc: &Document, id: u64, from: Point, to: Point) -> (Vec<Curve>, Vec<Body>) {
    if crate::stair_edit::is_stair(doc, id) {
        return crate::stair_edit::preview(doc, id, from, to);
    }
    let Some(slab) = doc.opo_object(id).map(|slab| moved(slab, from, to)) else {
        return (Vec::new(), Vec::new());
    };
    let lines = rings(&slab)
        .filter_map(|(_, ring)| Curve::polyline(ring.clone(), true).ok())
        .collect();
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| slab.inputs.get(&slabs::hole(n)).cloned())
        .collect();
    let unit = doc.state().unit.millimetres();
    let solids = slab
        .inputs
        .get(BOUNDARY)
        .and_then(|outline| slabs::solids(outline, &holes, &slab.values, unit).ok())
        .unwrap_or_default();
    (lines, solids)
}

/// Moves the two corners of one edge of a slab's ring by `offset` (in plan, millimetres), as one
/// undo step. The edge runs from corner `edge` to the next, wrapping at the end. False when the
/// object is not a slab, the ring or edge is not there, or nothing moves.
pub(crate) fn move_edge(
    doc: &mut Document,
    id: u64,
    slot: &str,
    edge: usize,
    offset: [f64; 2],
) -> bool {
    let Some(slab) = doc
        .opo_object(id)
        .filter(|o| outline_slot(&o.opo_type).is_some())
    else {
        return false;
    };
    let Some(ring) = slab.inputs.get(slot) else {
        return false;
    };
    let n = ring.len();
    if n < 3 || edge >= n || offset == [0.0, 0.0] {
        return false;
    }
    let shift = |p: Point| [p[0] + offset[0], p[1] + offset[1], p[2]];
    let (first, second) = (shift(ring[edge]), shift(ring[(edge + 1) % n]));
    doc.edit_opo(id, |slab| {
        if let Some(points) = slab.inputs.get_mut(slot) {
            points[edge] = first;
            points[(edge + 1) % n] = second;
        }
    });
    true
}

/// Adds a corner at `at` to a slab's ring, on the edge that starts at corner `after`, as one undo
/// step. False when the object is not a slab or the ring or edge is not there.
pub(crate) fn add_corner(doc: &mut Document, id: u64, slot: &str, after: usize, at: Point) -> bool {
    let Some(slab) = doc
        .opo_object(id)
        .filter(|o| outline_slot(&o.opo_type).is_some())
    else {
        return false;
    };
    let Some(ring) = slab.inputs.get(slot) else {
        return false;
    };
    if ring.len() < 3 || after >= ring.len() {
        return false;
    }
    doc.edit_opo(id, |slab| {
        if let Some(points) = slab.inputs.get_mut(slot) {
            points.insert(after + 1, at);
        }
    });
    true
}

/// Removes corner `index` from a slab's ring, as one undo step. A ring keeps at least three
/// corners, so this is refused on a triangle. False when nothing is removed.
pub(crate) fn remove_corner(doc: &mut Document, id: u64, slot: &str, index: usize) -> bool {
    let Some(slab) = doc
        .opo_object(id)
        .filter(|o| outline_slot(&o.opo_type).is_some())
    else {
        return false;
    };
    let Some(ring) = slab.inputs.get(slot) else {
        return false;
    };
    if ring.len() <= 3 || index >= ring.len() {
        return false;
    }
    doc.edit_opo(id, |slab| {
        if let Some(points) = slab.inputs.get_mut(slot) {
            points.remove(index);
        }
    });
    true
}

/// The corners of the selected slabs, each with its slab.
pub(crate) fn selected_corners(doc: &Document) -> Vec<(u64, Point)> {
    let mut corners = Vec::new();
    for id in doc.selection() {
        let slab = doc.opo_object(id).filter(|o| o.opo_type == SLAB_TYPE);
        for (_, ring) in slab.into_iter().flat_map(rings) {
            corners.extend(ring.iter().map(|&p| (id, p)));
        }
    }
    corners.extend(crate::stair_edit::selected_points(doc));
    corners
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_slab() -> (Document, u64) {
        let mut doc = Document::default();
        let outline = vec![
            [0.0, 0.0, 3000.0],
            [6000.0, 0.0, 3000.0],
            [6000.0, 4000.0, 3000.0],
        ];
        let id = doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, outline));
        (doc, id)
    }

    #[test]
    fn an_object_has_an_outline_only_when_its_kind_does() {
        assert_eq!(outline_slot(SLAB_TYPE), Some(BOUNDARY));
        assert_eq!(outline_slot("IfcWall"), None);
    }

    #[test]
    fn a_selected_slab_shows_its_corners_and_one_drags() {
        let (mut doc, id) = one_slab();
        doc.select(&[id]);
        let (from, to) = ([6000.0, 0.0, 3000.0], [7000.0, 0.0, 3000.0]);
        let (lines, solids) = preview(&doc, id, from, to);
        assert_eq!((lines.len(), solids.len()), (1, 3));
        assert!(move_corner(&mut doc, id, from, to));
        let outline = &doc.opo_object(id).expect("the slab").inputs[BOUNDARY];
        assert_eq!(outline[1], to);
        doc.undo();
        let outline = &doc.opo_object(id).expect("the slab").inputs[BOUNDARY];
        assert_eq!(outline[1], from);
    }

    fn square_slab() -> (Document, u64) {
        let mut doc = Document::default();
        let outline = vec![
            [0.0, 0.0, 3000.0],
            [4000.0, 0.0, 3000.0],
            [4000.0, 4000.0, 3000.0],
            [0.0, 4000.0, 3000.0],
        ];
        let id = doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, outline));
        (doc, id)
    }

    fn outline_of(doc: &Document, id: u64) -> Vec<Point> {
        doc.opo_object(id).expect("the slab").inputs[BOUNDARY].clone()
    }

    #[test]
    fn dragging_an_edge_moves_its_two_corners_and_undo_puts_them_back() {
        let (mut doc, id) = square_slab();
        let before = outline_of(&doc, id);
        assert!(move_edge(&mut doc, id, BOUNDARY, 1, [500.0, 0.0]));
        let after = outline_of(&doc, id);
        assert_eq!(after[1], [4500.0, 0.0, 3000.0]);
        assert_eq!(after[2], [4500.0, 4000.0, 3000.0]);
        assert_eq!((after[0], after[3]), (before[0], before[3]));
        doc.undo();
        assert_eq!(outline_of(&doc, id), before);
    }

    #[test]
    fn an_edge_that_wraps_moves_its_last_and_first_corners() {
        let (mut doc, id) = square_slab();
        assert!(move_edge(&mut doc, id, BOUNDARY, 3, [0.0, -250.0]));
        let after = outline_of(&doc, id);
        assert_eq!(after[3], [0.0, 3750.0, 3000.0]);
        assert_eq!(after[0], [0.0, -250.0, 3000.0]);
        assert!(!move_edge(&mut doc, id, BOUNDARY, 9, [1.0, 0.0]));
    }

    #[test]
    fn a_corner_is_added_on_an_edge_and_removed_again_but_a_triangle_keeps_three() {
        let (mut doc, id) = square_slab();
        assert!(add_corner(&mut doc, id, BOUNDARY, 0, [2000.0, 0.0, 3000.0]));
        let with_one = outline_of(&doc, id);
        assert_eq!(with_one.len(), 5);
        assert_eq!(with_one[1], [2000.0, 0.0, 3000.0]);
        assert!(remove_corner(&mut doc, id, BOUNDARY, 1));
        assert_eq!(outline_of(&doc, id).len(), 4);
        assert!(remove_corner(&mut doc, id, BOUNDARY, 0));
        assert!(
            !remove_corner(&mut doc, id, BOUNDARY, 0),
            "a triangle keeps three corners"
        );
        assert_eq!(outline_of(&doc, id).len(), 3);
    }
}
