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
    /// The outlines of its regions, each once, with the parts that lie inside another region of their
    /// material left out (so joined regions read as one area, with no line through their joint).
    /// Drawn as cut outlines, heavier than `lines`.
    pub cut_outlines: Vec<Curve>,
    /// Its hatched regions, with their outlines placed.
    pub regions: Vec<PlanHatch>,
}

/// The medium-detail plan of an object's built copy, placed by the instance that draws it; `None`
/// for an object with no plan at that level.
#[must_use]
pub fn placed(state: &State, object: &Object) -> Option<Placed> {
    placed_sheet(state, &[object]).into_iter().next().flatten()
}

/// The parts of one object's plan, placed, before any joint between objects is left out.
struct Parts {
    regions: Vec<PlanHatch>,
    /// Each region's loops, sampled; `None` where a loop could not be sampled.
    samples: Vec<Vec<Option<Vec<Point>>>>,
    lines: Vec<Curve>,
}

fn parts_of(state: &State, object: &Object) -> Option<Parts> {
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
    let samples: Vec<Vec<Option<Vec<Point>>>> = regions
        .iter()
        .map(|region| region.loops.iter().map(|outline| outline.sample().ok()).collect())
        .collect();
    let mut lines: Vec<Curve> = Vec::new();
    for curve in medium
        .curves
        .iter()
        .map(|line| &line.curve)
        .filter_map(place)
    {
        push_line(&mut lines, curve);
    }
    Some(Parts {
        regions,
        samples,
        lines,
    })
}

/// The placed plans of `objects`, drawn on one sheet: one entry for each object, `None` where it has
/// no plan. A joint between two objects' regions of one material is left out of both outlines, so
/// two walls that meet read as one region, with no line through the joint. Only the objects given
/// are compared, so the caller decides what the sheet draws.
#[must_use]
pub fn placed_sheet(state: &State, objects: &[&Object]) -> Vec<Option<Placed>> {
    let parts: Vec<Option<Parts>> = objects
        .iter()
        .map(|object| parts_of(state, object))
        .collect();
    // Every region of the sheet, numbered across the objects, with the edges of its loops.
    let mut edges: Vec<OutlineEdge> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    let mut next = 0;
    for part in &parts {
        offsets.push(next);
        let Some(part) = part else {
            continue;
        };
        for (index, (region, samples)) in part.regions.iter().zip(&part.samples).enumerate() {
            for points in samples.iter().flatten() {
                for (a, b) in edges_of(points) {
                    edges.push(OutlineEdge {
                        region: next + index,
                        material: region.hatch.material.clone(),
                        a,
                        b,
                    });
                }
            }
        }
        next += part.regions.len();
    }
    parts
        .into_iter()
        .zip(offsets)
        .map(|(part, offset)| {
            let part = part?;
            let mut cut_outlines: Vec<Curve> = Vec::new();
            for (index, (region, samples)) in part.regions.iter().zip(&part.samples).enumerate() {
                for (outline, points) in region.loops.iter().zip(samples) {
                    let runs = points.as_ref().and_then(|points| {
                        open_runs(points, offset + index, &region.hatch.material, &edges)
                    });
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
                lines: part.lines,
                cut_outlines,
                regions: part.regions,
            })
        })
        .collect()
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

/// How far, in metres, the probe beside an outline's edge reaches to tell which side is inside.
const EDGE_PROBE: f64 = 1.0e-5;

/// The point at `t` along the edge `a`-`b`, from `a` at 0 to `b` at 1.
fn point_at(a: Point, b: Point, t: f64) -> Point {
    if t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
    }
}

/// Where `p` lies along the edge `a`-`b`, from 0 at `a` to 1 at `b`, when it is on that edge's line
/// and strictly between its ends.
fn param_on(a: Point, b: Point, p: Point) -> Option<f64> {
    let r = sub(b, a);
    let len2 = dot(r, r);
    if len2 <= 0.0 {
        return None;
    }
    let w = sub(p, a);
    let off = cross(w, r).iter().map(|c| c * c).sum::<f64>().sqrt() / len2.sqrt();
    let t = dot(w, r) / len2;
    (off <= COLLINEAR_TOLERANCE && t > 0.0 && t < 1.0).then_some(t)
}

