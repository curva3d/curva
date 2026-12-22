//! The plan data of an OPO object's built copy as a detail prints it (#987). On a plan (a detail
//! cut by level planes only) the copy's solids print as its plan says, and the plan prints its own
//! marks: each region in its material, a solid fill in its colour or a hatch of lines at the
//! sheet's scale, and the lines it adds (a jamb, a swing, the outline of each region), each once.
//! Plan data is read at medium detail, the only level the builder makes yet.

use curva_document::blocks::shape_placed;
use curva_document::clipping::PlaneCut;
use curva_document::drawing::Mark;
use curva_document::hatch::pattern_pieces;
use curva_document::plan::{HatchSpec, Level, LineFamily, PlanData, PlanHatch, ScaleMode};
use curva_document::{Object, Shape, State};
use curva_kernel::{Curve, Point};

use super::{Placing, PrintColour, Style};
use crate::page_hatch::{OpoHatch, OpoLine, OpoScale, colour_of, pattern_of, sheet_scale};

/// A plane's kept side is level when its first two components are within this of zero.
const LEVEL_TOLERANCE: f64 = 1e-9;

/// What a plan at medium detail does with a part of a category (OPO proposal 0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// Drawn from the part's solid: its cut prints, and the solid hides what is behind it.
    Show,
    /// Left out of the plan: the solid neither prints nor hides what is behind it.
    Hide,
    /// Left out of the solid's cut, and drawn in its place by the copy's own overlay (a door leaf
    /// drawn open). Shown when the copy has no overlay to draw.
    Symbol,
}

/// The default table of OPO proposal 0005 (`proposals/0005-lod-part-categories.md`, the second
/// table), plan column at medium detail. Membrane, trim, lintel and hardware are hidden; leaf and
/// sash are symbols. Every other category is shown, and so is one the table does not name.
#[must_use]
pub fn medium_plan(category: &str) -> Shown {
    match category {
        "membrane" | "trim" | "lintel" | "hardware" => Shown::Hide,
        "leaf" | "sash" => Shown::Symbol,
        _ => Shown::Show,
    }
}

/// A copy's plan at medium detail, placed where the copy's shapes are: the plan and the shapes are
/// both in the copy's own frame, and the instance that draws the copy places them alike.
#[derive(Debug)]
pub struct Placed {
    /// The plan's own lines, each once: its curves.
    pub lines: Vec<Curve>,
    /// The outlines of its regions, each once, with an edge two regions of one material share left
    /// out of both (so a joint reads as one region). Drawn as cut outlines, heavier than `lines`.
    pub cut_outlines: Vec<Curve>,
    /// Its hatched regions, with their outlines placed.
    pub regions: Vec<PlanHatch>,
}

/// The medium-detail plan of an object's built copy, placed by the instance that draws it; `None`
/// for an object with no plan at that level.
#[must_use]
pub fn placed(state: &State, object: &Object) -> Option<Placed> {
    let plan = of(state, object)?;
    let instance = object.shape.as_instance()?;
    let medium = plan.at(Level::Medium).ok()?;
    let place =
        |curve: &Curve| match shape_placed(&Shape::Curve(curve.clone()), &instance.placement) {
            Some(Shape::Curve(placed)) => Some(placed),
            _ => None,
        };
    let regions: Vec<PlanHatch> = medium
        .hatches
        .iter()
        .map(|region| {
            let loops: Vec<Curve> = region.loops.iter().filter_map(place).collect();
            PlanHatch {
                loops,
                ..PlanHatch::clone(region)
            }
        })
        .collect();
    // Each region's outline, sampled, so that an edge two regions of one material share can be
    // left out of both: the two then read as one region, with no line through their joint.
    let samples: Vec<Vec<Option<Vec<Point>>>> = regions
        .iter()
        .map(|region| region.loops.iter().map(|outline| outline.sample().ok()).collect())
        .collect();
    let mut edges: Vec<OutlineEdge> = Vec::new();
    for (index, (region, samples)) in regions.iter().zip(&samples).enumerate() {
        for points in samples.iter().flatten() {
            for (a, b) in edges_of(points) {
                edges.push(OutlineEdge {
                    region: index,
                    material: region.hatch.material.clone(),
                    a,
                    b,
                });
            }
        }
    }
    let mut lines: Vec<Curve> = Vec::new();
    for curve in medium
        .curves
        .iter()
        .map(|line| &line.curve)
        .filter_map(place)
    {
        push_line(&mut lines, curve);
    }
    let mut cut_outlines: Vec<Curve> = Vec::new();
    for (index, (region, samples)) in regions.iter().zip(&samples).enumerate() {
        for (outline, points) in region.loops.iter().zip(samples) {
            let runs = points
                .as_ref()
                .and_then(|points| open_runs(points, index, &region.hatch.material, &edges));
            match runs {
                None => push_line(&mut cut_outlines, outline.clone()),
                Some(runs) => {
                    for run in runs {
                        if let Ok(curve) = Curve::polyline(run, false) {
                            push_line(&mut cut_outlines, curve);
                        }
                    }
                }
            }
        }
    }
    Some(Placed {
        lines,
        cut_outlines,
        regions,
    })
}

