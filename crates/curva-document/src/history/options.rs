//! The options of the makers: how each object is made from another, as data.

use curva_kernel::{Point, Similarity};
use serde::{Deserialize, Serialize};

/// The options of a mirror: the mirror it is made with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MirrorOptions {
    /// The mirror.
    pub change: Similarity,
}

/// The options of an offset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OffsetOptions {
    /// The direction straight out of the plane it was offset on.
    pub normal: Point,
    /// How far away it is.
    pub distance: f64,
    /// Which side it is on: `1.0` for the left looking along the source.
    pub side: f64,
    /// How its outside corners are filled; sharp in files from before #849.
    #[serde(default)]
    pub corner: curva_kernel::OffsetCorner,
    /// Which of the offset's curves it is, when the offset falls apart into several (#885).
    #[serde(default)]
    pub piece: usize,
    /// Rhino's `Loose` (#514): each vertex moved along its segment, not the offset of the curve.
    #[serde(default)]
    pub loose: bool,
    /// Rhino's `Trim` (#514): the loops an open curve's offset crosses itself with are taken
    /// away.
    #[serde(default)]
    pub trim: bool,
}

/// The options of a revolve: the axis it turns about, from `start` to `end`, the angle it starts
/// at (`start_angle`, 0 when not asked) and the degrees it turns through (`degrees`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RevolveOptions {
    /// The start of the axis.
    pub start: Point,
    /// The end of the axis.
    pub end: Point,
    /// How far round the axis from the curve the turn starts, in degrees.
    #[serde(default)]
    pub start_angle: f64,
    /// How far it turns, in degrees, up to a whole turn.
    pub degrees: f64,
}

/// The options of a sweep: whether the shape blends straight from one cross section to the next
/// (`GlobalShapeBlending`), instead of along an S.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SweepOptions {
    /// The surface closes from the last cross section back to the first (`Closed`).
    #[serde(default)]
    pub closed: bool,
    /// Blend straight from one cross section to the next.
    #[serde(default)]
    pub global_shape_blending: bool,
}

/// The options of a mesh: how fine, from 0 (coarse) to 1 (fine), as Rhino's slider
/// (`curva_mesh::density_tolerances`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshOptions {
    /// How fine the mesh is.
    pub density: f64,
}
