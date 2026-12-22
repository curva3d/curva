//! What the Properties panel measures of a selected wall or slab: its volume, its length along the
//! path, its net area and its perimeter. Each is worked out when the object is selected, from its
//! built copy and its inputs, so a model is not measured as a whole. Values are in the document's
//! units: cubes and squares of its unit.

use crate::slabs::{SLAB_TYPE, hole};
use crate::walls::WALL_TYPE;
use curva_document::opo::{BOUNDARY, PATH};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Point};

/// The measures of one wall or slab. Each is `None` when it does not apply or cannot be worked out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measures {
    /// The volume of its built solids.
    pub volume: Option<f64>,
    /// A wall's length along its path.
    pub length: Option<f64>,
    /// A slab's outline less its holes. A wall has none yet: its side area is left out until it is
    /// measured from its real side face, since a wall whose top is not level would get a wrong area.
    pub net_area: Option<f64>,
    /// A slab's outline and holes, in all.
    pub perimeter: Option<f64>,
}

/// The measures of object `id`, or `None` when it is neither a wall nor a slab.
#[must_use]
pub fn of(doc: &Document, id: u64) -> Option<Measures> {
    let object = doc.opo_object(id)?;
    let bodies = built_bodies(doc, id);
    let volume = (!bodies.is_empty())
        .then(|| bodies.iter().map(|b| b.volume().ok()).sum::<Option<f64>>())
        .flatten();
    let mut measures = Measures {
        volume,
        ..Measures::default()
    };
    if object.opo_type == WALL_TYPE {
        let path = object.inputs.get(PATH).map_or(&[][..], Vec::as_slice);
        let length = path_length(path);
        measures.length = (length > 0.0).then_some(length);
    } else if object.opo_type == SLAB_TYPE {
        let outline = object.inputs.get(BOUNDARY).map_or(&[][..], Vec::as_slice);
        let holes: Vec<&[Point]> = (0..)
            .map_while(|n| object.inputs.get(hole(n).as_str()))
            .map(Vec::as_slice)
            .collect();
        if outline.len() >= 3 {
            measures.net_area = Some(net_ring_area(outline, &holes));
            measures.perimeter =
                Some(ring_length(outline) + holes.iter().map(|h| ring_length(h)).sum::<f64>());
        }
    } else {
        return None;
    }
    Some(measures)
}

/// The totals of several selected objects: each measure is the sum of the objects that have it, and
/// is `None` when none of them has it. Objects that are neither walls nor slabs add nothing.
#[must_use]
pub fn total(doc: &Document, ids: &[u64]) -> Measures {
    let sum = |pick: fn(&Measures) -> Option<f64>| {
        let values: Vec<f64> = ids
            .iter()
            .filter_map(|&id| of(doc, id).and_then(|m| pick(&m)))
            .collect();
        (!values.is_empty()).then(|| values.iter().sum())
    };
    Measures {
        volume: sum(|m| m.volume),
        length: sum(|m| m.length),
        net_area: sum(|m| m.net_area),
        perimeter: sum(|m| m.perimeter),
    }
}

/// The solids of object `id`'s built copy, in its own frame; none when it has no built copy.
fn built_bodies(doc: &Document, id: u64) -> Vec<Body> {
    let Some(definition) = doc.opo_object(id).and_then(|o| o.built) else {
        return Vec::new();
    };
    doc.state()
        .blocks
        .iter()
        .find(|d| d.id == definition)
        .map_or_else(Vec::new, |d| {
            d.objects
                .iter()
                .filter_map(|o| match &o.shape {
                    Shape::Body(body) => Some(body.clone()),
                    _ => None,
                })
                .collect()
        })
}

/// The length of an open path, in its plan.
#[must_use]
pub fn path_length(points: &[Point]) -> f64 {
    points
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// The length of a closed ring, in its plan: its path and the segment back to its start.
#[must_use]
pub fn ring_length(points: &[Point]) -> f64 {
    match (points.first(), points.last()) {
        (Some(first), Some(last)) if points.len() >= 2 => {
            path_length(points) + (first[0] - last[0]).hypot(first[1] - last[1])
        }
        _ => 0.0,
    }
}

/// The area of a closed ring, in its plan, by the shoelace formula.
#[must_use]
pub fn ring_area(points: &[Point]) -> f64 {
    let twice: f64 = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum();
    twice.abs() / 2.0
}

/// A slab's outline less its holes, in its plan.
#[must_use]
pub fn net_ring_area(outline: &[Point], holes: &[&[Point]]) -> f64 {
    let holes: f64 = holes.iter().map(|h| ring_area(h)).sum();
    (ring_area(outline) - holes).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [side, 0.0, 0.0],
            [side, side, 0.0],
            [0.0, side, 0.0],
        ]
    }

    #[test]
    fn a_path_is_measured_along_its_corners() {
        let path = [[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 4.0, 0.0]];
        assert!((path_length(&path) - 7.0).abs() < 1e-9);
        assert!(path_length(&path[..1]).abs() < 1e-9);
    }

    #[test]
    fn a_ring_is_measured_back_to_its_start() {
        assert!((ring_length(&square(2.0)) - 8.0).abs() < 1e-9);
    }

    #[test]
    fn a_slab_is_its_outline_less_its_holes() {
        let outline = square(4.0);
        let hole = square(1.0);
        assert!((net_ring_area(&outline, &[]) - 16.0).abs() < 1e-9);
        assert!((net_ring_area(&outline, &[hole.as_slice()]) - 15.0).abs() < 1e-9);
    }

    #[test]
    fn a_selection_with_nothing_to_measure_has_no_totals() {
        let doc = Document::default();
        assert_eq!(total(&doc, &[]), Measures::default());
        assert_eq!(total(&doc, &[1, 2]), Measures::default());
    }

    #[test]
    fn the_order_of_the_corners_does_not_change_the_area() {
        let mut turned = square(3.0);
        turned.reverse();
        assert!((ring_area(&turned) - 9.0).abs() < 1e-9);
    }
}