/// Adds `curve` to `lines` unless it is there already.
fn push_line(lines: &mut Vec<Curve>, curve: Curve) {
    if !lines.contains(&curve) {
        lines.push(curve);
    }
}

/// Two edges count as one line when their ends are within this distance, in metres, of it.
const COLLINEAR_TOLERANCE: f64 = 1.0e-6;

/// The edges of a closed loop of points, each as its two ends; a zero-length edge is left out.
fn edges_of(points: &[Point]) -> Vec<(Point, Point)> {
    let mut edges = Vec::new();
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        if a != b {
            edges.push((a, b));
        }
    }
    edges
}

fn sub(p: Point, q: Point) -> Point {
    [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}

fn dot(u: Point, v: Point) -> f64 {
    u[0] * v[0] + u[1] * v[1] + u[2] * v[2]
}

fn cross(u: Point, v: Point) -> Point {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

/// One edge of a region's outline, with the region it belongs to and that region's material.
struct OutlineEdge {
    region: usize,
    material: String,
    a: Point,
    b: Point,
}

/// The parts of the edge `a`-`b` that edges of other regions of its material also cover, as
/// ranges of its length from 0 (at `a`) to 1 (at `b`). Only edges on the same line count.
fn covered_by(a: Point, b: Point, others: &[&OutlineEdge]) -> Vec<(f64, f64)> {
    let d = sub(b, a);
    let len2 = dot(d, d);
    let mut covered = Vec::new();
    if len2 <= 0.0 {
        return covered;
    }
    let len = len2.sqrt();
    let off_line = |p: Point| {
        let w = sub(p, a);
        cross(w, d).iter().map(|c| c * c).sum::<f64>().sqrt() / len
    };
    let along = |p: Point| dot(sub(p, a), d) / len2;
    for other in others {
        if off_line(other.a) > COLLINEAR_TOLERANCE || off_line(other.b) > COLLINEAR_TOLERANCE {
            continue;
        }
        let (ta, tb) = (along(other.a), along(other.b));
        let (lo, hi) = (ta.min(tb).max(0.0), ta.max(tb).min(1.0));
        if hi > lo {
            covered.push((lo, hi));
        }
    }
    covered
}

/// The pieces of the edge `a`-`b` that no edge of another region of its material covers, in order
/// along the edge, each as its start and end.
fn uncovered(a: Point, b: Point, others: &[&OutlineEdge]) -> Vec<(Point, Point)> {
    let mut covered = covered_by(a, b, others);
    covered.sort_by(|x, y| x.0.total_cmp(&y.0));
    let at = |t: f64| {
        if t <= 0.0 {
            a
        } else if t >= 1.0 {
            b
        } else {
            [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
        }
    };
    let mut pieces = Vec::new();
    let mut start = 0.0;
    for (lo, hi) in covered {
        if lo > start {
            pieces.push((at(start), at(lo)));
        }
        if hi > start {
            start = hi;
        }
    }
    if start < 1.0 {
        pieces.push((at(start), b));
    }
    pieces
}

/// The runs of a region's outline that no other region of its material covers. `None` when no
/// edge of the outline is covered: it is then drawn whole.
fn open_runs(
    points: &[Point],
    region: usize,
    material: &str,
    edges: &[OutlineEdge],
) -> Option<Vec<Vec<Point>>> {
    let others: Vec<&OutlineEdge> = edges
        .iter()
        .filter(|edge| edge.region != region && edge.material == material)
        .collect();
    let mut any_covered = false;
    let mut runs: Vec<Vec<Point>> = Vec::new();
    for (a, b) in edges_of(points) {
        let pieces = uncovered(a, b, &others);
        if !(pieces.len() == 1 && pieces[0] == (a, b)) {
            any_covered = true;
        }
        for (from, to) in pieces {
            let continues = runs.last().and_then(|run| run.last()) == Some(&from);
            if continues {
                if let Some(run) = runs.last_mut() {
                    run.push(to);
                }
            } else {
                runs.push(vec![from, to]);
            }
        }
    }
    any_covered.then_some(runs)
}

/// The plan data of an object's built copy, if it has any.
fn of<'a>(state: &'a State, object: &Object) -> Option<&'a PlanData> {
    let definition = object.shape.as_instance()?.definition;
    state
        .blocks
        .iter()
        .find(|block| block.id == definition)?
        .plan
        .as_ref()
}

/// Whether every plane that cuts a detail is level, so that the detail is a plan and its regions
/// lie on the cut. A detail with no plane is not a plan.
#[must_use]
pub fn is_plan(cuts: &[PlaneCut]) -> bool {
    !cuts.is_empty()
        && cuts
            .iter()
            .all(|cut| cut.keep[0].abs() < LEVEL_TOLERANCE && cut.keep[1].abs() < LEVEL_TOLERANCE)
}

/// How a medium-detail plan treats the solids of an object's built copy, by their index among the
/// copy's shapes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SolidPlan {
    /// The solids whose cut prints: their part is shown.
    pub drawn: Vec<usize>,
    /// The solids the plan leaves out: hidden parts, and symbols the copy draws in their place.
    /// They print nothing and hide nothing. A solid no part names is in neither list: it hides
    /// what is behind it and prints nothing (a door's frame, which its jambs draw; a wall's layers,
    /// which their regions draw).
    pub left_out: Vec<usize>,
}

