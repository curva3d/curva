//! Lines above a plan's cut (VisualARQ's "projection with overhead"). Only some kinds of object show
//! what lies above the cut: beams, slabs, roofs and stairs (OPO types), and plain solids. Walls, columns,
//! doors, windows, railings and spaces never do. An object the cut passes through, or that lies below it,
//! never does either: its part below the cut is drawn by `plans.rs`. For an object that qualifies, its
//! edges (the outline of the solid, such as a roof's eaves and ridge) are drawn when they lie within the
//! current level, dashed or solid as the style's `Above` says, or not at all.

use super::*;
use curva_document::style::{Above, Drawings};

/// The dash and gap lengths of an overhead line, in millimetres of paper.
const OVERHEAD_DASHES: [f64; 2] = [3.0, 2.0];

/// The OPO types that show what lies above the cut (VisualARQ's "projection with overhead").
const OVERHEAD_TYPES: [&str; 4] = ["Beam", "Slab", "Roof", "Stair"];

/// Whether an object's kind shows overhead: a plain solid, or one of the OPO types above.
fn overhead_kind(object: &Object) -> bool {
    match &object.shape {
        Shape::Body(_) => true,
        Shape::Opo(opo) => OVERHEAD_TYPES.contains(&opo.opo_type.as_str()),
        _ => false,
    }
}

/// The display meshes of the solids an object is made of: the body itself, or for an OPO object, the
/// solids of its instance.
fn solid_meshes(state: &State, object: &Object) -> Vec<curva_kernel::BodyMesh> {
    let shapes: Vec<Shape> = match object.shape.as_instance() {
        Some(instance) => state
            .instance_shapes(&instance)
            .into_iter()
            .map(|(shape, _)| shape)
            .collect(),
        None => vec![object.shape.clone()],
    };
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Body(body) => body.mesh().ok(),
            _ => None,
        })
        .collect()
}

/// The overhead lines of a plan: the edges of each qualifying object that lie wholly between the cut and
/// `top` (the level above, or unlimited), as lines of the style's overhead width and colour. Empty for
/// `Above::Hide`.
#[must_use]
pub fn plan_overhead(
    state: &State,
    hidden_layers: &[u64],
    drawings: &Drawings,
    outline_width: f64,
    [cut, top]: [f64; 2],
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    colour_mode: PrintColour,
) -> Vec<Mark> {
    if drawings.above == Above::Hide {
        return Vec::new();
    }
    let look = OverheadLook {
        dashes: match drawings.above {
            Above::Dashed => OVERHEAD_DASHES.to_vec(),
            _ => Vec::new(),
        },
        colour: colour_mode.ink(drawings.above_colour.to_f32()),
        width: if drawings.above_width > 0.0 {
            f64::from(drawings.above_width)
        } else {
            outline_width
        },
        cut,
        top,
    };
    let mut marks = Vec::new();
    for object in state.objects.iter().filter(|o| o.space.is_none()) {
        if prints(state, object, hidden_layers).is_none() || !overhead_kind(object) {
            continue;
        }
        let meshes = solid_meshes(state, object);
        let wholly_above = meshes
            .iter()
            .all(|mesh| mesh.positions.iter().all(|p| p[2] > cut));
        if meshes.is_empty() || !wholly_above {
            continue;
        }
        for mesh in &meshes {
            overhead_edges(mesh, object.id, &look, project, &mut marks);
        }
    }
    marks
}

/// The look the overhead lines are drawn with, and the heights they lie between.
struct OverheadLook {
    dashes: Vec<f64>,
    colour: [f32; 3],
    width: f64,
    cut: f64,
    top: f64,
}

/// Adds the overhead lines of one solid's edges to `marks`: each edge that lies within the level.
fn overhead_edges(
    mesh: &curva_kernel::BodyMesh,
    source: u64,
    look: &OverheadLook,
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    marks: &mut Vec<Mark>,
) {
    for edge in &mesh.edges {
        if edge.len() < 2 || edge.iter().any(|p| p[2] <= look.cut || p[2] > look.top) {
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
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;
    use curva_document::style::ViewStyle;
    use curva_kernel::Body;

    fn drawings(above: Above) -> Drawings {
        let mut drawings = ViewStyle::built_in("Wireframe").unwrap().drawings;
        drawings.above = above;
        drawings
    }

    /// A plain box from `low` to `high` high, with the cut at `cut` and no level above.
    fn overhead(above: Above, low: f64, high: f64, cut: f64) -> Vec<Mark> {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0, 0.0, low], [1000.0, 1000.0, high - low]).unwrap());
        let project = |p: Point| Some([p[0], p[1]]);
        plan_overhead(
            doc.state(),
            &[],
            &drawings(above),
            0.3,
            [cut, f64::INFINITY],
            &project,
            PrintColour::Display,
        )
    }

    /// A box floating wholly above the cut shows its edges dashed, with the dash pattern.
    #[test]
    fn dashed_overhead_lines_are_the_edges_of_a_solid_above_the_cut() {
        let marks = overhead(Above::Dashed, 600.0, 1000.0, 500.0);
        assert!(!marks.is_empty());
        for mark in &marks {
            assert!(
                matches!(mark, Mark::Line { dashes, .. } if dashes == &OVERHEAD_DASHES.to_vec())
            );
        }
    }

    /// A box the cut passes through shows no overhead lines: the plan draws its part below the cut.
    #[test]
    fn an_object_the_cut_passes_through_shows_no_overhead() {
        assert!(overhead(Above::Dashed, 0.0, 1000.0, 500.0).is_empty());
    }

    /// Nothing is drawn when the style hides overhead, and nothing when the cut is above the box.
    #[test]
    fn hidden_or_out_of_reach_overhead_draws_nothing() {
        assert!(overhead(Above::Hide, 600.0, 1000.0, 500.0).is_empty());
        assert!(overhead(Above::Dashed, 0.0, 1000.0, 1500.0).is_empty());
    }
}
