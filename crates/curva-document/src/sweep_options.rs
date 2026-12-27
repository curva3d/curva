//! The options of a sweep recorded in its history (`SweepOptions`).

use serde::{Deserialize, Serialize};

/// How a sweep turns its cross sections as they travel along the rail (Rhino's `FrameStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum SweepFrameStyle {
    /// Rotation-minimising frames: the section keeps its angle to the rail (Rhino's Freeform).
    #[default]
    Freeform,
    /// Frames built from a fixed direction (Rhino's Roadlike), its default one: the plane's
    /// normal for a flat rail, else world Z.
    Roadlike,
}

/// The options of a sweep: whether the shape blends straight from one cross section to the next
/// (`GlobalShapeBlending`), instead of along an S; how its frames turn (`FrameStyle`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SweepOptions {
    /// The surface closes from the last cross section back to the first (`Closed`).
    #[serde(default)]
    pub closed: bool,
    /// Blend straight from one cross section to the next.
    #[serde(default)]
    pub global_shape_blending: bool,
    /// How the frames turn as the cross sections travel along the rail.
    #[serde(default)]
    pub frame_style: SweepFrameStyle,
}