/// The medium-detail solid plan of an object's built copy. `None` for an object with no plan at
/// that level, whose solids are cut as they are.
#[must_use]
pub fn solid_plan(state: &State, object: &Object) -> Option<SolidPlan> {
    let plan = of(state, object)?.at(Level::Medium).ok()?;
    if plan.hatches.is_empty() && plan.curves.is_empty() && plan.parts.is_empty() {
        return None;
    }
    // A symbol is left out only where the copy draws something in its place.
    let overlay = !plan.hatches.is_empty() || !plan.curves.is_empty();
    let mut solids = SolidPlan::default();
    for part in &plan.parts {
        match medium_plan(&part.category) {
            Shown::Show => solids.drawn.push(part.shape),
            Shown::Hide => solids.left_out.push(part.shape),
            Shown::Symbol if overlay => solids.left_out.push(part.shape),
            Shown::Symbol => solids.drawn.push(part.shape),
        }
    }
    Some(solids)
}

/// Adds the materials of a plan's regions that have no hatch definition to `names`, each once. Such
/// a region has no fill, only its outline (see `region_marks`), so the drawing names the material.
pub(super) fn unhatched(regions: &[PlanHatch], names: &mut Vec<String>) {
    for region in regions {
        let material = &region.hatch.material;
        if region.hatch.spec.is_none() && !region.loops.is_empty() && !names.contains(material) {
            names.push(material.clone());
        }
    }
}

/// Appends the marks of a plan's regions, at the detail's scale `denominator`: a solid fill in its
/// colour, or a hatch of lines in its pattern, starting at the model's origin. A region whose
/// material the object does not define has no fill, and its outline is still drawn as a line.
pub(super) fn region_marks(
    regions: &[PlanHatch],
    placing: &Placing<'_>,
    denominator: f64,
    colour_mode: PrintColour,
    style: &Style,
    source: u64,
    marks: &mut Vec<Mark>,
) {
    for region in regions {
        let rings: Vec<Vec<[f64; 2]>> = region
            .loops
            .iter()
            .filter_map(|outline| outline.sample().ok())
            .filter_map(|points| placing.outline(&points))
            .collect();
        if rings.is_empty() {
            continue;
        }
        match &region.hatch.spec {
            Some(HatchSpec::Solid { colour }) => {
                if let Some(fill) = colour_of(colour) {
                    marks.push(Mark::Fill {
                        contours: rings,
                        colour: colour_mode.ink(fill),
                        source: Some(source),
                    });
                }
            }
            Some(HatchSpec::Lines { scale, families }) => {
                let scale = opo_scale(*scale);
                let Some(factor) = sheet_scale(scale, denominator) else {
                    continue;
                };
                let Some(start) = (placing.project)([0.0; 3]) else {
                    continue;
                };
                let hatch = OpoHatch::Lines {
                    scale,
                    lines: families.iter().map(opo_line).collect(),
                };
                let pattern = pattern_of(&region.hatch.material, &hatch);
                for (from, to) in pattern_pieces(&pattern, &rings, factor, 0.0, start) {
                    marks.push(Mark::Line {
                        points: vec![from, to],
                        closed: false,
                        colour: style.colour,
                        width: super::paper_weights::HATCH_MM,
                        dashes: Vec::new(),
                        source: Some(source),
                    });
                }
            }
            None => {}
        }
    }
}