/// Where the edge `a`-`b` crosses the edge `c`-`d` inside both, as its parameter along `a`-`b`.
fn crossing_param(a: Point, b: Point, c: Point, d: Point) -> Option<f64> {
    let r = sub(b, a);
    let s = sub(d, c);
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() < 1.0e-12 {
        return None;
    }
    let qp = sub(c, a);
    let t = (qp[0] * s[1] - qp[1] * s[0]) / denom;
    let u = (qp[0] * r[1] - qp[1] * r[0]) / denom;
    (t > 0.0 && t < 1.0 && (0.0..=1.0).contains(&u)).then_some(t)
}

/// Whether the plan point `p` is inside `region`, counting the crossings of a ray to its right with
/// every loop of the region (so a hole is outside).
fn inside_region(p: Point, region: usize, edges: &[OutlineEdge]) -> bool {
    let mut inside = false;
    for edge in edges.iter().filter(|edge| edge.region == region) {
        let (a, b) = (edge.a, edge.b);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if x > p[0] {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether the piece of the edge `a`-`b` at `mid`, of `region`, has another region of its material
/// on its outside: then the piece is a line inside the joined area, and is left out.
fn inside_another(
    a: Point,
    b: Point,
    mid: Point,
    region: usize,
    others: &[&OutlineEdge],
    edges: &[OutlineEdge],
) -> bool {
    let d = sub(b, a);
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if len <= 0.0 {
        return false;
    }
    let step = |side: f64| {
        [
            mid[0] - side * d[1] / len * EDGE_PROBE,
            mid[1] + side * d[0] / len * EDGE_PROBE,
            mid[2],
        ]
    };
    let outside = if inside_region(step(1.0), region, edges) {
        step(-1.0)
    } else {
        step(1.0)
    };
    others
        .iter()
        .any(|other| inside_region(outside, other.region, edges))
}

/// The pieces of the edge `a`-`b` of `region`, in order along it, each as its start and end and
/// whether it lies inside another region of its material. The edge is cut where the other regions'
/// edges cross or end on it, so each piece is wholly inside or wholly outside.
fn split_edge(
    a: Point,
    b: Point,
    region: usize,
    others: &[&OutlineEdge],
    edges: &[OutlineEdge],
) -> Vec<(Point, Point, bool)> {
    let mut ts = vec![0.0, 1.0];
    for other in others {
        ts.extend(crossing_param(a, b, other.a, other.b));
        for p in [other.a, other.b] {
            ts.extend(param_on(a, b, p));
        }
    }
    ts.sort_by(|x, y| x.total_cmp(y));
    ts.dedup_by(|x, y| (*x - *y).abs() < 1.0e-12);
    ts.windows(2)
        .filter(|w| w[0] < w[1])
        .map(|w| {
            let mid = point_at(a, b, (w[0] + w[1]) / 2.0);
            let inside = inside_another(a, b, mid, region, others, edges);
            (point_at(a, b, w[0]), point_at(a, b, w[1]), inside)
        })
        .collect()
}

/// The runs of a region's outline that lie outside every other region of its material. `None` when
/// no part of the outline lies inside one: it is then drawn whole.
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
    let mut any_inside = false;
    let mut runs: Vec<Vec<Point>> = Vec::new();
    for (a, b) in edges_of(points) {
        for (from, to, inside) in split_edge(a, b, region, &others, edges) {
            if inside {
                any_inside = true;
                continue;
            }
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
    any_inside.then_some(runs)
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
    fn a_mitred_corner_has_no_line_through_the_joined_square() {
        // A horizontal wall mitred at 45 degrees where it meets a vertical wall that covers the
        // corner square. The mitre runs inside the vertical wall, so it is no outline; the outside
        // edges stay.
        let across = vec![
            [0.0, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [4.9, 0.1, 0.0],
            [0.0, 0.1, 0.0],
        ];
        let up = vec![
            [4.9, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [5.1, 3.0, 0.0],
            [4.9, 3.0, 0.0],
        ];
        let all = edges(&[("brick", across.clone()), ("brick", up.clone())]);
        let runs = open_runs(&across, 0, "brick", &all).expect("a shared part");
        assert!(!has_piece(&runs, [5.1, -0.1, 0.0], [4.9, 0.1, 0.0]));
        assert!(has_piece(&runs, [4.9, 0.1, 0.0], [0.0, 0.1, 0.0]));
        // The bottom edge stays where it is outside the vertical wall.
        // Its end is where the vertical wall's edge meets it: 4.9 up to rounding, within the tolerance.
        let near = |p: Point, q: Point| (0..3).all(|i| (p[i] - q[i]).abs() < COLLINEAR_TOLERANCE);
        assert!(runs.iter().any(|run| run
            .windows(2)
            .any(|w| near(w[0], [0.0, -0.1, 0.0]) && near(w[1], [4.9, -0.1, 0.0]))));
        // The vertical wall's inner side, inside the horizontal one, is gone too.
        let runs = open_runs(&up, 1, "brick", &all).expect("a shared part");
        assert!(!has_piece(&runs, [4.9, 0.1, 0.0], [4.9, -0.1, 0.0]));
        assert!(has_piece(&runs, [5.1, 3.0, 0.0], [4.9, 3.0, 0.0]));
    }

    #[test]
    fn a_mitre_sampled_on_two_grids_is_left_out() {
        // Two plaster layers meet at the 45 degree mitre x + y = 5000 (in mm), from the inner corner
        // (4900, 100) to the outer one (4885, 115). Each samples that mitre on its own grid, as the
        // real outlines do: one walks from the inner corner, the other from the outer one.
        let steps = 37;
        let mitre_from_inner: Vec<Point> = (0..=steps)
            .map(|k| {
                let t = 15.0 * k as f64 / steps as f64;
                [4900.0 - t, 100.0 + t, 0.0]
            })
            .collect();
        let mitre_from_outer: Vec<Point> = (0..=steps)
            .map(|k| {
                let t = 15.0 * k as f64 / steps as f64;
                [4885.0 + t, 115.0 - t, 0.0]
            })
            .collect();
        let mut top = vec![[4800.0, 100.0, 0.0]];
        top.extend(mitre_from_inner.iter().copied());
        top.push([4885.0, 115.0, 0.0]);
        top.push([4800.0, 115.0, 0.0]);
        // The mitre from the outer corner runs to the inner one: the left wall's end.
        let mut left: Vec<Point> = mitre_from_outer.clone();
        left.push([4900.0, 160.0, 0.0]);
        left.push([4885.0, 160.0, 0.0]);
        let all = edges(&[("plaster", top.clone()), ("plaster", left.clone())]);
        let runs = open_runs(&top, 0, "plaster", &all).expect("a shared part");
        let mitre_kept = runs.iter().any(|run| {
            run.windows(2).any(|w| {
                let on_mitre = |p: Point| (p[0] + p[1] - 5000.0).abs() < 1.0e-6;
                on_mitre(w[0]) && on_mitre(w[1])
            })
        });
        assert!(!mitre_kept, "the mitre between the two plasters is drawn");
    }

    #[test]
    fn a_mitre_in_millimetres_between_two_plaster_layers_is_left_out() {
        // The real L's corner, in millimetres: the horizontal wall's top plaster ends in a 45 degree
        // mitre from (900, 100) to (885, 115), and the vertical wall's left plaster ends on it.
        let top = vec![[0.0, 100.0, 0.0], [900.0, 100.0, 0.0], [885.0, 115.0, 0.0], [0.0, 115.0, 0.0]];
        let left = vec![[885.0, 115.0, 0.0], [900.0, 100.0, 0.0], [900.0, 160.0, 0.0], [885.0, 160.0, 0.0]];
        let all = edges(&[("plaster", top.clone()), ("plaster", left.clone())]);
        let runs = open_runs(&top, 0, "plaster", &all).expect("a shared part");
        assert!(!has_piece(&runs, [885.0, 115.0, 0.0], [900.0, 100.0, 0.0]));
        assert!(!has_piece(&runs, [900.0, 100.0, 0.0], [885.0, 115.0, 0.0]));
    }

    #[test]
    fn an_l_of_two_materials_keeps_the_line_at_its_mitre() {
        // The same mitred corner, the vertical wall of another material: the mitre stays an outline,
        // since the joint is between materials.
        let across = vec![
            [0.0, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [4.9, 0.1, 0.0],
            [0.0, 0.1, 0.0],
        ];
        let up = vec![
            [4.9, -0.1, 0.0],
            [5.1, -0.1, 0.0],
            [5.1, 3.0, 0.0],
            [4.9, 3.0, 0.0],
        ];
        let all = edges(&[("brick", across.clone()), ("concrete", up.clone())]);
        assert!(open_runs(&across, 0, "brick", &all).is_none());
        assert!(open_runs(&up, 1, "concrete", &all).is_none());
    }

    #[test]
    fn different_materials_keep_their_shared_edge() {
        let all = edges(&[("brick", square(0.0)), ("concrete", square(1.0))]);
        assert!(open_runs(&square(0.0), 0, "brick", &all).is_none());
        assert!(open_runs(&square(1.0), 1, "concrete", &all).is_none());
    }
}
