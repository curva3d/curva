//! Lines above a plan's cut (VisualARQ's "projection with overhead"): the edges of solids that lie
//! wholly above the cut and within the current level, drawn dashed or solid as the style's `Above` says,
//! or not at all. The part of a solid below the cut is drawn by `plans.rs`; this adds only what is above
//! it. An edge that crosses the cut is left out, a simplification noted in the spec.

use super::*;
use curva_document::style::{Above, Drawings};

/// The dash and gap lengths of an overhead line, in millimetres of paper.
const OVERHEAD_DASHES: [f64; 2] = [3.0, 2.0];

/// The overhead lines of a plan: every solid edge wholly between the cut and `top` (the level above,
/// or unlimited), as a line of `outline_width` in the style's overhead colour. Empty for `Above::Hide`.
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
    let dashes = match drawings.above {
        Above::Dashed => OVERHEAD_DASHES.to_vec(),
        _ => Vec::new(),
    };
    let colour = colour_mode.ink(drawings.above_colour.to_f32());
    // The style's own overhead width, or the outline width while that is left at zero.
    let width = if drawings.above_width > 0.0 {
        f64::from(drawings.above_width)
    } else {
        outline_width
    };
    let mut marks = Vec::new();
    for object in state.objects.iter().filter(|o| o.space.is_none()) {
        if prints(state, object, hidden_layers).is_none() {
            continue;
        }
        let Shape::Body(body) = &object.shape else {
            continue;
        };
        let Ok(mesh) = body.mesh() else {
            continue;
        };
        for edge in &mesh.edges {
            if edge.len() < 2 || edge.iter().any(|p| p[2] <= cut || p[2] > top) {
                continue;
            }
            let points: Vec<[f64; 2]> = edge.iter().filter_map(|p| project(*p)).collect();
            if points.len() < 2 {
                continue;
            }
            marks.push(Mark::Line {
                points,
                closed: false,
                colour,
                width,
                dashes: dashes.clone(),
                source: Some(object.id),
            });
        }
    }
    marks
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

    /// A box from 0 to 1000 high, with the cut at `cut`: its top edges are overhead, its vertical ones
    /// cross the cut and are left out.
    fn overhead(above: Above, cut: f64) -> Vec<Mark> {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0; 3], [1000.0; 3]).unwrap());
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

    /// Dashed overhead lines are the box's top edges, with the dash pattern; the cut between the top and
    /// the bottom leaves out the vertical edges.
    #[test]
    fn dashed_overhead_lines_are_the_top_edges_above_the_cut() {
        let marks = overhead(Above::Dashed, 500.0);
        assert!(!marks.is_empty());
        for mark in &marks {
            assert!(
                matches!(mark, Mark::Line { dashes, .. } if dashes == &OVERHEAD_DASHES.to_vec())
            );
        }
    }

    /// Nothing is drawn above the cut when the style hides it, and nothing when the cut is above the box.
    #[test]
    fn hidden_or_out_of_reach_overhead_draws_nothing() {
        assert!(overhead(Above::Hide, 500.0).is_empty());
        assert!(overhead(Above::Dashed, 1500.0).is_empty());
    }
}
