//! A railing's point grips: the points of the path a railing follows. Dragging one moves that
//! point of that railing; the other points stay where they are.

use curva_architecture::railings::{PATH, RAILING_TYPE};
use curva_document::Document;
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point};

/// Whether an object is a railing.
pub(crate) fn is_railing(object: Option<&OpoObject>) -> bool {
    object.is_some_and(|o| o.opo_type == RAILING_TYPE)
}

/// The points of the selected railings, each with its railing.
pub(crate) fn selected_points(doc: &Document) -> Vec<(u64, Point)> {
    let mut points = Vec::new();
    for id in doc.selection() {
        if let Some(path) = doc
            .opo_object(id)
            .filter(|o| o.opo_type == RAILING_TYPE)
            .and_then(|o| o.inputs.get(PATH))
        {
            points.extend(path.iter().map(|&p| (id, p)));
        }
    }
    points
}

/// Moves a point of a railing's path, as one undo step. False when the object is not a railing or
/// the point did not move.
pub(crate) fn move_point(doc: &mut Document, id: u64, from: Point, to: Point) -> bool {
    if !is_railing(doc.opo_object(id)) || from == to {
        return false;
    }
    doc.edit_opo(id, |railing| {
        if let Some(path) = railing.inputs.get_mut(PATH) {
            for p in path.iter_mut().filter(|p| **p == from) {
                *p = to;
            }
        }
    });
    true
}

/// What the drag shows while it lasts: the railing's path with the point moved, as a line.
pub(crate) fn preview(doc: &Document, id: u64, from: Point, to: Point) -> Vec<Curve> {
    let Some(path) = doc
        .opo_object(id)
        .filter(|o| o.opo_type == RAILING_TYPE)
        .and_then(|o| o.inputs.get(PATH))
    else {
        return Vec::new();
    };
    let moved: Vec<Point> = path
        .iter()
        .map(|&p| if p == from { to } else { p })
        .collect();
    Curve::polyline(moved, false).map_or_else(|_| Vec::new(), |line| vec![line])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_railing() -> (Document, u64) {
        let mut doc = Document::default();
        let path = vec![[0.0, 0.0, 1000.0], [4000.0, 0.0, 1000.0]];
        let id = doc.add_opo(OpoObject::new(RAILING_TYPE).with_input(PATH, path));
        (doc, id)
    }

    #[test]
    fn a_selected_railing_shows_its_points_and_one_moves() {
        let (mut doc, id) = one_railing();
        assert!(selected_points(&doc).is_empty());
        doc.select(&[id]);
        assert_eq!(selected_points(&doc).len(), 2);
        let (from, to) = ([4000.0, 0.0, 1000.0], [5000.0, 0.0, 1000.0]);
        assert_eq!(preview(&doc, id, from, to).len(), 1);
        assert!(move_point(&mut doc, id, from, to));
        let path = &doc.opo_object(id).expect("the railing").inputs[PATH];
        assert_eq!(path[1], to);
        doc.undo();
        let path = &doc.opo_object(id).expect("the railing").inputs[PATH];
        assert_eq!(path[1], from);
    }

    #[test]
    fn a_point_of_another_object_does_not_move() {
        let (mut doc, _) = one_railing();
        let other = doc.add_opo(OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0]]));
        assert!(!move_point(
            &mut doc,
            other,
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0]
        ));
    }
}
