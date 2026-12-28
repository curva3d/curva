//! Splits closed flat curves into the regions they bound, and joins the outlines of the regions that
//! are picked. Shared by `CurveBoolean` and by the slab commands that add or subtract an area.

use curva_kernel::{Curve, Point, crossings, dot, join_all, sub};

/// Why no region outline could be made.
#[derive(Debug)]
pub enum RegionError {
    /// No pick lies inside any of the curves.
    Outside,
    /// The boundary pieces could not be joined back into outlines.
    Join,
}

/// A point in the plane's own coordinates.
fn flat(p: Point, origin: Point, x: Point, y: Point) -> [f64; 2] {
    let d = sub(p, origin);
    [dot(d, x), dot(d, y)]
}

/// Even-odd test of a plane point against a ring.
pub fn inside_ring(p: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let mut crossed = false;
    for (index, a) in ring.iter().enumerate() {
        let b = ring[(index + 1) % ring.len()];
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                crossed = !crossed;
            }
        }
    }
    crossed
}

/// Every curve cut where the others cross it, as the pieces the regions are made of.
fn cut_pieces(curves: &[Curve]) -> Vec<Curve> {
    let mut pieces = Vec::new();
    for (i, curve) in curves.iter().enumerate() {
        let mut cuts = Vec::new();
        for (j, other) in curves.iter().enumerate() {
            if i != j {
                cuts.extend(crossings(curve, other).unwrap_or_default());
            }
        }
        pieces.extend(curve.cut_at(&cuts).unwrap_or_else(|_| vec![curve.clone()]));
    }
    pieces
}

/// How far a piece's middle is nudged to either side to test which side is held: a millionth of
/// the drawing's extent.
fn nudge_of(rings: &[Vec<[f64; 2]>]) -> f64 {
    let size = rings
        .iter()
        .flatten()
        .fold(0.0_f64, |m, p| m.max(p[0].abs()).max(p[1].abs()))
        .max(1.0);
    size * 1e-5
}

/// The straight segments of `pieces` whose two sides differ in whether `held` holds them: the
/// boundary of the region. Each segment is tested on its own, so a piece that runs along the
/// inside of a region for part of its length keeps only the part that is its edge.
fn boundary_edges(
    pieces: &[Curve],
    held: &dyn Fn([f64; 2]) -> bool,
    nudge: f64,
    (origin, x, y): (Point, Point, Point),
) -> Vec<Curve> {
    let is_boundary = |a: Point, b: Point| {
        let m = [
            (a[0] + b[0]) / 2.0,
            (a[1] + b[1]) / 2.0,
            (a[2] + b[2]) / 2.0,
        ];
        let along = flat(sub(b, a), [0.0; 3], x, y);
        let n = (along[0].hypot(along[1])).max(1e-12);
        let side = [-along[1] / n * nudge, along[0] / n * nudge];
        let at = flat(m, origin, x, y);
        held([at[0] + side[0], at[1] + side[1]]) != held([at[0] - side[0], at[1] - side[1]])
    };
    let mut edges = Vec::new();
    for piece in pieces {
        let Ok(points) = piece.sample() else {
            continue;
        };
        let flags: Vec<bool> = points.windows(2).map(|w| is_boundary(w[0], w[1])).collect();
        // A piece on the boundary all along stays whole, so an arc stays an arc.
        if !flags.is_empty() && flags.iter().all(|f| *f) {
            edges.push(piece.clone());
            continue;
        }
        for (w, flag) in points.windows(2).zip(&flags) {
            if *flag && let Ok(segment) = Curve::line(w[0], w[1]) {
                edges.push(segment);
            }
        }
    }
    edges
}

