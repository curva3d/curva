//! Hidden-line removal for Make2D and printed technical views (spec `make2d.md` §2): the lines
//! of bodies and curves seen from a view, each visible or hidden, as clean curves.
//!
//! 1. **Lines to draw**, exact: bodies' edges as the engine holds them (seams left out, edges
//!    between smoothly joined faces only when asked for), the silhouettes of curved faces
//!    (cylinders and spheres worked out exactly and trimmed to their faces by the engine's
//!    point classification; other curved faces from their tessellation), and the chosen
//!    curves, polylines taken apart into their segments for the steps below.
//! 2. **Projection** into the view plane: lines stay lines; in a parallel view every curve is
//!    mapped exactly (its control points); in perspective, curves are followed point by point.
//! 3. **Splitting** where the projected lines cross: lines exactly, other curves by Curva's
//!    crossing search.
//! 4. **Visibility** of each piece at its middle, by solidcore's B-rep ray firing towards the eye
//!    ([`crate::rays`]), faces' trims respected.
//! 5. **Cleaning**: pieces with the same visibility join back into one curve (a line stays one
//!    line), lines seen end-on are dropped, and so are hidden lines lying under visible ones and
//!    lines drawn twice. A polyline is then put back together: a square stays one closed curve,
//!    split only where its visibility changes. A box from above comes out as its four outline
//!    lines.

use crate::rays::{RayBodies, RayScene};
use crate::{Body, Curve, KernelError, Point};

mod flat;
mod overlaps;
mod polylines;
mod silhouettes;
use flat::*;
use overlaps::without_overlaps;
use polylines::joined_again;
use silhouettes::{analytic_silhouettes, mesh_silhouettes, trimmed};

/// Where a view looks from (spec `make2d.md` §1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The eye: for a parallel view, any point behind everything along `forward`.
    pub eye: Point,
    /// The direction it looks, of length 1.
    pub forward: Point,
    /// Its right, of length 1, across `forward`.
    pub right: Point,
    /// Its up, of length 1, across both.
    pub up: Point,
    /// Whether the view is flat, with no perspective.
    pub parallel: bool,
}

/// What kind of line a drawn line is, for Make2D's layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// A curve, or an edge of a surface or solid.
    Curve,
    /// The outline of a curved face against what is behind it.
    Silhouette,
    /// An edge between two faces that join smoothly.
    Tangent,
}

/// What to draw besides edges, curves and silhouettes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Edges between faces that join smoothly (Rhino's Tangent edges).
    pub tangent_edges: bool,
    /// Inputs from this one on (bodies first, then curves) win where their lines lie on
    /// others': a line drawn twice keeps theirs, as clipping-plane cuts keep their own over the
    /// cut edges they lie on. `None` keeps the first drawn.
    pub first_from: Option<usize>,
}

/// A line of the drawing, in the view plane: a curve lying at z = 0, its x right and its y up
/// from the view's centre line, in model units (a perspective view is scaled to the size of the
/// scene at its middle).
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnLine {
    /// The curve in the view plane.
    pub curve: Curve,
    /// Whether it shows, rather than being hidden behind a face.
    pub visible: bool,
    /// What it is.
    pub kind: LineKind,
    /// Which input it comes from: bodies first, then curves, by their order.
    pub source: usize,
}

fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: Point) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: Point) -> Option<Point> {
    let l = length(a);
    (l > 1e-12).then(|| a.map(|c| c / l))
}

fn plus(p: Point, d: Point, by: f64) -> Point {
    std::array::from_fn(|i| p[i] + d[i] * by)
}

impl View {
    /// A point in the view plane (z = 0), or `None` behind a perspective eye. `focus` is the
    /// distance at which a perspective view keeps model size.
    fn project(&self, p: Point, focus: f64) -> Option<Point> {
        let d = sub(p, self.eye);
        let (x, y) = (dot(d, self.right), dot(d, self.up));
        if self.parallel {
            return Some([x, y, 0.0]);
        }
        let depth = dot(d, self.forward);
        (depth > 1e-9).then(|| [x * focus / depth, y * focus / depth, 0.0])
    }

    /// The affine map of a parallel view, rows as `Curve::mapped_affine` takes them.
    fn flattening(&self) -> [[f64; 4]; 4] {
        [
            [self.right[0], self.up[0], 0.0, 0.0],
            [self.right[1], self.up[1], 0.0, 0.0],
            [self.right[2], self.up[2], 0.0, 0.0],
            [
                -dot(self.eye, self.right),
                -dot(self.eye, self.up),
                0.0,
                1.0,
            ],
        ]
    }

    /// The way to the eye from `p`, of length 1, and how far it goes.
    fn way_to_eye(&self, p: Point) -> (Point, f64) {
        if self.parallel {
            return (self.forward.map(|c| -c), f64::INFINITY);
        }
        let d = sub(self.eye, p);
        let l = length(d).max(1e-12);
        (d.map(|c| c / l), l)
    }

