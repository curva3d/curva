//! Lines above a plan's cut (VisualARQ's "projection with overhead"). Slabs, beams and roofs of the
//! storey directly above the cut show their outline, dashed, solid or not at all as the style's
//! `Above` says. Only that storey: an object whose lowest point lies within the level above the cut
//! (up to and including the next level's slab), so a tall building does not pile up lines. On the top
//! level there is no limit, and the roof shows. Outlines only: no hatch and no fill.

use super::cut_style::CutStyle;
use super::*;
use curva_document::style::Above;

/// The dash and gap lengths of an overhead line, in millimetres of paper.
const OVERHEAD_DASHES: [f64; 2] = [3.0, 2.0];

/// The OPO types that show overhead: slabs, beams and roofs.
const OVERHEAD_TYPES: [&str; 3] = ["IfcSlab", "IfcBeam", "IfcRoof"];

/// The OPO type of a wall. Walls show overhead only when the view's wall setting shows them, and
/// then a wall line that lies over a wall of the cut storey is left out.
const WALL_OPO: &str = "IfcWall";

/// Whether an OPO type shows overhead: a slab, a beam or a roof.
#[must_use]
pub fn overhead_type(opo_type: &str) -> bool {
    OVERHEAD_TYPES.contains(&opo_type) || opo_type.starts_with("roof")
}

/// Whether an object's kind shows overhead.
fn overhead_kind(object: &Object, walls: bool) -> bool {
    match &object.shape {
        Shape::Opo(opo) => overhead_type(&opo.opo_type) || (walls && opo.opo_type == WALL_OPO),
        _ => false,
    }
}