/// The outlines of the union of the flat closed `curves`: the loops around every place a curve
/// is inside, holes included. `picks` only check that something is there: the union takes every
/// curve, so a pick inside one curve's overlap with another is not missed.
///
/// # Errors
///
/// `Outside` when no pick is inside any curve, `Join` when the boundary does not close.
pub fn union_loops(
    curves: &[Curve],
    picks: &[Point],
    [x, y]: [Point; 2],
) -> Result<Vec<Curve>, RegionError> {
    let Some(&origin) = picks.first() else {
        return Ok(Vec::new());
    };
    let rings: Vec<Vec<[f64; 2]>> = curves
        .iter()
        .map(|c| {
            c.sample()
                .map(|points| points.iter().map(|p| flat(*p, origin, x, y)).collect())
                .unwrap_or_default()
        })
        .collect();
    let inside_any = |p: [f64; 2]| rings.iter().any(|r| inside_ring(p, r));
    if !picks.iter().any(|p| inside_any(flat(*p, origin, x, y))) {
        return Err(RegionError::Outside);
    }
    let pieces = cut_pieces(curves);
    let edges = boundary_edges(&pieces, &inside_any, nudge_of(&rings), (origin, x, y));
    join_all(&split_edges(&dedupe(edges))).map_err(|_| RegionError::Join)
}

/// Each piece once. Two walls that overlap share their outer faces, so the same piece comes twice,
/// a hair apart; kept twice, the joins would not close.
fn dedupe(edges: Vec<Curve>) -> Vec<Curve> {
    let mut seen = std::collections::HashSet::new();
    edges
        .into_iter()
        .filter(|e| match e.sample() {
            // Only a straight segment is a copy of another by its ends. A longer piece's first and
            // last points do not tell it apart from a segment, so it is always kept.
            Ok(pts) if pts.len() == 2 => {
                let (ka, kb) = (key(pts[0]), key(pts[1]));
                seen.insert(if ka <= kb { (ka, kb) } else { (kb, ka) })
            }
            _ => true,
        })
        .collect()
}

/// The outline of the face of the flat closed `curves` that holds `pick`: its outer outline, and
/// the holes in it. The face is the set of points inside exactly the curves `pick` is inside, so
/// a curve that the others do not reach splits nothing.
///
/// # Errors
///
/// `Outside` when `pick` is inside no curve; `Join` when the boundary does not close.
pub fn region_of(
    curves: &[Curve],
    pick: Point,
    [x, y]: [Point; 2],
) -> Result<Vec<Curve>, RegionError> {
    let rings: Vec<Vec<[f64; 2]>> = curves
        .iter()
        .map(|c| {
            c.sample()
                .map(|points| points.iter().map(|p| flat(*p, pick, x, y)).collect())
                .unwrap_or_default()
        })
        .collect();
    let signature =
        |p: [f64; 2]| -> Vec<bool> { rings.iter().map(|r| inside_ring(p, r)).collect() };
    let at = [0.0, 0.0];
    let wanted = signature(at);
    if !wanted.iter().any(|inside| *inside) {
        return Err(RegionError::Outside);
    }
    let held = |p: [f64; 2]| signature(p) == wanted;
    let edges = boundary_edges(&cut_pieces(curves), &held, nudge_of(&rings), (pick, x, y));
    // Two curves that touch share an edge, which comes twice: compared segment by segment, the
    // copies are found, where a whole piece that holds one would hide it.
    let segments: Vec<Curve> = edges
        .iter()
        .filter_map(|e| e.sample().ok())
        .flat_map(|pts| {
            pts.windows(2)
                .filter_map(|w| Curve::line(w[0], w[1]).ok())
                .collect::<Vec<_>>()
        })
        .collect();
    let joined = join_all(&split_edges(&dedupe(segments))).map_err(|_| RegionError::Join)?;
    Ok(keep_around(joined, at, (pick, x, y)))
}

/// The outline that holds the flat point `at`, with the holes in it: of the outlines that hold
/// `at`, the smallest, and the outlines whose smallest enclosing outline is that one.
fn keep_around(
    joined: Vec<Curve>,
    at: [f64; 2],
    (origin, x, y): (Point, Point, Point),
) -> Vec<Curve> {
    let rings: Vec<Vec<[f64; 2]>> = joined
        .iter()
        .map(|c| {
            c.sample()
                .unwrap_or_default()
                .iter()
                .map(|p| flat(*p, origin, x, y))
                .collect()
        })
        .collect();
    let area = |ring: &[[f64; 2]]| {
        let (lo, hi) = ring
            .iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1])],
                    [hi[0].max(p[0]), hi[1].max(p[1])],
                )
            });
        (hi[0] - lo[0]) * (hi[1] - lo[1])
    };
    // The smallest outline holding `point`, other than `skip`.
    let smallest_around = |point: [f64; 2], skip: usize| {
        (0..rings.len())
            .filter(|&j| j != skip && !rings[j].is_empty() && inside_ring(point, &rings[j]))
            .min_by(|&a, &b| area(&rings[a]).total_cmp(&area(&rings[b])))
    };
    let Some(outer) = smallest_around(at, usize::MAX) else {
        return Vec::new();
    };
    joined
        .into_iter()
        .enumerate()
        .filter(|&(i, _)| {
            i == outer || (!rings[i].is_empty() && smallest_around(rings[i][0], i) == Some(outer))
        })
        .map(|(_, c)| c)
        .collect()
}

