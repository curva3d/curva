//! Records for surfaces and solids made from curves, which keep those curves as their inputs, so
//! that they remake when a curve moves: an extrusion, a two-rail sweep, a planar surface and a
//! network surface.

use crate::ExtrudeOptions;
use crate::history::{EXTRUDE, NETWORK, PLANAR, Recipe, SWEEP2, linked};

impl Recipe {
    /// A surface or solid pulled from the curves `inputs`, in a straight line.
    #[must_use]
    pub fn extrude(inputs: &[u64], options: &ExtrudeOptions) -> Self {
        Self::new(EXTRUDE, options, linked(inputs))
    }

    /// A surface swept along the rails `inputs[..2]` through the cross sections `inputs[2..]`.
    #[must_use]
    pub fn sweep2(inputs: &[u64]) -> Self {
        Self::new(SWEEP2, &serde_json::Value::Null, linked(inputs))
    }

    /// A planar surface through the closed curves `inputs`, with the curves inside as holes.
    #[must_use]
    pub fn planar(inputs: &[u64]) -> Self {
        Self::new(PLANAR, &serde_json::Value::Null, linked(inputs))
    }

    /// A network surface through the curves `inputs`, split into two families by [`network_families`].
    #[must_use]
    pub fn network(inputs: &[u64]) -> Self {
        Self::new(NETWORK, &serde_json::Value::Null, linked(inputs))
    }
}
