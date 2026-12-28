//! The cut of a section view: the stretches its pieces cut from a section line, and the side it
//! keeps. A section view is a saved view whose cut is kept with it (see `SavedView::section_cut`).

use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// One piece's stretch of a cut: where it lies along the cut's direction, and how far it stands from the
/// cut's origin line towards the side kept.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stretch {
    /// Where the piece starts along the cut's direction.
    pub from: f64,
    /// Where the piece ends along the cut's direction.
    pub to: f64,
    /// How far the piece stands from the origin line, towards the side kept.
    pub offset: f64,
}

/// A section's cut: the stretches of its pieces, the side it keeps and how far it sees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionCut {
    /// The first piece's start, in plan (z is 0): the origin of the cut's direction.
    pub origin: Point,
    /// The first piece's direction, of length 1, in plan (z is 0).
    pub along: Point,
    /// The horizontal direction the view looks in, of length 1: the side the line looks to.
    pub keep: Point,
    /// The stretches the pieces cut, in the order the pieces are drawn.
    pub stretches: Vec<Stretch>,
    /// How far the view sees from the line, in model units.
    pub depth: f64,
}
