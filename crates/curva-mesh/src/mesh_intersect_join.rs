//! Joining what `MeshIntersect` finds (`mesh_intersect.rs`): points nearer each other than the
//! tolerance taken as one, pieces cut where a point lies on them, and pieces joined into polylines
//! that start and run in a set order.

use crate::Point;
use crate::mesh::index;
use crate::mesh_intersect::lesser;
use curva_kernel::{dot, gap, sub};
use std::cmp::Ordering;
use std::collections::HashMap;

/// Points nearer each other than a distance, taken as one, each with a number.
pub(crate) struct Points {
    /// Each point, by its number.
    pub(crate) at: Vec<Point>,
    /// The distance within which points are one.
    pub(crate) near: f64,
    /// The numbers of the points in each cube of side `near`.
    cubes: HashMap<[i64; 3], Vec<u32>>,
}

impl Points {
    /// No points yet, joining those within `near`.
    pub(crate) fn new(near: f64) -> Self {
        Self {
            at: Vec::new(),
            near,
            cubes: HashMap::new(),
        }
    }

    /// The number of the point at `p`: one already there within the distance, or a new one.
    pub(crate) fn id(&mut self, p: Point) -> u32 {
        let cube = cube_of(p, self.near);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let around = [cube[0] + dx, cube[1] + dy, cube[2] + dz];
                    let ids = self.cubes.get(&around).map_or(&[][..], Vec::as_slice);
                    if let Some(&id) = ids
                        .iter()
                        .find(|&&id| gap(self.at[id as usize], p) <= self.near)
                    {
                        return id;
                    }
                }
            }
        }
        let id = index(self.at.len());
        self.at.push(p);
        self.cubes.entry(cube).or_default().push(id);
        id
    }
}

/// The cube of side `size` that `p` lies in.
fn cube_of(p: Point, size: f64) -> [i64; 3] {
    p.map(|c| (c / size).floor() as i64)
}

/// Each piece cut where a point lies on it between its ends, each part with the number of the
/// piece it came from, in order along the piece. Cubes about as long as the pieces find the
/// points near each piece.
pub(crate) fn split_at_points(pieces: &[[u32; 2]], points: &Points) -> Vec<(usize, [u32; 2])> {
    let length = |&[a, b]: &[u32; 2]| gap(points.at[a as usize], points.at[b as usize]);
    let total: f64 = pieces.iter().map(length).sum();
    let size = (total / pieces.len().max(1) as f64).max(points.near * 4.0);
    let mut cubes: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    for (id, &p) in points.at.iter().enumerate() {
        cubes.entry(cube_of(p, size)).or_default().push(index(id));
    }
    let mut parts = Vec::with_capacity(pieces.len());
    for (source, &[a, b]) in pieces.iter().enumerate() {
        let mut from = a;
        for id in lying_on(a, b, points, &cubes, size) {
            parts.push((source, [from, id]));
            from = id;
        }
        parts.push((source, [from, b]));
    }
    parts
}

/// The points lying on the piece from `a` to `b`, within the points' distance and further than
/// it from both ends, in order from `a`.
fn lying_on(
    a: u32,
    b: u32,
    points: &Points,
    cubes: &HashMap<[i64; 3], Vec<u32>>,
    size: f64,
) -> Vec<u32> {
    let (p, q, near) = (points.at[a as usize], points.at[b as usize], points.near);
    let span = sub(q, p);
    let length = dot(span, span).sqrt();
    if length <= 2.0 * near {
        return Vec::new();
    }
    let low = cube_of([0, 1, 2].map(|k| p[k].min(q[k]) - near), size);
    let high = cube_of([0, 1, 2].map(|k| p[k].max(q[k]) + near), size);
    let count = (0..3)
        .map(|k| u64::try_from(high[k] - low[k] + 1).unwrap_or(u64::MAX))
        .fold(1_u64, u64::saturating_mul);
    let mut candidates = Vec::new();
    if count > points.at.len() as u64 {
        candidates.extend(0..index(points.at.len()));
    } else {
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    candidates.extend(cubes.get(&[x, y, z]).into_iter().flatten());
                }
            }
        }
    }
    let mut on: Vec<(f64, u32)> = candidates
        .into_iter()
        .filter(|&id| id != a && id != b)
        .filter_map(|id| {
            let r = points.at[id as usize];
            let t = dot(sub(r, p), span) / (length * length);
            let foot = [0, 1, 2].map(|k| p[k] + t * span[k]);
            let inside = t * length > near && (1.0 - t) * length > near;
            (inside && gap(r, foot) <= near).then_some((t, id))
        })
        .collect();
    on.sort_by(|x, y| x.0.total_cmp(&y.0));
    on.into_iter().map(|(_, id)| id).collect()
}

