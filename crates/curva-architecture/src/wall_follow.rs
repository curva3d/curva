//! A wall that follows an object above it (WallExtend): its top line is the object's underside
//! over the wall, worked out by `top_line_under` from the object's solids. The top is worked out
//! again on each build, so a change to the object moves the wall's top with it. A wall whose object
//! is gone keeps the top line it was last given, stored under `top_line` in its inputs.

use crate::convert::MM;
use crate::top_line::top_line_under;
use crate::walls::WallSettings;
use curva_document::blocks::shape_placed;
use curva_document::opo::{OpoObject, PATH};
use curva_document::{Shape, State};
use curva_kernel::{Body, Point};

/// The input a wall keeps its top line under, in metres as OPO takes it: points (s, h).
pub const TOP_LINE: &str = "top_line";

/// The solids of an object a wall may follow, placed where it stands: a plain body, or an OPO
/// object's built copy. Empty when the object is gone or has no solids yet.
#[must_use]
pub fn solids_of(state: &State, target: u64) -> Vec<Body> {
    let Some(object) = state.objects.iter().find(|o| o.id == target) else {
        return Vec::new();
    };
    match &object.shape {
        Shape::Body(body) => vec![body.clone()],
        Shape::Opo(opo) => {
            let Some(copy) = state.blocks.iter().find(|d| Some(d.id) == opo.built) else {
                return Vec::new();
            };
            copy.objects
                .iter()
                .filter_map(|o| match shape_placed(&o.shape, &opo.placement)? {
                    Shape::Body(body) => Some(body),
                    _ => None,
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The top line `wall` takes under the object `target`, in metres, for a straight wall. `unit` is
/// how many millimetres one model unit is. None when the wall is not one straight piece, when
/// the object has no solids, or when the wall has no length.
#[must_use]
pub fn top_line_from(
    state: &State,
    target: u64,
    wall: &OpoObject,
    unit: f64,
) -> Option<Vec<Point>> {
    let path = wall.inputs.get(PATH)?;
    let [start, end] = path.as_slice() else {
        return None;
    };
    let solids = solids_of(state, target);
    if solids.is_empty() {
        return None;
    }
    let own = WallSettings::from_values(&wall.values).height;
    top_line_under(
        &solids,
        (*start).map(|c| c * unit),
        (*end).map(|c| c * unit),
        own,
    )
}

/// The top line a wall takes from the object it follows, if it follows one that is still there.
#[must_use]
pub fn top_line_of_wall(state: &State, wall: &OpoObject, unit: f64) -> Option<Vec<Point>> {
    let target = wall.follows?;
    if wall.opo_type == crate::members::BEAM_TYPE {
        // A beam is kept as its followed path: the two ends in model units.
        return crate::column_follow::beam_follow_path(state, target, wall, unit);
    }
    if wall.opo_type == crate::members::COLUMN_TYPE {
        // A column is kept as a single height at its foot: its top, as a line of one point.
        let top = crate::column_follow::column_follow_height(state, target, wall, unit)?;
        return Some(vec![[0.0, top / MM, 0.0]]);
    }
    top_line_from(state, target, wall, unit)
}

/// Whether a top line differs from the wall's own height anywhere: the object above it covers part
/// of the wall, so the wall reaches it there. `own` is the wall's own height, in millimetres.
#[must_use]
pub fn covers(top: &[Point], own: f64) -> bool {
    top.iter().any(|p| (p[1] * MM - own).abs() > 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;

    #[test]
    fn a_wall_following_a_missing_object_has_no_top_line_of_its_own() {
        let doc = Document::default();
        let wall =
            OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
        assert!(top_line_from(doc.state(), 999, &wall, 1.0).is_none());
        assert!(top_line_of_wall(doc.state(), &wall, 1.0).is_none());
    }

    #[test]
    fn a_plain_slab_above_gives_its_underside_as_the_top() {
        let mut doc = Document::default();
        let slab = doc.add_body(
            Body::cuboid([-1000.0, -500.0, 2000.0], [6000.0, 1000.0, 500.0]).expect("a box"),
        );
        let wall =
            OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
        let line = top_line_from(doc.state(), slab, &wall, 1.0).expect("a top line");
        assert!((line[0][1] - 2.0).abs() < 1e-6, "{line:?}");
        assert!((line[line.len() - 1][1] - 2.0).abs() < 1e-6, "{line:?}");
    }
}