    /// The direction from the eye to `p`, of length 1.
    fn sight(&self, p: Point) -> Point {
        if self.parallel {
            self.forward
        } else {
            unit(sub(p, self.eye)).unwrap_or(self.forward)
        }
    }
}

/// A line to draw, exact in the model, with its projection.
struct Source {
    /// The curve in the model.
    model: Curve,
    /// Its projection at z = 0.
    flat: Curve,
    /// Whether it is a straight line.
    straight: bool,
    kind: LineKind,
    source: usize,
    /// For a silhouette taken from the tessellation, the faces it lies near: its points are
    /// moved onto the nearest of their exact surfaces before their visibility is tested.
    near_faces: Vec<usize>,
}

/// How big a scene is, with the tolerances and the perspective scale that follow from that.
struct Scale {
    size: f64,
    tolerance: f64,
    /// Lines shorter than this once projected count as points.
    flat: f64,
    /// The distance at which a perspective view keeps model size.
    focus: f64,
}

impl Scale {
    /// How far a silhouette's ray goes before it may be blocked. Its ray runs tangent to its
    /// surface, which falls away only as the square of the distance: it stops where the gap is
    /// well past the engine's zone, so grazing its own surface is never taken for a hit.
    fn grazing(&self) -> f64 {
        (2.0 * self.size * self.tolerance * 10.0).sqrt() * 4.0
    }
}

/// A line to draw, exact in the model: the curve, its kind, the input it comes from, and for a
/// silhouette taken from the tessellation the faces it outlines.
type ModelLine = (Curve, LineKind, usize, Vec<usize>);

/// The lines of `bodies` and `curves` seen from `view`, visible and hidden, as clean curves in
/// the view plane.
///
/// # Errors
///
/// When a body cannot be read or a curve sampled.
// CUSTOM KERNEL OPERATION: hidden-lines
pub fn hidden_lines(
    bodies: &[Body],
    curves: &[Curve],
    view: &View,
    options: Options,
) -> Result<Vec<DrawnLine>, KernelError> {
    let Some(scene) = scene_box(bodies, curves)? else {
        return Ok(Vec::new());
    };
    let (size, centre) = box_size_and_centre(scene);
    hidden_lines_at(bodies, curves, view, options, &scale_of(size, centre, view))
}

/// As [`hidden_lines`], for the part of a model given in `bodies` and `curves`, with the tolerances
/// of `scene`: the box of the whole model, from [`scene_box`]. Its size rounds up to a power of two,
/// so the tolerances change rarely. The lines of an object and the objects that can hide it are the
/// lines the whole model gives for it (#1453 step 4).
///
/// # Errors
///
/// When a body cannot be read or a curve sampled.
pub fn hidden_lines_in_scene(
    bodies: &[Body],
    curves: &[Curve],
    view: &View,
    options: Options,
    scene: [Point; 2],
) -> Result<Vec<DrawnLine>, KernelError> {
    let (size, centre) = box_size_and_centre(scene);
    let scale = scale_of(next_power_of_two(size), centre, view);
    hidden_lines_at(bodies, curves, view, options, &scale)
}

fn hidden_lines_at(
    bodies: &[Body],
    curves: &[Curve],
    view: &View,
    options: Options,
    scale: &Scale,
) -> Result<Vec<DrawnLine>, KernelError> {
    // 1. The lines to draw, exact in the model.
    // Each body's on every core (#317).
    let per_body = crate::parallel::each_in_parallel(bodies.len(), |index| {
        let body = &bodies[index];
        let mut lines = Vec::new();
        let edges = body.exact_edges()?;
        edge_lines(body, index, &edges, options, &mut lines);
        silhouette_lines(body, index, &edges, view, scale, &mut lines)?;
        Ok(lines)
    })?;
    let mut models: Vec<ModelLine> = per_body.into_iter().flatten().collect();
    for (index, curve) in curves.iter().enumerate() {
        for piece in pieces_of(curve) {
            models.push((piece, LineKind::Curve, bodies.len() + index, Vec::new()));
        }
    }

    // 2. Projected; lines seen end-on are dropped.
    let sources = projected(models, view, scale);

    // 3. Where they cross.
    let cuts = crossing_points(&sources, scale.flat)?;

    // 4. Each piece's visibility; 5. runs of the same visibility joined.
    let drawn = visible_lines(&sources, &cuts, bodies, view, scale)?;
    let drawn = without_overlaps(drawn, options, scale.flat);
    Ok(joined_again(drawn, curves, bodies.len(), scale.flat))
}

