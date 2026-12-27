//! The outline of a slab made from walls: the walls' outer face, joined where they meet, offset to
//! the edge asked for (the outer face, the centre line or the inner face), as the floor areas
//! measure them (`curva_document::floor_area`).

use crate::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::Shape;
use curva_document::blocks::shape_placed;
use curva_document::cutting::cut_outlines;
use curva_document::floor_area::{
    Measure, footprints_from_outlines, measured_outline, offset_loop,
};
use curva_document::opo::PATH;
use curva_kernel::Point;

/// Which face of the walls a slab's outline follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    OuterFace,
    Center,
    Inner,
}

impl Edge {
    /// The floor-area measure this edge is.
    #[must_use]
    pub fn measure(self) -> Measure {
        match self {
            Edge::OuterFace => Measure::Outer,
            Edge::Center => Measure::Centre,
            Edge::Inner => Measure::Inner,
        }
    }
}

/// A wall's thickness in the model's units: the sum of its layers' thicknesses, given in metres.
#[must_use]
pub fn thickness_of(doc: &Document, wall: u64) -> f64 {
    let Some(object) = doc.opo_object(wall) else {
        return 0.0;
    };
    let metres: f64 = object
        .values
        .get("layers")
        .and_then(serde_json::Value::as_array)
        .map(|layers| {
            layers
                .iter()
                .filter_map(|layer| layer.get("thickness").and_then(serde_json::Value::as_f64))
                .sum()
        })
        .unwrap_or(0.0);
    metres * 1000.0 / doc.state().unit.millimetres()
}

/// The closed outlines the walls make on their level, at `edge`, in the model's units, each at the
/// height of its walls' base. Walls that do not join into a loop give an error, as the floor areas
/// do; the caller keeps its last outline then.
///
/// # Errors
///
/// A message when a wall has no built copy, or the walls' outlines do not join into closed loops.
pub fn walls_outline(doc: &Document, walls: &[u64], edge: Edge) -> Result<Vec<Vec<Point>>, String> {
    let millimetres = doc.state().unit.millimetres();
    let mut outlines = Vec::new();
    let mut picks = Vec::new();
    let mut thickness: f64 = 0.0;
    let mut base: f64 = 0.0;
    for &id in walls {
        let Some(object) = doc.opo_object(id).filter(|o| o.opo_type == WALL_TYPE) else {
            continue;
        };
        let Some(path) = object.inputs.get(PATH).filter(|p| p.len() >= 2) else {
            continue;
        };
        let first = path[0];
        let last = path[path.len() - 1];
        picks.push([(first[0] + last[0]) / 2.0, (first[1] + last[1]) / 2.0, 0.0]);
        base = first[2];
        thickness = thickness.max(thickness_of(doc, id));
        let Some(built) = object.built else {
            return Err("a wall has no built copy yet".to_owned());
        };
        let Some(definition) = doc.definitions().iter().find(|d| d.id == built) else {
            return Err("a wall has no built copy yet".to_owned());
        };
        // One metre above the base: well inside any wall, below any opening's head.
        let at = [0.0, 0.0, base + 1000.0 / millimetres];
        for part in &definition.objects {
            if let Some(Shape::Body(body)) = shape_placed(&part.shape, &object.placement) {
                outlines.extend(cut_outlines(&body, at, [0.0, 0.0, 1.0], &[]));
            }
        }
    }
    if picks.is_empty() {
        return Ok(Vec::new());
    }
    let footprints = footprints_from_outlines(&outlines, &picks, &[], &[], millimetres)?;
    Ok(footprints
        .into_iter()
        .map(|footprint| {
            // The footprints' loops are the outer faces; the centre line is half a thickness in.
            let centre = offset_loop(&footprint.outline, thickness / 2.0);
            let mut loop_ = measured_outline(&centre, thickness, edge.measure());
            for point in &mut loop_ {
                point[2] = base;
            }
            loop_
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::floor_area::square_metres;

    /// A square 8000 by 6000 with its corners at the origin, counter-clockwise.
    fn rectangle() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [8000.0, 0.0, 0.0],
            [8000.0, 6000.0, 0.0],
            [0.0, 6000.0, 0.0],
        ]
    }

    fn span(loop_: &[Point]) -> ([f64; 2], [f64; 2]) {
        let xs = loop_.iter().map(|p| p[0]);
        let ys = loop_.iter().map(|p| p[1]);
        (
            [
                xs.clone().fold(f64::MAX, f64::min),
                ys.clone().fold(f64::MAX, f64::min),
            ],
            [xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)],
        )
    }

    #[test]
    fn the_outer_face_keeps_the_outer_loop_and_the_others_move_half_and_all_a_thickness_in() {
        let outer = rectangle();
        let t = 300.0;
        let outer_face = measured_outline(&offset_loop(&outer, t / 2.0), t, Measure::Outer);
        assert_eq!(span(&outer_face), ([0.0, 0.0], [8000.0, 6000.0]));
        let centre = measured_outline(&offset_loop(&outer, t / 2.0), t, Measure::Centre);
        assert_eq!(span(&centre), ([150.0, 150.0], [7850.0, 5850.0]));
        let inner = measured_outline(&offset_loop(&outer, t / 2.0), t, Measure::Inner);
        assert_eq!(span(&inner), ([300.0, 300.0], [7700.0, 5700.0]));
    }

    #[test]
    fn the_outer_face_of_an_8000_by_6000_box_is_48_square_metres() {
        // In millimetres, one unit to the millimetre: 8 m by 6 m.
        let area = square_metres(&rectangle(), 1.0);
        assert!((area - 48.0 * 1e6 / 1e6).abs() < 1e-9, "area {area}");
    }
}
