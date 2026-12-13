//! Cutting Make2D's inputs by the chosen clipping planes: solids split by the engine,
//! curves cut where they cross, and sections as the hidden-line drawing takes them. The cutting
//! itself is shared with the printed page, in `curva_document::cutting`.

use curva_kernel::Curve;

pub(super) use curva_document::cutting::{ahead, clipped_body, clipped_curve};

/// A section as the hidden-line drawing takes it: a straight-sided one (the engine gives a
/// planar cut through flat faces as one degree-1 curve) as its lines, others as they are.
pub(super) fn straight_pieces(curve: &Curve) -> Vec<Curve> {
    match curve {
        Curve::Nurbs {
            degree: 1,
            points,
            weights,
            ..
        } if weights.is_empty() => points
            .windows(2)
            .filter_map(|pair| Curve::line(pair[0], pair[1]).ok())
            .collect(),
        other => other.exploded().unwrap_or_else(|| vec![other.clone()]),
    }
}