/// Steps 4 and 5 for every line, in order: on all the processor's cores, each with a ray scene
/// of its own (the bodies written out once for all of them) and every so many lines (#317).
fn visible_lines(
    sources: &[Source],
    cuts: &[Vec<Point>],
    bodies: &[Body],
    view: &View,
    scale: &Scale,
) -> Result<Vec<DrawnLine>, KernelError> {
    let written = RayBodies::of(bodies)?;
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(sources.len().div_ceil(256))
        .max(1);
    let share = |first: usize| -> Result<Vec<(usize, Vec<DrawnLine>)>, KernelError> {
        let mut scene = RayScene::of(&written)?;
        scene.set_tolerance(scale.tolerance * 10.0);
        let mut out = Vec::new();
        for index in (first..sources.len()).step_by(threads) {
            let source = &sources[index];
            let runs = visibility_runs(source, &cuts[index], bodies, &mut scene, view, scale)?;
            let mut lines = Vec::new();
            drawn_lines(source, runs, &mut lines);
            out.push((index, lines));
        }
        Ok(out)
    };
    let shares: Vec<_> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..threads)
            .map(|first| scope.spawn(move || share(first)))
            .collect();
        running
            .into_iter()
            .map(|r| r.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    let mut by_line: Vec<Vec<DrawnLine>> = vec![Vec::new(); sources.len()];
    for done in shares {
        for (index, lines) in done? {
            by_line[index] = lines;
        }
    }
    Ok(by_line.into_iter().flatten().collect())
}

/// The box that holds all of `bodies` and `curves`, as its low and high corners; `None` when there
/// is nothing in it.
///
/// # Errors
///
/// When a body's bounds or a curve cannot be read.
pub fn scene_box(bodies: &[Body], curves: &[Curve]) -> Result<Option<[Point; 2]>, KernelError> {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    let mut grow = |p: Point| {
        for i in 0..3 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    };
    for body in bodies {
        let (lo, hi) = body.bounds()?;
        grow(lo);
        grow(hi);
    }
    for curve in curves {
        for p in curve.sample()? {
            grow(p);
        }
    }
    if !low[0].is_finite() {
        return Ok(None);
    }
    Ok(Some([low, high]))
}

/// The scale of a scene of `size` centred on `centre`, seen from `view`.
fn scale_of(size: f64, centre: Point, view: &View) -> Scale {
    let tolerance = (size * 1e-7).max(1e-9);
    let focus = dot(sub(centre, view.eye), view.forward).max(1e-9);
    Scale {
        size,
        tolerance,
        flat: tolerance * 10.0,
        focus,
    }
}

/// The size and middle of a scene box.
fn box_size_and_centre(scene: [Point; 2]) -> (f64, Point) {
    let [low, high] = scene;
    let size = length(sub(high, low)).max(1e-9);
    (size, plus(low, sub(high, low), 0.5))
}

/// Sizes round up to a power of two, so that they change rarely: a model that grows a little keeps
/// the same tolerances (#1453 step 4).
fn next_power_of_two(size: f64) -> f64 {
    2f64.powi(size.log2().ceil() as i32)
}

/// The edges of body `index` as lines to draw: seams (the same face on both sides) left out,
/// and edges between faces that join smoothly only when `options` asks for them.
fn edge_lines(
    body: &Body,
    index: usize,
    edges: &[(Curve, Vec<usize>)],
    options: Options,
    models: &mut Vec<ModelLine>,
) {
    for (curve, faces) in edges {
        let kind = match faces[..] {
            // A seam: the same face on both sides.
            [a, b] if a == b => continue,
            [a, b] => {
                let at = middle(curve).unwrap_or_default();
                let smooth = match (body.face_normal_near(a, at), body.face_normal_near(b, at)) {
                    (Ok(na), Ok(nb)) => length(cross(na, nb)) < 1e-6,
                    _ => false,
                };
                if smooth {
                    if !options.tangent_edges {
                        continue;
                    }
                    LineKind::Tangent
                } else {
                    LineKind::Curve
                }
            }
            _ => LineKind::Curve,
        };
        models.push((curve.clone(), kind, index, Vec::new()));
    }
}

/// The silhouettes of body `index` as lines to draw: exact for cylinders and spheres, from the
/// tessellation for other curved faces; planes have none.
fn silhouette_lines(
    body: &Body,
    index: usize,
    edges: &[(Curve, Vec<usize>)],
    view: &View,
    scale: &Scale,
    models: &mut Vec<ModelLine>,
) -> Result<(), KernelError> {
    // The edges silhouettes end on: seams (the same face on both sides) left out.
    let edge_curves: Vec<Curve> = edges
        .iter()
        .filter(|(_, faces)| !matches!(faces[..], [a, b] if a == b))
        .map(|(c, _)| c.clone())
        .collect();
    let mut meshed_faces = Vec::new();
    for (face, surface) in body.face_surfaces()?.iter().enumerate() {
        use crate::record::Surface;
        if matches!(
            surface,
            Surface::Plane { .. } | Surface::PlaneThrough { .. }
        ) {
            continue;
        }
        match analytic_silhouettes(surface, view, scale.size * 2.0) {
            Some(candidates) => {
                for candidate in candidates {
                    for piece in trimmed(&candidate, body, &edge_curves)? {
                        models.push((piece, LineKind::Silhouette, index, Vec::new()));
                    }
                }
            }
            None => meshed_faces.push(face),
        }
    }
    if !meshed_faces.is_empty() {
        let mesh = body.mesh()?;
        for curve in mesh_silhouettes(&mesh, &meshed_faces, view, scale.tolerance) {
            models.push((curve, LineKind::Silhouette, index, meshed_faces.clone()));
        }
    }
    Ok(())
}