/// Two points closer than this are the same point, in the drawing's units.
const SAME_POINT: f64 = 1e-6;

fn distance(p: Point, q: Point) -> f64 {
    sub(p, q).iter().map(|c| c * c).sum::<f64>().sqrt()
}

/// A point's place to the millionth, so that two points a hair apart are one key.
type Key = (i64, i64);

fn key(p: Point) -> Key {
    ((p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64)
}

/// Where `v` lies on the straight segment `a` to `b`, as a fraction along it, when it is on the
/// segment strictly between its ends.
fn on_segment(v: Point, a: Point, b: Point) -> Option<f64> {
    let d = sub(b, a);
    let len2: f64 = d.iter().map(|c| c * c).sum();
    if len2 <= 0.0 {
        return None;
    }
    let t = dot(sub(v, a), d) / len2;
    if t <= SAME_POINT || t >= 1.0 - SAME_POINT {
        return None;
    }
    let on = [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t];
    (distance(on, v) <= SAME_POINT).then_some(t)
}

/// The boundary pieces cut at every vertex that lies on them, each straight piece kept once. Two
/// walls that overlap share part of an outline: where one piece ends on the other's middle, the
/// join needs a vertex there, or the loop would not close. A piece no vertex lies on stays whole.
fn split_edges(edges: &[Curve]) -> Vec<Curve> {
    let mut runs: Vec<(&Curve, Vec<Point>)> = Vec::new();
    for edge in edges {
        if let Ok(run) = edge.sample()
            && run.len() >= 2
        {
            runs.push((edge, run));
        }
    }
    // The vertices: where a piece ends. Pieces are cut at crossings already, so these are the
    // places where one piece meets another.
    let ends: Vec<Point> = runs
        .iter()
        .flat_map(|(_, run)| [run[0], run[run.len() - 1]])
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (edge, run) in &runs {
        let (first, last) = (run[0], run[run.len() - 1]);
        let inner: Vec<Point> = ends
            .iter()
            .copied()
            .filter(|v| distance(*v, first) > SAME_POINT && distance(*v, last) > SAME_POINT)
            .collect();
        // A piece is cut where another's end lies on its middle, or on one of its corners.
        let corners = &run[1..run.len() - 1];
        let cut = run
            .windows(2)
            .any(|w| inner.iter().any(|v| on_segment(*v, w[0], w[1]).is_some()))
            || corners
                .iter()
                .any(|c| inner.iter().any(|v| distance(*v, *c) <= SAME_POINT));
        if !cut {
            let (kf, kl) = (key(first), key(last));
            if seen.insert(if kf <= kl { (kf, kl) } else { (kl, kf) }) {
                out.push((*edge).clone());
            }
            continue;
        }
        for w in run.windows(2) {
            cut_segment(w[0], w[1], &inner, &mut seen, &mut out);
        }
    }
    out
}

/// The straight pieces of the segment `a` to `b`, cut at the vertices on it, each kept once.
fn cut_segment(
    a: Point,
    b: Point,
    inner: &[Point],
    seen: &mut std::collections::HashSet<(Key, Key)>,
    out: &mut Vec<Curve>,
) {
    let mut cuts: Vec<(f64, Point)> = vec![(0.0, a), (1.0, b)];
    for v in inner {
        if let Some(t) = on_segment(*v, a, b) {
            cuts.push((t, *v));
        }
    }
    cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
    for pair in cuts.windows(2) {
        let (p, q) = (pair[0].1, pair[1].1);
        if distance(p, q) <= SAME_POINT {
            continue;
        }
        let (kp, kq) = (key(p), key(q));
        let k = if kp <= kq { (kp, kq) } else { (kq, kp) };
        if seen.insert(k)
            && let Ok(piece) = Curve::line(p, q)
        {
            out.push(piece);
        }
    }
}
