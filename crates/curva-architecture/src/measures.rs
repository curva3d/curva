//! What the Properties panel measures of a selected wall or slab: its volume, its length along the
//! path, its net area and its perimeter. Each is worked out when the object is selected, from its
//! built copy and its inputs, so a model is not measured as a whole. Values are in the document's
//! units: cubes and squares of its unit.

use crate::slabs::{SLAB_TYPE, hole};
use crate::walls::WALL_TYPE;
use curva_document::opo::{BOUNDARY, PATH};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Point};
use serde_json::Value;

/// The measures of one wall or slab. Each is `None` when it does not apply or cannot be worked out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measures {
    /// The volume of its built solids.
    pub volume: Option<f64>,
    /// A wall's length along its path.
    pub length: Option<f64>,
    /// A wall's side area less its openings, when its top is flat; or a slab's outline less its
    /// holes. A wall whose top is not flat has none yet.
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
        // A wall whose top is flat has the same height along its length, so length times height is
        // its side area. A wall whose top is not flat is left out until its real side face is measured.
        let flat = matches!(
            object.values.get("top_mode").and_then(Value::as_str),
            Some("storey" | "unconnected")
        );
        if flat {
            measures.net_area = wall_net_area(doc, id, &bodies, length);
        }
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

/// A wall's side area: its length times its height, less the area of each opening hosted on it.
/// An opening's area is its own built size, width along its own x and height along its own z.
fn wall_net_area(doc: &Document, id: u64, bodies: &[Body], length: f64) -> Option<f64> {
    let (low, high) = extent(bodies)?;
    if length <= 0.0 {
        return None;
    }
    let gross = length * (high[2] - low[2]);
    let openings: f64 = doc
        .hosted_by(id)
        .into_iter()
        .filter_map(|opening| {
            let (lo, hi) = extent(&built_bodies(doc, opening))?;
            Some((hi[0] - lo[0]) * (hi[2] - lo[2]))
        })
        .sum();
    Some((gross - openings).max(0.0))
}

/// The bounds of all the bodies together, as their lowest and highest corners.
fn extent(bodies: &[Body]) -> Option<(Point, Point)> {
    let mut bounds: Option<(Point, Point)> = None;
    for body in bodies {
        let (lo, hi) = body.bounds().ok()?;
        bounds = Some(match bounds {
            None => (lo, hi),
            Some((a, b)) => (
                [a[0].min(lo[0]), a[1].min(lo[1]), a[2].min(lo[2])],
                [b[0].max(hi[0]), b[1].max(hi[1]), b[2].max(hi[2])],
            ),
        });
    }
    bounds
}

/// The totals of several selected objects, and how many walls among them have a length but no net
/// area, so are not in the net area total. Each measure is the sum of the objects that have it, and
/// is `None` when none of them has it. Objects that are neither walls nor slabs add nothing.
#[must_use]
pub fn total(doc: &Document, ids: &[u64]) -> (Measures, usize) {
    let measured: Vec<Measures> = ids.iter().filter_map(|&id| of(doc, id)).collect();
    let sum = |pick: fn(&Measures) -> Option<f64>| {
        let values: Vec<f64> = measured.iter().filter_map(pick).collect();
        (!values.is_empty()).then(|| values.iter().sum())
    };
    let totals = Measures {
        volume: sum(|m| m.volume),
        length: sum(|m| m.length),
        net_area: sum(|m| m.net_area),
        perimeter: sum(|m| m.perimeter),
    };
    let not_counted = measured
        .iter()
        .filter(|m| m.length.is_some() && m.net_area.is_none())
        .count();
    (totals, not_counted)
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
        assert_eq!(total(&doc, &[]), (Measures::default(), 0));
        assert_eq!(total(&doc, &[1, 2]), (Measures::default(), 0));
    }

    #[test]
    fn the_order_of_the_corners_does_not_change_the_area() {
        let mut turned = square(3.0);
        turned.reverse();
        assert!((ring_area(&turned) - 9.0).abs() < 1e-9);
    }
}
