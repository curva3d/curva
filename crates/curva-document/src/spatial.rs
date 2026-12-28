//! The outlines of marked objects that close rooms (`SpatialElementSet`, spec `docs/specs/spaces.md`
//! where it is written). A solid, surface or block marked with [`SPATIAL_KEY`] gives its outline
//! where it crosses the room's cut height, and the room finder takes that outline as a closing
//! curve. The finder itself is in `rooms`; this module only hands it the outlines.
//!
//! Meshes and SubD objects are not cut yet: the kernel has no section for them.

use crate::cutting::cut_outlines;
use crate::rooms::SPATIAL_KEY;
use crate::{Document, Shape};
use curva_kernel::Curve;

/// The height above a level's floor at which the rooms are cut, in millimetres.
pub const CUT_ABOVE_FLOOR: f64 = 1200.0;

/// The outlines of the marked solids, surfaces and blocks where they cross the cut height of
/// `level`. Empty without a level.
#[must_use]
pub fn spatial_outlines(doc: &Document, level: Option<u64>) -> Vec<Curve> {
    let state = doc.state();
    let Some(floor) = level.and_then(|id| state.levels.get(id)) else {
        return Vec::new();
    };
    let at = [0.0, 0.0, floor.elevation + CUT_ABOVE_FLOOR];
    let normal = [0.0, 0.0, 1.0];
    let mut outlines = Vec::new();
    for object in state
        .objects
        .iter()
        .filter(|o| o.user_text.contains_key(SPATIAL_KEY))
    {
        match &object.shape {
            Shape::Body(body) => outlines.extend(cut_outlines(body, at, normal, &[])),
            Shape::Instance(_) => {
                if let Some(instance) = object.shape.as_instance() {
                    for (shape, _) in doc.instance_shapes(&instance) {
                        if let Some(body) = shape.body() {
                            outlines.extend(cut_outlines(body, at, normal, &[]));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    outlines
}

