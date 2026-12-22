//! The corner grips of slabs and railings (specs `docs/specs/slabs.md`, `docs/specs/railings.md`):
//! the corners of a slab's outline and holes, the points of a railing's path. Dragging one moves
//! that corner of that object; the walls under it stay where they are.

use curva_architecture::railings::{self, PATH, RAILING_TYPE};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_document::Document;
use curva_document::opo::OpoObject;
use curva_kernel::{Body, Curve, Point};

/// Whether the object has corners to drag: a slab or a railing.
fn has_grips(opo_type: &str) -> bool {
    opo_type == SLAB_TYPE || opo_type == RAILING_TYPE
}

/// The object's inputs that hold corners: a slab's outline, then each hole, or a railing's path.
fn rings(slab: &OpoObject) -> impl Iterator<Item = (&String, &Vec<Point>)> {
    slab.inputs
        .iter()
        .filter(|(slot, _)| *slot == BOUNDARY || *slot == PATH || slot.starts_with("hole "))
}

/// The corners of the selected slabs, each with its slab.
pub(crate) fn selected_corners(doc: &Document) -> Vec<(u64, Point)> {
    let mut corners = Vec::new();
    for id in doc.selection() {
        let slab = doc.opo_object(id).filter(|o| has_grips(&o.opo_type));
        for (_, ring) in slab.into_iter().flat_map(rings) {
            corners.extend(ring.iter().map(|&p| (id, p)));
        }
    }
    corners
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
    let is_slab = doc.opo_object(id).is_some_and(|o| has_grips(&o.opo_type));
    if !is_slab || from == to {
        return false;
    }
    doc.edit_opo(id, |slab| *slab = moved(slab, from, to));
    true
}

/// What the drag shows while it lasts: the outline and holes as lines, and the solids when the
/// outline is one a slab can have.
pub(crate) fn preview(doc: &Document, id: u64, from: Point, to: Point) -> (Vec<Curve>, Vec<Body>) {
    let Some(slab) = doc.opo_object(id).map(|slab| moved(slab, from, to)) else {
        return (Vec::new(), Vec::new());
    };
    // A slab's outline is closed; a railing's path is not.
    let closed = slab.opo_type == SLAB_TYPE;
    let lines = rings(&slab)
        .filter_map(|(_, ring)| Curve::polyline(ring.clone(), closed).ok())
        .collect();
    let unit = doc.state().unit.millimetres();
    if slab.opo_type == RAILING_TYPE {
        let solids = slab
            .inputs
            .get(PATH)
            .and_then(|path| railings::solids(path, &slab.values, unit).ok())
            .unwrap_or_default();
        return (lines, solids);
    }
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| slab.inputs.get(&slabs::hole(n)).cloned())
        .collect();
    let solids = slab
        .inputs
        .get(BOUNDARY)
        .and_then(|outline| slabs::solids(outline, &holes, &slab.values, unit).ok())
        .unwrap_or_default();
    (lines, solids)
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
    fn a_selected_railing_shows_the_points_of_its_path_and_one_drags() {
        let mut doc = Document::default();
        let path = vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 2000.0, 0.0]];
        let id = doc.add_opo(OpoObject::new(RAILING_TYPE).with_input(PATH, path));
        doc.select(&[id]);
        assert_eq!(selected_corners(&doc).len(), 3);
        let (from, to) = ([3000.0, 2000.0, 0.0], [3000.0, 2500.0, 0.0]);
        let (lines, solids) = preview(&doc, id, from, to);
        assert_eq!(lines.len(), 1);
        assert!(solids.len() > 10, "{}", solids.len());
        assert!(move_corner(&mut doc, id, from, to));
        assert_eq!(doc.opo_object(id).expect("the railing").inputs[PATH][2], to);
        doc.undo();
        assert_eq!(
            doc.opo_object(id).expect("the railing").inputs[PATH][2],
            from
        );
    }

    #[test]
    fn a_selected_slab_shows_its_corners_and_one_drags() {
        let (mut doc, id) = one_slab();
        assert!(selected_corners(&doc).is_empty());
        doc.select(&[id]);
        assert_eq!(selected_corners(&doc).len(), 3);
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
}
