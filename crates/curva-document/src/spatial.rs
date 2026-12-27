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

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Body;

    fn marked_box(doc: &mut Document, lo: [f64; 3], size: [f64; 3]) -> u64 {
        let id = doc.add_body(Body::cuboid(lo, size).unwrap());
        doc.set_user_text(&[id], SPATIAL_KEY, "1");
        id
    }

    #[test]
    fn a_marked_solid_that_crosses_the_cut_height_closes_the_room() {
        let mut doc = Document::default();
        let level = doc.add_level("Ground floor", 0.0).expect("a level");
        marked_box(&mut doc, [0.0, 0.0, 0.0], [4000.0, 300.0, 3000.0]);
        assert!(!spatial_outlines(&doc, Some(level)).is_empty());
    }

    #[test]
    fn a_marked_solid_below_the_cut_height_does_not() {
        let mut doc = Document::default();
        let level = doc.add_level("Ground floor", 0.0).expect("a level");
        marked_box(&mut doc, [0.0, 0.0, 0.0], [4000.0, 300.0, 1000.0]);
        assert!(spatial_outlines(&doc, Some(level)).is_empty());
    }

    #[test]
    fn without_a_level_there_are_no_outlines() {
        let mut doc = Document::default();
        marked_box(&mut doc, [0.0, 0.0, 0.0], [4000.0, 300.0, 3000.0]);
        assert!(spatial_outlines(&doc, None).is_empty());
    }
}