/// The lines projected into the view plane; lines seen end-on are dropped.
fn projected(models: Vec<ModelLine>, view: &View, scale: &Scale) -> Vec<Source> {
    models
        .into_iter()
        .filter_map(|(model, kind, source, near_faces)| {
            let flat = flatten(&model, view, scale.focus)?;
            (extent(&flat) > scale.flat).then(|| Source {
                straight: ends(&model).is_some(),
                model,
                flat,
                kind,
                source,
                near_faces,
            })
        })
        .collect()
}

/// Where each projected line crosses the others, as points on it.
fn crossing_points(sources: &[Source], flat: f64) -> Result<Vec<Vec<Point>>, KernelError> {
    let boxes: Vec<([f64; 2], [f64; 2])> = sources.iter().map(|s| bounds2(&s.flat)).collect();
    let overlap = |i: usize, j: usize| {
        let (a, b) = (boxes[i], boxes[j]);
        (0..2).all(|k| a.0[k] <= b.1[k] + flat && b.0[k] <= a.1[k] + flat)
    };
    let grid = Grid::of(&boxes, flat);
    let paths: Vec<std::sync::OnceLock<Vec<Point>>> =
        sources.iter().map(|_| std::sync::OnceLock::new()).collect();
    let paths = Paths { sources, paths };
    let mut cuts: Vec<Vec<Point>> = vec![Vec::new(); sources.len()];
    for i in 0..sources.len() {
        // Only lines sharing a cell can overlap; taken in order, as if every line were tried.
        for j in grid.near(i) {
            if i == j || !overlap(i, j) {
                continue;
            }
            match (ends(&sources[i].flat), ends(&sources[j].flat)) {
                (Some(a), Some(b)) => {
                    if let Some(p) = line_crossing(a, b) {
                        cuts[i].push(p);
                    }
                }
                _ => {
                    // Lines lying on each other do not cross, as for straight lines: a
                    // cylinder's top and bottom circles seen from above (#317).
                    if j > i && !same_path(&paths, i, j, flat) {
                        for p in crate::crossings(&sources[i].flat, &sources[j].flat)? {
                            cuts[i].push(p);
                            cuts[j].push(p);
                        }
                    }
                }
            }
        }
    }
    Ok(cuts)
}

/// The projected lines' sample points, each worked out when first needed.
struct Paths<'a> {
    sources: &'a [Source],
    paths: Vec<std::sync::OnceLock<Vec<Point>>>,
}

impl Paths<'_> {
    fn of(&self, i: usize) -> &[Point] {
        self.paths[i].get_or_init(|| self.sources[i].flat.sample().unwrap_or_default())
    }
}

/// Whether projected lines `i` and `j` lie on each other: each one's sample points are within
/// `flat` of the other's, and they have as many.
fn same_path(paths: &Paths, i: usize, j: usize, flat: f64) -> bool {
    let (a, b) = (paths.of(i), paths.of(j));
    let near = |p: &Point, along: &[Point]| along.iter().any(|q| length(sub(*p, *q)) <= flat);
    !a.is_empty()
        && a.len() == b.len()
        && a.iter().all(|p| near(p, b))
        && b.iter().all(|p| near(p, a))
}

/// The drawing divided into square-ish cells, about as many as there are lines, with the lines
/// whose boxes (grown by `flat`) reach into each cell. Two boxes that overlap share a cell.
struct Grid<'a> {
    boxes: &'a [([f64; 2], [f64; 2])],
    flat: f64,
    low: [f64; 2],
    size: [f64; 2],
    side: usize,
    cells: Vec<Vec<usize>>,
}

