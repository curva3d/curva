//! A roof's hole grips: the points of the outlines of its openings. Dragging one moves that point
//! of that opening; the roof's outline and the other openings stay where they are.

use curva_architecture::roofs::ROOF_TYPE;
use curva_document::Document;
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point};

/// Whether an object is a roof.
pub(crate) fn is_roof(object: Option<&OpoObject>) -> bool {
    object.is_some_and(|o| o.opo_type == ROOF_TYPE)
}

/// The inputs of a roof that hold an opening's outline, in order.
fn openings(object: &OpoObject) -> impl Iterator<Item = (&String, &Vec<Point>)> {
    object
        .inputs
        .iter()
        .filter(|(slot, _)| slot.starts_with("hole "))
}

/// The opening points of the selected roofs, each with its roof. The outline's corners are not
/// among them.
pub(crate) fn selected_points(doc: &Document) -> Vec<(u64, Point)> {
    let mut points = Vec::new();
    for id in doc.selection() {
        if let Some(object) = doc.opo_object(id).filter(|o| o.opo_type == ROOF_TYPE) {
            points.extend(openings(object).flat_map(|(_, ring)| ring.iter().map(|&p| (id, p))));
        }
    }
    points
}

/// Moves an opening point of a roof from `from` to `to`, as one undo step. False when the object is
/// not a roof, or no opening of it has a point at `from`.
pub(crate) fn move_point(doc: &mut Document, id: u64, from: Point, to: Point) -> bool {
    let holds = doc
        .opo_object(id)
        .is_some_and(|o| is_roof(Some(o)) && openings(o).any(|(_, ring)| ring.contains(&from)));
    if !holds || from == to {
        return false;
    }
    doc.edit_opo(id, |roof| {
        for (slot, ring) in roof.inputs.iter_mut() {
            if slot.starts_with("hole ") {
                for p in ring.iter_mut().filter(|p| **p == from) {
                    *p = to;
                }
            }
        }
    });
    true
}

/// What the drag shows while it lasts: the roof's openings with the point moved, as lines.
pub(crate) fn preview(doc: &Document, id: u64, from: Point, to: Point) -> Vec<Curve> {
    let Some(object) = doc.opo_object(id).filter(|o| o.opo_type == ROOF_TYPE) else {
        return Vec::new();
    };
    openings(object)
        .filter_map(|(_, ring)| {
            let moved: Vec<Point> = ring
                .iter()
                .map(|&p| if p == from { to } else { p })
                .collect();
            Curve::polyline(moved, true).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::slabs::{BOUNDARY, hole};

    fn one_roof() -> (Document, u64) {
        let mut doc = Document::default();
        let outline = vec![
            [0.0, 0.0, 3000.0],
            [9000.0, 0.0, 3000.0],
            [9000.0, 9000.0, 3000.0],
        ];
        let opening = vec![
            [1000.0, 1000.0, 3000.0],
            [2000.0, 1000.0, 3000.0],
            [2000.0, 2000.0, 3000.0],
        ];
        let roof = OpoObject::new(ROOF_TYPE)
            .with_input(BOUNDARY, outline)
            .with_input(&hole(0), opening);
        let id = doc.add_opo(roof);
        (doc, id)
    }

    #[test]
    fn a_selected_roof_shows_its_opening_points_and_one_moves() {
        let (mut doc, id) = one_roof();
        assert!(selected_points(&doc).is_empty());
        doc.select(&[id]);
        assert_eq!(selected_points(&doc).len(), 3);
        let (from, to) = ([2000.0, 1000.0, 3000.0], [2500.0, 1000.0, 3000.0]);
        assert_eq!(preview(&doc, id, from, to).len(), 1);
        assert!(move_point(&mut doc, id, from, to));
        let ring = &doc.opo_object(id).expect("the roof").inputs[&hole(0)];
        assert_eq!(ring[1], to);
        doc.undo();
        let ring = &doc.opo_object(id).expect("the roof").inputs[&hole(0)];
        assert_eq!(ring[1], from);
    }

    #[test]
    fn an_outline_point_is_not_an_opening_point() {
        let (mut doc, id) = one_roof();
        doc.select(&[id]);
        let outline_corner = [9000.0, 0.0, 3000.0];
        assert!(!move_point(
            &mut doc,
            id,
            outline_corner,
            [9500.0, 0.0, 3000.0]
        ));
        assert_eq!(selected_points(&doc).len(), 3);
    }
}
