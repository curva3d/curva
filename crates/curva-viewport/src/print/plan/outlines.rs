//! The outlines of a sheet's regions: the edge index the joints are looked up in, and the cut outlines of
//! each object.

use super::*;
use curva_document::style::CutFill;

// How many edges the point tests looked at, counted by the tests.
#[cfg(test)]
thread_local! {
    pub(super) static EDGES_LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How a sheet's joints are matched. The default, as before, is by each region's material. With the
/// style's where-objects-meet switch on (`by_look`), regions are matched by the look they draw with:
/// their hatch or solid colour after the view's cut fill. So two parts that look alike have no line
/// between them, whatever their material names. A solid object colour is not known on the sheet, so
/// those regions match only by material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointRule {
    /// Whether joints match by look rather than by material.
    pub by_look: bool,
    /// The view's cut fill, which decides the look of regions that have no hatch of their own.
    pub fill: CutFill,
    /// The colour a solid cut fill takes.
    pub fill_colour: [f32; 3],
}

impl Default for JointRule {
    fn default() -> Self {
        Self {
            by_look: false,
            fill: CutFill::Hatch,
            fill_colour: [0.0; 3],
        }
    }
}

impl JointRule {
    /// The key a region's joints are matched by.
    pub(super) fn key(&self, hatch: &HatchDef) -> String {
        if !self.by_look {
            return hatch.material.clone();
        }
        match (self.fill, &hatch.spec) {
            (CutFill::Empty, _) | (CutFill::Hatch, None) => "none".to_owned(),
            (CutFill::ObjectColour, None) => format!("object:{}", hatch.material),
            (CutFill::Solid, None) => format!("solid:{:?}", self.fill_colour),
            (_, Some(HatchSpec::Solid { colour })) => match colour_of(colour) {
                Some(fill) => format!("solid:{fill:?}"),
                None => format!("{:?}", hatch.spec),
            },
            (_, Some(spec)) => format!("{spec:?}"),
        }
    }

    /// What the rule adds to an object's kept result's key: none for the default, so the kept results of
    /// the default are the same as before. Any other rule gives a different one.
    pub(super) fn salt(&self) -> u128 {
        if !self.by_look {
            return 0;
        }
        let [red, green, blue] = self.fill_colour.map(f32::to_bits);
        let fill = match self.fill {
            CutFill::Hatch => 0_u128,
            CutFill::Solid => 1,
            CutFill::ObjectColour => 2,
            CutFill::Empty => 3,
        };
        (1_u128 << 127)
            | (fill << 96)
            | (u128::from(red) << 64)
            | (u128::from(green) << 32)
            | u128::from(blue)
    }
}

/// Every region of the sheet, numbered across the objects, with the edges of its loops: the index
/// the joints are looked up in, and the first region number of each object. An object whose
/// regions are not compared adds none of its edges.
pub(super) fn sheet_index(
    parts: &[Option<Parts>],
    compared: &[bool],
    rule: JointRule,
) -> (Vec<usize>, EdgeIndex) {
    let mut edges: Vec<OutlineEdge> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    let mut next = 0;
    for (part, &compare_it) in parts.iter().zip(compared) {
        offsets.push(next);
        let Some(part) = part else {
            continue;
        };
        if !compare_it {
            next += part.regions.len();
            continue;
        }
        for (index, (region, samples)) in part.regions.iter().zip(&part.samples).enumerate() {
            for points in samples.iter().flatten() {
                for (a, b) in edges_of(points) {
                    edges.push(OutlineEdge {
                        region: next + index,
                        material: rule.key(&region.hatch),
                        a,
                        b,
                    });
                }
            }
        }
        next += part.regions.len();
    }
    (offsets, EdgeIndex::new(edges))
}

/// The outlines of one object's regions with the joints with the sheet's other regions left out:
/// each region's loop, or the runs of it that lie outside the others of its material.
pub(super) fn cut_outlines_of(
    part: &Parts,
    offset: usize,
    sheet_edges: &EdgeIndex,
    rule: JointRule,
) -> Vec<PlanLine> {
    let mut cut_outlines: Vec<PlanLine> = Vec::new();
    for (index, (region, samples)) in part.regions.iter().zip(&part.samples).enumerate() {
        let key = rule.key(&region.hatch);
        let category = region.category.as_str();
        for (outline, points) in region.loops.iter().zip(samples) {
            let searching = std::time::Instant::now();
            let runs = points
                .as_ref()
                .and_then(|points| open_runs(points, offset + index, &key, sheet_edges));
            add(
                "joint search (ms)",
                searching.elapsed().as_secs_f64() * 1000.0,
            );
            match runs {
                None => push_outline(&mut cut_outlines, outline.clone(), category),
                Some(runs) => {
                    for run in runs {
                        if let Ok(curve) = Curve::polyline(run, false) {
                            push_outline(&mut cut_outlines, curve, category);
                        }
                    }
                }
            }
        }
    }
    cut_outlines
}