/// The pieces each from its lesser number to its greater, without pieces from a point to itself,
/// in order and without repeats.
pub(crate) fn tidy(mut pieces: Vec<[u32; 2]>) -> Vec<[u32; 2]> {
    for piece in &mut pieces {
        piece.sort_unstable();
    }
    pieces.retain(|[a, b]| a != b);
    pieces.sort_unstable();
    pieces.dedup();
    pieces
}

/// The pieces joined into polylines through every point where exactly two meet, a polyline
/// ending where one or more than two do; with whether each closes on itself. A closed polyline
/// starts at its point furthest along x, then y, then z, and goes on to the lesser of that
/// point's two neighbours; an open one runs from its end further along.
pub(crate) fn chained(pieces: &[[u32; 2]], points: &Points) -> Vec<(Vec<Point>, bool)> {
    let mut next: HashMap<u32, Vec<(u32, usize)>> = HashMap::new();
    for (k, &[a, b]) in pieces.iter().enumerate() {
        next.entry(a).or_default().push((b, k));
        next.entry(b).or_default().push((a, k));
    }
    let mut used = vec![false; pieces.len()];
    let mut chains = Vec::new();
    let mut ends: Vec<u32> = next
        .iter()
        .filter(|(_, n)| n.len() != 2)
        .map(|(&p, _)| p)
        .collect();
    ends.sort_unstable();
    for end in ends {
        for &(first, k) in &next[&end] {
            if !used[k] {
                used[k] = true;
                chains.push(walk(end, first, k, &next, &mut used));
            }
        }
    }
    // What is left are rings through points where two pieces meet.
    for (k, &[start, first]) in pieces.iter().enumerate() {
        if !used[k] {
            used[k] = true;
            chains.push(walk(start, first, k, &next, &mut used));
        }
    }
    let mut curves: Vec<(Vec<Point>, bool)> = chains
        .into_iter()
        .map(|mut ids| {
            let closed = ids.len() > 3 && ids.first() == ids.last();
            if closed {
                ids.pop();
            }
            (oriented(ids, closed, points), closed)
        })
        .collect();
    // In order of where they start, furthest along first, whatever order the pieces came in.
    curves.sort_by(|(a, _), (b, _)| {
        (0..3)
            .map(|k| b[0][k].total_cmp(&a[0][k]))
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
    });
    curves
}

/// The points from `start` along piece `k` to `first`, then on through points where exactly two
/// pieces meet, until a point where they do not, or back at `start`.
fn walk(
    start: u32,
    first: u32,
    k: usize,
    next: &HashMap<u32, Vec<(u32, usize)>>,
    used: &mut [bool],
) -> Vec<u32> {
    let mut chain = vec![start, first];
    let (mut at, mut from) = (first, k);
    while at != start {
        let &[one, other] = next[&at].as_slice() else {
            break;
        };
        let (to, piece) = if one.1 == from { other } else { one };
        if used[piece] {
            break;
        }
        used[piece] = true;
        chain.push(to);
        (at, from) = (to, piece);
    }
    chain
}

/// The polyline's points in the set order (see [`chained`]).
fn oriented(mut ids: Vec<u32>, closed: bool, points: &Points) -> Vec<Point> {
    let ahead = |a: u32, b: u32| further(points.at[a as usize], points.at[b as usize], points.near);
    if closed {
        let top = (1..ids.len()).fold(0, |best, k| if ahead(ids[k], ids[best]) { k } else { best });
        ids.rotate_left(top);
        if ahead(ids[1], ids[ids.len() - 1]) {
            ids[1..].reverse();
        }
    } else if ahead(ids[ids.len() - 1], ids[0]) {
        ids.reverse();
    }
    ids.into_iter().map(|id| points.at[id as usize]).collect()
}

/// Whether `a` lies further along x than `b`, then y, then z, coordinates within `near` of each
/// other counting as the same.
fn further(a: Point, b: Point, near: f64) -> bool {
    match a.iter().zip(&b).find(|(x, y)| (**x - **y).abs() > near) {
        Some((x, y)) => x > y,
        None => lesser(b, a),
    }
}
