//! Smooth chains of curves: the curves that carry on from one another at a joint, as Rhino's
//! ChainEdges follows them (FilletEdge, Pipe and the rest use the same test).

use crate::{Curve, KernelError, Point};

/// How close two edge ends must be to be one joint, in millimetres.
const JOINT: f64 = 1e-5;
/// How nearly opposite the two outward directions at a joint must be to carry on smoothly: the
/// cosine of about 0.3 degrees.
const SMOOTH: f64 = -0.999_99;

/// The two ends of an edge curve, each as its point and the direction out of the curve there.
pub(crate) fn ends_of(curve: &Curve) -> Result<[(Point, Point); 2], KernelError> {
    let spline = crate::Spline::of(curve)?;
    let (start, end) = spline.domain();
    let out_at_start = crate::vectors::sub([0.0; 3], spline.derivative(start));
    Ok([
        (spline.point(start), out_at_start),
        (spline.point(end), spline.derivative(end)),
    ])
}

/// Whether two edges meet at a joint where they carry on smoothly.
pub(crate) fn carry_on(a: &[(Point, Point); 2], b: &[(Point, Point); 2]) -> bool {
    a.iter().any(|(pa, ta)| {
        b.iter().any(|(pb, tb)| {
            crate::vectors::gap(*pa, *pb) < JOINT
                && matches!(
                    (crate::vectors::unit(*ta), crate::vectors::unit(*tb)),
                    (Some(ua), Some(ub)) if crate::vectors::dot(ua, ub) < SMOOTH
                )
        })
    })
}

/// The indices of the curves in the smooth chain that curve `index` belongs to, found by following
/// joints where the tangents carry on, the picked curve included, in ascending order. A curve with
/// no such partner is alone.
pub fn chain_of(curves: &[Curve], index: usize) -> Result<Vec<usize>, KernelError> {
    if index >= curves.len() {
        return Ok(Vec::new());
    }
    let ends: Vec<[(Point, Point); 2]> = curves.iter().map(ends_of).collect::<Result<_, _>>()?;
    let mut seen = vec![false; curves.len()];
    seen[index] = true;
    let mut stack = vec![index];
    let mut chain = Vec::new();
    while let Some(at) = stack.pop() {
        chain.push(at);
        for (next, done) in seen.iter_mut().enumerate() {
            if !*done && carry_on(&ends[at], &ends[next]) {
                *done = true;
                stack.push(next);
            }
        }
    }
    chain.sort_unstable();
    Ok(chain)
}