impl<'a> Grid<'a> {
    fn of(boxes: &'a [([f64; 2], [f64; 2])], flat: f64) -> Self {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for (a, b) in boxes {
            for k in 0..2 {
                low[k] = low[k].min(a[k] - flat);
                high[k] = high[k].max(b[k] + flat);
            }
        }
        let side = ((boxes.len() as f64).sqrt().ceil() as usize).clamp(1, 1024);
        let size = [0, 1].map(|k| ((high[k] - low[k]) / side as f64).max(flat).max(1e-12));
        let mut grid = Self {
            boxes,
            flat,
            low,
            size,
            side,
            cells: vec![Vec::new(); side * side],
        };
        for i in 0..boxes.len() {
            for cell in grid.cells_of(i) {
                grid.cells[cell].push(i);
            }
        }
        grid
    }

    /// The cells line `i`'s grown box reaches into.
    fn cells_of(&self, i: usize) -> Vec<usize> {
        let (a, b) = self.boxes[i];
        let at = |v: f64, k: usize| {
            let n = ((v - self.low[k]) / self.size[k]).floor();
            (n.max(0.0) as usize).min(self.side - 1)
        };
        let (x0, x1) = (at(a[0] - self.flat, 0), at(b[0] + self.flat, 0));
        let (y0, y1) = (at(a[1] - self.flat, 1), at(b[1] + self.flat, 1));
        (y0..=y1)
            .flat_map(|y| (x0..=x1).map(move |x| y * self.side + x))
            .collect()
    }

    /// The lines sharing a cell with line `i`, itself included, in order.
    fn near(&self, i: usize) -> Vec<usize> {
        let mut near: Vec<usize> = self
            .cells_of(i)
            .into_iter()
            .flat_map(|cell| self.cells[cell].iter().copied())
            .collect();
        near.sort_unstable();
        near.dedup();
        near
    }
}

/// The line `source` cut where others cross it, its pieces in runs of the same visibility. A
/// closed curve's last run carries on into its first.
fn visibility_runs(
    source: &Source,
    cuts: &[Point],
    bodies: &[Body],
    scene: &mut RayScene,
    view: &View,
    scale: &Scale,
) -> Result<Vec<(bool, Vec<Curve>)>, KernelError> {
    let pieces = if cuts.is_empty() {
        vec![source.flat.clone()]
    } else {
        source.flat.cut_at(cuts)?
    };
    let mut runs: Vec<(bool, Vec<Curve>)> = Vec::new();
    for piece in pieces {
        if extent(&piece) <= scale.flat {
            continue;
        }
        let visible = piece_visible(source, &piece, bodies, scene, view, scale);
        match runs.last_mut() {
            Some((v, run)) if *v == visible => run.push(piece),
            _ => runs.push((visible, vec![piece])),
        }
    }
    let closed = source.flat.is_closed().unwrap_or(false);
    if closed && runs.len() > 1 && runs[0].0 == runs[runs.len() - 1].0 {
        let (_, last) = runs.pop().unwrap_or_default();
        runs[0].1.splice(0..0, last);
    }
    Ok(runs)
}

/// Whether a piece of the line `source` is seen: nothing blocks the way from the model point
/// under its middle to the eye.
fn piece_visible(
    source: &Source,
    piece: &Curve,
    bodies: &[Body],
    scene: &mut RayScene,
    view: &View,
    scale: &Scale,
) -> bool {
    match middle(piece).and_then(|m| model_point(&source.model, m, view, scale.focus)) {
        Some(at) => {
            let at = off_tessellation(source, at, bodies, scale.tolerance);
            let (way, far) = view.way_to_eye(at);
            let short = if source.kind == LineKind::Silhouette {
                scale.grazing()
            } else {
                0.0
            };
            let b = scene.blocked_short(at, way, far, short);
            !b
        }
        None => true,
    }
}

/// A point of the line `source` ready for its visibility test. A tessellation's silhouette lies
/// a little off the true one, inside the surface: its point is moved onto the exact surface,
/// then off it along the surface's normal by a few times that error, so the surface it outlines
/// is not taken for what hides it.
fn off_tessellation(source: &Source, at: Point, bodies: &[Body], tolerance: f64) -> Point {
    if source.near_faces.is_empty() {
        return at;
    }
    let body = &bodies[source.source];
    let nearest = source
        .near_faces
        .iter()
        .filter_map(|face| body.face_closest_point(*face, at).ok().map(|p| (*face, p)))
        .min_by(|a, b| length(sub(a.1, at)).total_cmp(&length(sub(b.1, at))));
    match nearest {
        Some((face, on)) => {
            let error = length(sub(on, at)).max(tolerance * 10.0);
            match body.face_normal_near(face, on) {
                Ok(normal) => plus(on, normal, error * 4.0),
                Err(_) => on,
            }
        }
        None => at,
    }
}

