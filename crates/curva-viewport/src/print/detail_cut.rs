//! The solids of a detail and the scale of its scene: which objects are solids or curves the planes
//! can cut, the part of a body the planes leave, and the middle of the scene a perspective view
//! keeps its scale from (moved out of detail.rs, which is kept under the size limit).

use curva_document::clipping::PlaneCut;
use curva_document::cutting::clipped_body;
use curva_document::{Object, Shape, State};
use curva_kernel::{Body, Curve, Point};

/// The shapes an object is made of, when all are solids or curves, which the planes cut; `None`
/// for any other, which prints as it is.
pub(super) fn solid_shapes(state: &State, object: &Object) -> Option<Vec<Shape>> {
    let shapes: Vec<Shape> = match object.shape.as_instance() {
        Some(instance) => state
            .instance_shapes(&instance)
            .into_iter()
            .map(|(shape, _)| shape)
            .collect(),
        None => vec![object.shape.clone()],
    };
    shapes
        .iter()
        .all(|shape| matches!(shape, Shape::Body(_) | Shape::Curve(_)))
        .then_some(shapes)
}

/// The part of a body the planes leave, or `None` when they cut it away. A body the engine
/// cannot cut prints whole rather than vanishing.
pub(super) fn cut_body(body: &Body, cuts: &[PlaneCut]) -> Option<Body> {
    let mut kept = body.clone();
    for cut in cuts {
        match clipped_body(&kept, cut) {
            Ok(Some(part)) => kept = part,
            Ok(None) => return None,
            Err(_) => {}
        }
    }
    Some(kept)
}

/// The distance along `forward` to the middle of the scene: the scale `hidden_lines` keeps for a
/// perspective view, taken as its own does.
pub(super) fn scene_focus(bodies: &[Body], curves: &[Curve], eye: Point, forward: Point) -> f64 {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    let mut grow = |p: Point| {
        for (axis, value) in p.into_iter().enumerate() {
            low[axis] = low[axis].min(value);
            high[axis] = high[axis].max(value);
        }
    };
    for body in bodies {
        if let Ok((lo, hi)) = body.bounds() {
            grow(lo);
            grow(hi);
        }
    }
    for curve in curves {
        if let Ok(points) = curve.sample() {
            points.into_iter().for_each(&mut grow);
        }
    }
    let middle: Point = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
    let along: f64 = (0..3).map(|i| (middle[i] - eye[i]) * forward[i]).sum();
    along.max(1e-9)
}