/// How an OPO hatch's sizes are read on a drawing, as the plan gives them.
fn opo_scale(scale: ScaleMode) -> OpoScale {
    match scale {
        ScaleMode::Paper => OpoScale::Paper,
        ScaleMode::Model => OpoScale::Model,
    }
}

/// One family of an OPO hatch: the plan gives its angle in radians, the hatch takes degrees.
fn opo_line(family: &LineFamily) -> OpoLine {
    OpoLine {
        angle: family.angle.to_degrees(),
        origin: family.origin,
        offset: family.offset,
        dashes: family.dashes.clone(),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod joins {
    use super::*;

    fn square(x0: f64) -> Vec<Point> {
        vec![
            [x0, 0.0, 0.0],
            [x0 + 1.0, 0.0, 0.0],
            [x0 + 1.0, 1.0, 0.0],
            [x0, 1.0, 0.0],
        ]
    }

    fn edges(regions: &[(&str, Vec<Point>)]) -> Vec<OutlineEdge> {
        let mut out = Vec::new();
        for (index, (material, points)) in regions.iter().enumerate() {
            for (a, b) in edges_of(points) {
                out.push(OutlineEdge {
                    region: index,
                    material: (*material).to_owned(),
                    a,
                    b,
                });
            }
        }
        out
    }

    fn has_piece(runs: &[Vec<Point>], from: Point, to: Point) -> bool {
        runs.iter()
            .any(|run| run.windows(2).any(|w| w[0] == from && w[1] == to))
    }

    #[test]
    fn a_shared_edge_of_one_material_is_left_out_of_both_outlines() {
        let (a, b) = (square(0.0), square(1.0));
        let all = edges(&[("brick", a.clone()), ("brick", b.clone())]);
        // The right side of the first square, from (1,0) to (1,1), is the second square's left.
        let runs = open_runs(&a, 0, "brick", &all).expect("a shared edge");
        assert!(!has_piece(&runs, [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]));
        assert!(has_piece(&runs, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let runs = open_runs(&b, 1, "brick", &all).expect("a shared edge");
        assert!(!has_piece(&runs, [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]));
    }

    #[test]
    fn a_short_wall_meeting_a_long_one_in_a_t_leaves_the_long_one_its_ends() {
        // A long wall from (0,0) to (4,1), and a short one standing on its top edge from x 1 to 3.
        let long = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let short = vec![
            [1.0, 1.0, 0.0],
            [3.0, 1.0, 0.0],
            [3.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
        ];
        let all = edges(&[("brick", long.clone()), ("brick", short.clone())]);
        let runs = open_runs(&long, 0, "brick", &all).expect("a shared part");
        // The part of the top edge under the short wall is gone; its two ends remain.
        assert!(!has_piece(&runs, [3.0, 1.0, 0.0], [1.0, 1.0, 0.0]));
        assert!(has_piece(&runs, [4.0, 1.0, 0.0], [3.0, 1.0, 0.0]));
        assert!(has_piece(&runs, [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]));
        // The short wall's bottom, all of it under the long wall's top, is gone.
        let runs = open_runs(&short, 1, "brick", &all).expect("a shared edge");
        assert!(!has_piece(&runs, [1.0, 1.0, 0.0], [3.0, 1.0, 0.0]));
    }

    #[test]
    fn different_materials_keep_their_shared_edge() {
        let all = edges(&[("brick", square(0.0)), ("concrete", square(1.0))]);
        assert!(open_runs(&square(0.0), 0, "brick", &all).is_none());
        assert!(open_runs(&square(1.0), 1, "concrete", &all).is_none());
    }
}
