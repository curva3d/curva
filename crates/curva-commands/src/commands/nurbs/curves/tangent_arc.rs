//! The arc that leaves a point along a tangent and ends at another point, turning about a normal:
//! the geometry shared by Polyline's arc segments and Arc's `Direction` way.

use curva_kernel::{Point, cross, dot, sub, unit};

/// A tangent arc: its centre, the axes `x` (towards the start) and `y` of its plane, and the
/// direction it ends in.
pub(crate) struct TangentArc {
    pub(crate) centre: Point,
    pub(crate) x: Point,
    pub(crate) y: Point,
    pub(crate) end_tangent: Point,
}

/// The arc from `last`, leaving it along `tangent`, to `p`, turning about `normal`. `None` when `p`
/// lies on that tangent, or the points are too close to make an arc: the caller draws a straight
/// line then.
pub(crate) fn tangent_arc(
    last: Point,
    p: Point,
    tangent: Point,
    normal: Point,
) -> Option<TangentArc> {
    let d = sub(p, last);
    let across = cross(normal, tangent);
    let along = dot(d, across);
    if along.abs() <= 1e-9 * dot(d, d).sqrt() {
        return None;
    }
    let r = dot(d, d) / (2.0 * along);
    let centre: Point = std::array::from_fn(|i| last[i] + across[i] * r);
    let turning = if r > 0.0 { normal } else { normal.map(|c| -c) };
    let (Some(x), Some(end_tangent)) = (
        unit(sub(last, centre)),
        unit(cross(turning, sub(p, centre))),
    ) else {
        return None;
    };
    let y = cross(turning, x);
    Some(TangentArc {
        centre,
        x,
        y,
        end_tangent,
    })
}