/// Adds `curve` as a cut outline of a part of `category`. Where the same curve is there already, the
/// heavier of the two categories keeps it, so a wall's edge stays heavy beside a frame, whatever the order.
fn push_outline(outlines: &mut Vec<PlanLine>, curve: Curve, category: &str) {
    let weight = crate::print::paper_weights::cut_weight(category);
    match outlines.iter_mut().find(|line| line.curve == curve) {
        Some(kept) => {
            if weight > crate::print::paper_weights::cut_weight(&kept.category) {
                kept.category = category.to_owned();
            }
        }
        None => outlines.push(PlanLine {
            curve,
            role: PlanRole::Cut,
            category: category.to_owned(),
        }),
    }
}

/// Adds `curve` to `lines` unless it is there already.
pub(super) fn push_line(lines: &mut Vec<Curve>, curve: Curve) {
    if !lines.contains(&curve) {
        lines.push(curve);
    }
}

/// Two edges count as one line when their ends are within this distance, in metres, of it.
pub(super) const COLLINEAR_TOLERANCE: f64 = 1.0e-6;

/// The edges of a closed loop of points, each as its two ends; a zero-length edge is left out.
pub(super) fn edges_of(points: &[Point]) -> Vec<(Point, Point)> {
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
pub(super) struct OutlineEdge {
    pub(super) region: usize,
    pub(super) material: String,
    pub(super) a: Point,
    pub(super) b: Point,
}

/// The side of a grid cell, in model units, that the sheet's outline edges are binned by.
const CELL_SIZE: f64 = 500.0;

fn cell_of(v: f64) -> i64 {
    (v / CELL_SIZE).floor() as i64
}

/// The sheet's outline edges, binned in a grid, so that the edges near a box are found without
/// comparing every edge with every other.
pub(super) struct EdgeIndex {
    edges: Vec<OutlineEdge>,
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
    /// The edges of each region, by region number, so a point is tested against one region's edges.
    by_region: Vec<Vec<usize>>,
    /// Each region's box, from its lowest corner to its highest; `None` for a region with no edges.
    boxes: Vec<Option<([f64; 2], [f64; 2])>>,
}

impl EdgeIndex {
    pub(super) fn new(edges: Vec<OutlineEdge>) -> Self {
        let mut cells: std::collections::HashMap<(i64, i64), Vec<usize>> =
            std::collections::HashMap::new();
        let regions = edges.iter().map(|edge| edge.region + 1).max().unwrap_or(0);
        let mut by_region: Vec<Vec<usize>> = vec![Vec::new(); regions];
        let mut boxes: Vec<Option<([f64; 2], [f64; 2])>> = vec![None; regions];
        for (index, edge) in edges.iter().enumerate() {
            let (x0, x1) = (edge.a[0].min(edge.b[0]), edge.a[0].max(edge.b[0]));
            let (y0, y1) = (edge.a[1].min(edge.b[1]), edge.a[1].max(edge.b[1]));
            by_region[edge.region].push(index);
            boxes[edge.region] = Some(match boxes[edge.region] {
                None => ([x0, y0], [x1, y1]),
                Some((lo, hi)) => (
                    [lo[0].min(x0), lo[1].min(y0)],
                    [hi[0].max(x1), hi[1].max(y1)],
                ),
            });
            for cx in cell_of(x0)..=cell_of(x1) {
                for cy in cell_of(y0)..=cell_of(y1) {
                    cells.entry((cx, cy)).or_default().push(index);
                }
            }
        }
        Self {
            edges,
            cells,
            by_region,
            boxes,
        }
    }

    /// The indices of the edges that share a cell with the box from `lo` to `hi`, each once.
    fn near(&self, lo: [f64; 2], hi: [f64; 2]) -> Vec<usize> {
        let mut found = Vec::new();
        for cx in cell_of(lo[0])..=cell_of(hi[0]) {
            for cy in cell_of(lo[1])..=cell_of(hi[1]) {
                if let Some(list) = self.cells.get(&(cx, cy)) {
                    found.extend(list.iter().copied());
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// How far, in model units, the probe beside an outline's edge reaches to tell which side is inside.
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
fn inside_region(p: Point, region: usize, edges: &EdgeIndex) -> bool {
    // A point below, above or to the right of the region's box has no crossing to its right.
    let Some(Some((lo, hi))) = edges.boxes.get(region) else {
        return false;
    };
    if p[1] < lo[1] || p[1] > hi[1] || p[0] >= hi[0] {
        return false;
    }
    let mut inside = false;
    for &index in &edges.by_region[region] {
        #[cfg(test)]
        EDGES_LOOKED.with(|looked| looked.set(looked.get() + 1));
        let edge = &edges.edges[index];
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
    other_regions: &[usize],
    edges: &EdgeIndex,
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
    other_regions
        .iter()
        .any(|&other| inside_region(outside, other, edges))
}

/// The pieces of the edge `a`-`b` of `region`, in order along it, each as its start and end and
/// whether it lies inside another region of its material. The edge is cut where the other regions'
/// edges cross or end on it, so each piece is wholly inside or wholly outside.
fn split_edge(
    a: Point,
    b: Point,
    region: usize,
    others: &[&OutlineEdge],
    other_regions: &[usize],
    edges: &EdgeIndex,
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
            let inside = inside_another(a, b, mid, region, other_regions, edges);
            (point_at(a, b, w[0]), point_at(a, b, w[1]), inside)
        })
        .collect()
}

/// The runs of a region's outline that lie outside every other region of its material. `None` when
/// no part of the outline lies inside one: it is then drawn whole.
pub(super) fn open_runs(
    points: &[Point],
    region: usize,
    material: &str,
    edges: &EdgeIndex,
) -> Option<Vec<Vec<Point>>> {
    // Only the edges near this outline can meet it, so only those are compared with it.
    let lo = [
        points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
        points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
    ];
    let hi = [
        points
            .iter()
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max),
        points
            .iter()
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max),
    ];
    let others: Vec<&OutlineEdge> = edges
        .near(lo, hi)
        .into_iter()
        .map(|index| &edges.edges[index])
        .filter(|edge| edge.region != region && edge.material == material)
        .collect();
    let mut other_regions: Vec<usize> = others.iter().map(|edge| edge.region).collect();
    other_regions.sort_unstable();
    other_regions.dedup();
    let mut any_inside = false;
    let mut runs: Vec<Vec<Point>> = Vec::new();
    for (a, b) in edges_of(points) {
        for (from, to, inside) in split_edge(a, b, region, &others, &other_regions, edges) {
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

#[cfg(test)]
mod rule_tests {
    use super::*;

    fn hatch(material: &str, spec: Option<HatchSpec>) -> HatchDef {
        HatchDef {
            material: material.to_owned(),
            spec,
        }
    }

    fn solid(hex: &str) -> HatchSpec {
        HatchSpec::Solid {
            colour: hex.to_owned(),
        }
    }

    /// The default rule matches joints by material, as the sheet always has, and its salt adds nothing to
    /// a kept result's key.
    #[test]
    fn by_default_a_joint_matches_the_material_alone() {
        let rule = JointRule::default();
        assert_eq!(rule.key(&hatch("brick", None)), "brick");
        assert_ne!(
            rule.key(&hatch("brick", None)),
            rule.key(&hatch("plaster", None))
        );
        assert_eq!(rule.salt(), 0);
    }

    /// With the switch on, regions with one look share a key whatever their material, and regions with
    /// another look do not.
    #[test]
    fn by_look_joins_materials_that_look_alike_and_splits_those_that_do_not() {
        let rule = JointRule {
            by_look: true,
            ..JointRule::default()
        };
        let red = hatch("brick", Some(solid("#ff0000")));
        assert_eq!(
            rule.key(&red),
            rule.key(&hatch("plaster", Some(solid("#ff0000"))))
        );
        assert_ne!(
            rule.key(&red),
            rule.key(&hatch("brick", Some(solid("#00ff00"))))
        );
        assert_ne!(rule.salt(), 0);
    }

    /// An Empty cut fill gives every region the same look, so their joints all go.
    #[test]
    fn an_empty_cut_fill_gives_every_region_one_look() {
        let rule = JointRule {
            by_look: true,
            fill: CutFill::Empty,
            ..JointRule::default()
        };
        assert_eq!(
            rule.key(&hatch("brick", Some(solid("#ff0000")))),
            rule.key(&hatch("concrete", None))
        );
    }
}