/// The runs of the line `source` as drawn lines: the whole line when it is all one run, a
/// straight line from end to end of each run, or each run's pieces joined.
fn drawn_lines(source: &Source, runs: Vec<(bool, Vec<Curve>)>, drawn: &mut Vec<DrawnLine>) {
    let whole = runs.len() == 1;
    for (visible, run) in runs {
        let curves: Vec<Curve> = if whole {
            vec![source.flat.clone()]
        } else if source.straight {
            match (run.first().and_then(ends), run.last().and_then(ends)) {
                (Some((a, _)), Some((_, b))) => Curve::line(a, b).into_iter().collect(),
                _ => run,
            }
        } else {
            crate::join_all(&run).unwrap_or(run)
        };
        for curve in curves {
            drawn.push(DrawnLine {
                curve,
                visible,
                kind: source.kind,
                source: source.source,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top() -> View {
        View {
            eye: [0.0, 0.0, 1000.0],
            forward: [0.0, 0.0, -1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            parallel: true,
        }
    }

    /// The lines of `source` as (count, visible length, hidden length).
    fn totals_of(lines: &[DrawnLine], source: usize) -> (usize, f64, f64) {
        let (mut count, mut shown, mut hidden) = (0, 0.0, 0.0);
        for line in lines.iter().filter(|l| l.source == source) {
            count += 1;
            let length = line.curve.length().unwrap();
            if line.visible {
                shown += length;
            } else {
                hidden += length;
            }
        }
        (count, shown, hidden)
    }

    /// #1453 step 4: an object's lines, given with the objects that can hide it and the whole
    /// model's box, are the lines the whole model gives for it.
    #[test]
    fn a_part_with_the_whole_models_box_gives_the_same_lines_for_an_object() {
        let side = View {
            eye: [0.0, -1000.0, 0.0],
            forward: [0.0, 1.0, 0.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            parallel: true,
        };
        let cylinder = Body::extruded(
            &[Curve::circle([0.0; 3], 5.0).unwrap()],
            [0.0, 0.0, 1.0],
            20.0,
            true,
        )
        .unwrap();
        // A solid wall in front of the cylinder, from the eye at -y: it covers the cylinder's left
        // half and its lower part (z up to 12), so part of each silhouette is hidden and part shown.
        let wall = Body::cuboid([-20.0, -20.0, -5.0], [20.0, 2.0, 17.0]).unwrap();
        // Far away: it changes the model's box, not what hides the cylinder.
        let far = Body::extruded(
            &[Curve::circle([500.0, 0.0, 0.0], 5.0).unwrap()],
            [0.0, 0.0, 1.0],
            20.0,
            true,
        )
        .unwrap();
        let whole = [cylinder.clone(), wall.clone(), far];
        let scene = scene_box(&whole, &[]).unwrap().unwrap();
        let all = hidden_lines_in_scene(&whole, &[], &side, Options::default(), scene).unwrap();
        let part = hidden_lines_in_scene(
            &[cylinder.clone(), wall.clone()],
            &[],
            &side,
            Options::default(),
            scene,
        )
        .unwrap();
        // Plain hidden lines on the same bodies, with the scale of their own box.
        let plain = hidden_lines(&whole, &[], &side, Options::default()).unwrap();
        let (n_all, shown_all, hidden_all) = totals_of(&all, 0);
        let (n_part, shown_part, hidden_part) = totals_of(&part, 0);
        let (_, shown_plain, hidden_plain) = totals_of(&plain, 0);
        assert!(
            shown_all > 0.0 && hidden_all > 0.0,
            "the wall should hide part of the cylinder and leave part shown: {all:?}"
        );
        assert!(
            hidden_plain > 0.0,
            "plain hidden_lines does not hide it either: {plain:?}"
        );
        assert_eq!(n_all, n_part);
        assert!(
            (shown_all - shown_part).abs() < 1e-6 && (hidden_all - hidden_part).abs() < 1e-6,
            "{all:?} vs {part:?}"
        );
        assert!(
            (shown_all - shown_plain).abs() < 1e-3 && (hidden_all - hidden_plain).abs() < 1e-3,
            "the scale changed the lines: {all:?} vs {plain:?}"
        );
    }

    fn total(lines: &[DrawnLine], visible: bool) -> f64 {
        lines
            .iter()
            .filter(|l| l.visible == visible)
            .map(|l| l.curve.length().unwrap())
            .sum()
    }

    fn count(lines: &[DrawnLine], visible: bool) -> usize {
        lines.iter().filter(|l| l.visible == visible).count()
    }

    #[test]
    fn a_square_stays_one_closed_curve() {
        let square = Curve::polyline(
            vec![
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
            ],
            true,
        )
        .unwrap();
        // A line across it splits nothing: the square is still one curve.
        let across = Curve::line([5.0, -3.0, 0.0], [5.0, 3.0, 0.0]).unwrap();
        let lines = hidden_lines(&[], &[square, across], &top(), Options::default()).unwrap();
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| l.visible));
        let of_square: Vec<&DrawnLine> = lines.iter().filter(|l| l.source == 0).collect();
        assert_eq!(of_square.len(), 1);
        assert!(matches!(
            &of_square[0].curve,
            Curve::Polyline { points, closed: true } if points.len() == 4
        ));
        assert!((of_square[0].curve.length().unwrap() - 40.0).abs() < 1e-9);
    }

    #[test]
    fn a_polyline_is_split_only_where_its_visibility_changes() {
        // An L whose first side passes under a box from x 4 to 6.
        let corner =
            Curve::polyline(vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]], false).unwrap();
        let over = Body::cuboid([4.0, -2.0, 5.0], [2.0, 4.0, 1.0]).unwrap();
        let lines = hidden_lines(&[over], &[corner], &top(), Options::default()).unwrap();
        let of_line: Vec<DrawnLine> = lines.into_iter().filter(|l| l.source == 1).collect();
        assert_eq!(count(&of_line, true), 2);
        assert_eq!(count(&of_line, false), 1);
        assert!((total(&of_line, true) - 18.0).abs() < 1e-9);
        assert!((total(&of_line, false) - 2.0).abs() < 1e-9);
        // The visible part past the box keeps its corner, in one curve.
        assert!(of_line.iter().any(|l| l.visible
            && matches!(&l.curve, Curve::Polyline { points, closed: false } if points.len() == 3)));
    }

    #[test]
    fn circles_lying_on_each_other_do_not_cut_each_other() {
        // A cylinder's top and bottom circles seen from above (#317); a third crosses both.
        let circle = |x: f64, z: f64| Curve::circle([x, 0.0, z], 5.0).unwrap();
        let curves = [circle(0.0, 0.0), circle(0.0, 12.0), circle(6.0, 0.0)];
        let scene = scene_box(&[], &curves).unwrap().unwrap();
        let (size, centre) = box_size_and_centre(scene);
        let scale = scale_of(size, centre, &top());
        let models = curves
            .iter()
            .map(|c| (c.clone(), LineKind::Curve, 0, Vec::new()))
            .collect();
        let sources = projected(models, &top(), &scale);
        let cuts = crossing_points(&sources, scale.flat).unwrap();
        assert_eq!(cuts.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 4]);
    }

    #[test]
    fn a_box_from_above_is_its_four_outline_lines() {
        let cube = Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap();
        let lines = hidden_lines(&[cube], &[], &top(), Options::default()).unwrap();
        assert_eq!(count(&lines, true), 4, "{lines:?}");
        assert_eq!(count(&lines, false), 0, "the bottom lies under the top");
        assert!(lines.iter().all(|l| matches!(l.curve, Curve::Line { .. })));
        assert!((total(&lines, true) - 40.0).abs() < 1e-9);
    }

    #[test]
    fn a_box_at_an_angle_has_nine_visible_and_three_hidden_edges() {
        let d = unit([-1.0, 1.2, -0.8]).unwrap();
        let right = unit(cross(d, [0.0, 0.0, 1.0])).unwrap();
        let view = View {
            eye: plus([5.0, 5.0, 5.0], d, -1000.0),
            forward: d,
            right,
            up: cross(right, d),
            parallel: true,
        };
        let cube = Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap();
        let lines = hidden_lines(&[cube], &[], &view, Options::default()).unwrap();
        assert_eq!(count(&lines, true), 9, "{lines:?}");
        assert_eq!(count(&lines, false), 3);
        assert!(lines.iter().all(|l| matches!(l.curve, Curve::Line { .. })));
    }

    #[test]
    fn a_line_under_a_box_is_hidden_only_where_covered() {
        let cube = Body::cuboid([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]).unwrap();
        let under = Curve::line([-10.0, 5.0, -1.0], [20.0, 5.0, -1.0]).unwrap();
        let lines = hidden_lines(&[cube], &[under], &top(), Options::default()).unwrap();
        let of_line: Vec<DrawnLine> = lines.into_iter().filter(|l| l.source == 1).collect();
        assert_eq!(of_line.len(), 3, "visible, hidden, visible");
        assert!((total(&of_line, false) - 10.0).abs() < 1e-6);
        assert!((total(&of_line, true) - 20.0).abs() < 1e-6);
    }

    #[test]
    fn a_cylinder_from_the_side_has_two_straight_exact_silhouettes() {
        let side = View {
            eye: [0.0, -1000.0, 0.0],
            forward: [0.0, 1.0, 0.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            parallel: true,
        };
        let circle = Curve::circle([0.0; 3], 5.0).unwrap();
        let cylinder = Body::extruded(&[circle], [0.0, 0.0, 1.0], 20.0, true).unwrap();
        let lines = hidden_lines(&[cylinder], &[], &side, Options::default()).unwrap();
        let outlines: Vec<&DrawnLine> = lines
            .iter()
            .filter(|l| l.kind == LineKind::Silhouette && l.visible)
            .collect();
        assert_eq!(outlines.len(), 2, "{lines:?}");
        for line in outlines {
            let (a, b) = ends(&line.curve).expect("a straight line");
            assert!((a[0].abs() - 5.0).abs() < 1e-6 && (b[0].abs() - 5.0).abs() < 1e-6);
            assert!(
                (line.curve.length().unwrap() - 20.0).abs() < 1e-3,
                "{:?}",
                line.curve
            );
        }
    }

    #[test]
    fn a_box_partly_behind_another_is_hidden_where_covered() {
        let front = Body::cuboid([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]).unwrap();
        let back = Body::cuboid([5.0, 5.0, -20.0], [10.0, 10.0, 10.0]).unwrap();
        let lines = hidden_lines(&[front, back], &[], &top(), Options::default()).unwrap();
        // The front box's square; the back box's square, its corner under the front one
        // hidden: two hidden pieces, of 5 each.
        assert_eq!(count(&lines, false), 2, "{lines:?}");
        assert!((total(&lines, false) - 10.0).abs() < 1e-6);
        assert!((total(&lines, true) - (40.0 + 30.0)).abs() < 1e-6);
    }

    #[test]
    fn a_box_in_perspective_is_clean_lines() {
        let eye = [40.0, -50.0, 35.0];
        let forward = unit(sub([5.0, 5.0, 5.0], eye)).unwrap();
        let right = unit(cross(forward, [0.0, 0.0, 1.0])).unwrap();
        let view = View {
            eye,
            forward,
            right,
            up: cross(right, forward),
            parallel: false,
        };
        let cube = Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap();
        let lines = hidden_lines(&[cube], &[], &view, Options::default()).unwrap();
        assert_eq!(count(&lines, true), 9, "{lines:?}");
        assert_eq!(count(&lines, false), 3);
        assert!(lines.iter().all(|l| matches!(l.curve, Curve::Line { .. })));
    }

    #[test]
    fn a_sphere_from_above_is_a_round_outline() {
        let half = Curve::arc(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, -5.0],
            [0.0, 0.0, 5.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
        );
        let Ok(half) = half else {
            return;
        };
        let sphere = Body::revolved(
            &[half],
            [0.0; 3],
            [0.0, 0.0, 1.0],
            std::f64::consts::TAU,
            true,
        )
        .unwrap();
        let lines = hidden_lines(&[sphere], &[], &top(), Options::default()).unwrap();
        let outline: Vec<&DrawnLine> = lines
            .iter()
            .filter(|l| l.kind == LineKind::Silhouette && l.visible)
            .collect();
        assert!(!outline.is_empty(), "{lines:?}");
        for line in outline {
            for p in line.curve.sample().unwrap() {
                assert!((p[0].hypot(p[1]) - 5.0).abs() < 0.05, "{p:?}");
            }
        }
    }

    #[test]
    #[ignore = "quarantined: flaky timing in full runs, #865 (docs/quarantine.md)"]
    fn many_boxes_are_drawn_quickly() {
        let boxes: Vec<Body> = (0..5)
            .flat_map(|i| (0..5).map(move |j| (i, j)))
            .map(|(i, j)| {
                Body::cuboid(
                    [f64::from(i) * 15.0, f64::from(j) * 15.0, 0.0],
                    [10.0, 10.0, 10.0],
                )
                .unwrap()
            })
            .collect();
        let d = unit([-1.0, 1.2, -0.8]).unwrap();
        let right = unit(cross(d, [0.0, 0.0, 1.0])).unwrap();
        let view = View {
            eye: plus([30.0, 30.0, 5.0], d, -1000.0),
            forward: d,
            right,
            up: cross(right, d),
            parallel: true,
        };
        let started = std::time::Instant::now();
        let lines = hidden_lines(&boxes, &[], &view, Options::default()).unwrap();
        let took = started.elapsed();
        assert!(count(&lines, true) >= 25 * 6, "{}", count(&lines, true));
        // A debug build; release is several times faster.
        assert!(took.as_secs_f64() < 20.0, "{took:?}");
        eprintln!("25 boxes in {took:?}, {} lines", lines.len());
    }

    #[test]
    fn a_sphere_in_perspective_has_its_outline() {
        let half = Curve::arc(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, -10.0],
            [0.0, 0.0, 10.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
        )
        .unwrap();
        let sphere = Body::revolved(
            &[half],
            [0.0; 3],
            [0.0, 0.0, 1.0],
            std::f64::consts::TAU,
            true,
        )
        .unwrap();
        eprintln!(
            "surfaces: {:?}",
            sphere
                .face_surfaces()
                .unwrap()
                .iter()
                .map(std::mem::discriminant)
                .collect::<Vec<_>>()
        );
        let eye = [100.0, -120.0, 80.0];
        let forward = unit(sub([0.0; 3], eye)).unwrap();
        let right = unit(cross(forward, [0.0, 0.0, 1.0])).unwrap();
        let view = View {
            eye,
            forward,
            right,
            up: cross(right, forward),
            parallel: false,
        };
        let lines = hidden_lines(&[sphere], &[], &view, Options::default()).unwrap();
        assert!(
            lines
                .iter()
                .any(|l| l.kind == LineKind::Silhouette && l.visible)
        );
    }
}