/// The display meshes of the solids an object is made of that may lie in the storey above the cut:
/// each solid's bounds are checked first, so only those that can be there are meshed. For an OPO
/// object, the solids of its instance. `band` is the cut and the storey top (`None` for no top).
fn solid_meshes(
    state: &State,
    object: &Object,
    band: (f64, Option<f64>),
) -> Vec<curva_kernel::BodyMesh> {
    let Some(instance) = object.shape.as_instance() else {
        return Vec::new();
    };
    let (cut, top) = band;
    state
        .instance_shapes(&instance)
        .into_iter()
        .filter_map(|(shape, _)| match shape {
            Shape::Body(body) => {
                // No bounds means no way to rule the solid out: it is meshed, as before.
                let Ok((low, high)) = body.bounds() else {
                    return Some(body);
                };
                let could_be_above = high[2] > cut;
                let below_top = top.is_none_or(|top| low[2] < top);
                (could_be_above && below_top).then_some(body)
            }
            _ => None,
        })
        .filter_map(|body| body.mesh().ok())
        .collect()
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

/// The outlines of the slabs, beams and roofs of the storey above a plan's cut, in the model's own
/// points, each edge as a polyline. Empty when nothing qualifies. Shared by the
/// page (`plan_overhead`) and the screen's overlay, so both always show the same lines.
#[must_use]
pub fn overhead_polylines(
    state: &State,
    hidden_layers: &[u64],
    cut: f64,
    walls: bool,
) -> Vec<Vec<Point>> {
    let top = storey_top(state, cut);
    let outlines = if walls {
        cut_wall_footprints(state, cut)
    } else {
        Vec::new()
    };
    let mut lines = Vec::new();
    for object in state.objects.iter().filter(|o| o.space.is_none()) {
        if prints(state, object, hidden_layers).is_none() || !overhead_kind(object, walls) {
            continue;
        }
        let is_wall = matches!(&object.shape, Shape::Opo(opo) if opo.opo_type == WALL_OPO);
        // The solids are at their level's height already: the outline is placed at the level's
        // elevation when the object is made or moved onto a level.
        let meshes = solid_meshes(state, object, (cut, top));
        let low = meshes
            .iter()
            .flat_map(|mesh| mesh.positions.iter().map(|p| p[2]))
            .fold(f64::INFINITY, f64::min);
        if meshes.is_empty() || !in_storey(low, cut, top) {
            continue;
        }
        for mesh in &meshes {
            for edge in &mesh.edges {
                if edge.len() < 2 {
                    continue;
                }
                if is_wall && lies_over_a_wall(edge, &outlines) {
                    continue;
                }
                lines.push(edge.clone());
            }
        }
    }
    lines
}

/// The plan outlines of the walls that straddle the cut: each the convex hull of a wall solid's
/// corners in plan. A straight wall is a box, so its hull is its exact plan outline; a curved wall's
/// hull is a little larger than the wall.
fn cut_wall_footprints(state: &State, cut: f64) -> Vec<Vec<[f64; 2]>> {
    let mut outlines = Vec::new();
    for object in state.objects.iter().filter(|o| o.space.is_none()) {
        if !matches!(&object.shape, Shape::Opo(opo) if opo.opo_type == WALL_OPO) {
            continue;
        }
        let Some(instance) = object.shape.as_instance() else {
            continue;
        };
        for (shape, _) in state.instance_shapes(&instance) {
            let Shape::Body(body) = shape else {
                continue;
            };
            let Ok((low, high)) = body.bounds() else {
                continue;
            };
            if low[2] >= cut || high[2] <= cut {
                continue;
            }
            let Ok(mesh) = body.mesh() else {
                continue;
            };
            let points: Vec<[f64; 2]> = mesh.positions.iter().map(|p| [p[0], p[1]]).collect();
            let hull = convex_hull(points);
            if hull.len() >= 3 {
                outlines.push(hull);
            }
        }
    }
    outlines
}

/// The convex hull of plan points, counter-clockwise (the monotone chain).
fn convex_hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower: Vec<[f64; 2]> = Vec::new();
    for &p in &points {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<[f64; 2]> = Vec::new();
    for &p in points.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Whether a plan point lies inside or on a convex counter-clockwise outline.
fn inside_convex(outline: &[[f64; 2]], p: [f64; 2]) -> bool {
    let n = outline.len();
    (0..n).all(|i| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= 0.0
    })
}

/// Whether a line's middle lies over one of the wall outlines.
fn lies_over_a_wall(line: &[Point], outlines: &[Vec<[f64; 2]>]) -> bool {
    let (Some(first), Some(last)) = (line.first(), line.last()) else {
        return false;
    };
    let mid = [(first[0] + last[0]) / 2.0, (first[1] + last[1]) / 2.0];
    outlines.iter().any(|outline| inside_convex(outline, mid))
}

/// The overhead lines of a plan on paper: `overhead_polylines` through `project`, in the style's
/// overhead colour and dash. Empty for `Above::Hide`.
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
    let dashes = match style.above {
        Above::Dashed => OVERHEAD_DASHES.to_vec(),
        _ => Vec::new(),
    };
    let colour = colour_mode.ink(style.above_colour);
    let mut marks = Vec::new();
    for line in overhead_polylines(state, hidden_layers, cut, style.walls_above != Above::Hide) {
        let points: Vec<[f64; 2]> = line.iter().filter_map(|p| project(*p)).collect();
        if points.len() >= 2 {
            marks.push(Mark::Line {
                points,
                closed: false,
                colour,
                width: outline_width,
                dashes: dashes.clone(),
                source: None,
                arc: None,
            });
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slab, beam or roof is overhead; a wall, column, door or plain solid is not.
    #[test]
    fn only_slabs_beams_and_roofs_show_overhead() {
        assert!(overhead_type("IfcSlab") && overhead_type("IfcBeam"));
        assert!(overhead_type("roof-pitched"));
        assert!(overhead_type("IfcRoof"), "the Roof command's type");
        assert!(!overhead_type("IfcWall") && !overhead_type("IfcColumn"));
        assert!(!overhead_type("door-single-swing"));
    }

    /// An object shows overhead only when its lowest point is above the cut and below the storey top.
    #[test]
    fn a_diagonal_wall_covers_its_own_plan_outline_and_not_its_bounding_box() {
        // A band 140 mm wide along the diagonal from (0, 0) to (4000, 4000).
        let wall = convex_hull(vec![
            [-71.0, 71.0],
            [71.0, -71.0],
            [4071.0, 3929.0],
            [3929.0, 4071.0],
        ]);
        let outlines = vec![wall];
        // Its middle is over the wall, and so is a line lying along it.
        let on = [[1990.0, 1990.0, 0.0], [2010.0, 2010.0, 0.0]];
        assert!(
            lies_over_a_wall(&on, &outlines),
            "a line on the wall is over it"
        );
        // Inside the wall's bounding box but well off the diagonal: not over the wall.
        let off = [[1900.0, 100.0, 0.0], [1900.0, 100.0, 0.0]];
        assert!(
            !lies_over_a_wall(&off, &outlines),
            "the box corner is not the wall"
        );
        // The hull is the four corners, counter-clockwise.
        assert_eq!(
            convex_hull(vec![
                [0.0, 0.0],
                [1.0, 0.0],
                [1.0, 1.0],
                [0.0, 1.0],
                [0.5, 0.5]
            ])
            .len(),
            4
        );
    }

    #[test]
    fn an_object_shows_overhead_within_the_storey_above_the_cut() {
        assert!(
            in_storey(3000.0, 1000.0, Some(6000.0)),
            "the next level's slab"
        );
        assert!(
            !in_storey(6000.0, 1000.0, Some(6000.0)),
            "one storey higher"
        );
        assert!(!in_storey(500.0, 1000.0, Some(6000.0)), "below the cut");
        assert!(
            in_storey(9000.0, 1000.0, None),
            "the top level has no limit"
        );
    }
}
