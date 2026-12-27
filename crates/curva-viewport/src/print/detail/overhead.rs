//! Lines above a plan's cut (VisualARQ's "projection with overhead"). Slabs, beams and roofs of the
//! storey directly above the cut show their outline, dashed, solid or not at all as the style's
//! `Above` says. Only that storey: an object whose lowest point lies within the level above the cut
//! (up to and including the next level's slab), so a tall building does not pile up lines. On the top
//! level there is no limit, and the roof shows. Outlines only: no hatch and no fill.

use super::*;
use super::cut_style::CutStyle;
use curva_document::style::Above;

/// The dash and gap lengths of an overhead line, in millimetres of paper.
const OVERHEAD_DASHES: [f64; 2] = [3.0, 2.0];

/// The OPO types that show overhead: slabs, beams and roofs.
const OVERHEAD_TYPES: [&str; 2] = ["IfcSlab", "IfcBeam"];

/// Whether an OPO type shows overhead: a slab, a beam or a roof.
#[must_use]
pub fn overhead_type(opo_type: &str) -> bool {
    OVERHEAD_TYPES.contains(&opo_type) || opo_type.starts_with("roof")
}

/// Whether an object's kind shows overhead.
fn overhead_kind(object: &Object) -> bool {
    match &object.shape {
        Shape::Opo(opo) => overhead_type(&opo.opo_type),
        _ => false,
    }
}

/// The display meshes of the solids an object is made of: for an OPO object, the solids of its
/// instance.
fn solid_meshes(state: &State, object: &Object) -> Vec<curva_kernel::BodyMesh> {
    let Some(instance) = object.shape.as_instance() else {
        return Vec::new();
    };
    state
        .instance_shapes(&instance)
        .into_iter()
        .filter_map(|(shape, _)| match shape {
            Shape::Body(body) => body.mesh().ok(),
            _ => None,
        })
        .collect()
}

/// The elevation of the level an object stands on; zero for an object with no level.
fn level_elevation(state: &State, object: &Object) -> f64 {
    match &object.shape {
        Shape::Opo(opo) => opo
            .level
            .and_then(|level| state.levels.get(level.id))
            .map_or(0.0, |level| level.elevation),
        _ => 0.0,
    }
}

/// The height of the level directly above the plan's cut, `None` on the top level (no limit).
#[must_use]
pub fn storey_top(state: &State, cut: f64) -> Option<f64> {
    let level = super::super::plan::shown_level(&state.levels, cut)?;
    state.levels.above(level).map(|above| above.elevation)
}

/// Whether an object whose lowest point is `low` shows overhead on a plan cut at `cut`: it lies above
/// the cut, and below the top of the storey (`top`, `None` for no limit).
#[must_use]
pub fn in_storey(low: f64, cut: f64, top: Option<f64>) -> bool {
    low > cut && top.is_none_or(|top| low < top)
}

/// The overhead lines of a plan: the outline of each slab, beam and roof of the storey above the cut,
/// as lines of the style's overhead width and colour. Empty for `Above::Hide`.
#[must_use]
pub fn plan_overhead(
    state: &State,
    hidden_layers: &[u64],
    style: &CutStyle,
    outline_width: f64,
    cut: f64,
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    colour_mode: PrintColour,
) -> Vec<Mark> {
    if style.above == Above::Hide {
        return Vec::new();
    }
    let look = OverheadLook {
        dashes: match style.above {
            Above::Dashed => OVERHEAD_DASHES.to_vec(),
            _ => Vec::new(),
        },
        colour: colour_mode.ink(style.above_colour),
        width: outline_width,
    };
    let top = storey_top(state, cut);
    let mut marks = Vec::new();
    for object in state.objects.iter().filter(|o| o.space.is_none()) {
        if prints(state, object, hidden_layers).is_none() || !overhead_kind(object) {
            continue;
        }
        let meshes = solid_meshes(state, object);
        // The solids are built at height zero of their level: lift them to the level's elevation.
        let lift = level_elevation(state, object);
        let low = meshes
            .iter()
            .flat_map(|mesh| mesh.positions.iter().map(|p| p[2] + lift))
            .fold(f64::INFINITY, f64::min);
        if meshes.is_empty() || !in_storey(low, cut, top) {
            continue;
        }
        for mesh in &meshes {
            overhead_edges(mesh, object.id, &look, project, &mut marks);
        }
    }
    marks
}

/// The look the overhead lines are drawn with.
struct OverheadLook {
    dashes: Vec<f64>,
    colour: [f32; 3],
    width: f64,
}

/// Adds the outline of one solid to `marks`: each of its edges, as a line.
fn overhead_edges(
    mesh: &curva_kernel::BodyMesh,
    source: u64,
    look: &OverheadLook,
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    marks: &mut Vec<Mark>,
) {
    for edge in &mesh.edges {
        if edge.len() < 2 {
            continue;
        }
        let points: Vec<[f64; 2]> = edge.iter().filter_map(|p| project(*p)).collect();
        if points.len() < 2 {
            continue;
        }
        marks.push(Mark::Line {
            points,
            closed: false,
            colour: look.colour,
            width: look.width,
            dashes: look.dashes.clone(),
            source: Some(source),
            arc: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slab, beam or roof is overhead; a wall, column, door or plain solid is not.
    #[test]
    fn only_slabs_beams_and_roofs_show_overhead() {
        assert!(overhead_type("IfcSlab") && overhead_type("IfcBeam"));
        assert!(overhead_type("roof-pitched"));
        assert!(!overhead_type("IfcWall") && !overhead_type("IfcColumn"));
        assert!(!overhead_type("door-single-swing"));
    }

    /// An object shows overhead only when its lowest point is above the cut and below the storey top.
    #[test]
    fn an_object_shows_overhead_within_the_storey_above_the_cut() {
        assert!(in_storey(3000.0, 1000.0, Some(6000.0)), "the next level's slab");
        assert!(!in_storey(6000.0, 1000.0, Some(6000.0)), "one storey higher");
        assert!(!in_storey(500.0, 1000.0, Some(6000.0)), "below the cut");
        assert!(in_storey(9000.0, 1000.0, None), "the top level has no limit");
    }
}
