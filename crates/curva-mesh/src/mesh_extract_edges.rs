//! The edges ExtractMeshEdges takes out of a mesh. Points at one place are one point for adjacency
//! (`Mesh::places`), so an edge is naked when one face uses it. An edge is unwelded when its faces
//! name it by different point numbers. Each geometric edge comes out once, however many of the
//! mesh's points lie on it.
//!
//! Measured in Rhino 8, each run with its options set:
//! - Unwelded (the default): an unwelded closed box with one segment a side gives 12 lines of 10.0;
//!   with two segments a side, unwelded at its seams and welded inside each face, 24 lines of 5.0; a
//!   welded closed box gives nothing; a welded two-quad strip folded 90° gives its 6 naked boundary
//!   edges; an unwelded two-quad strip gives 7 lines (the shared edge once); a triangulated unwelded
//!   box gives its 12 box edges and not the diagonals (the two triangles of a face are welded).
//! - Naked: a welded or unwelded two-quad strip gives its boundary, 6 edges of 10.0; joined, one
//!   closed loop of 60.0.
//! - BreakAngle: the edges whose two faces meet at an angle from `greater` to `less` degrees, both
//!   ends inclusive: 180 for flat faces, 90 at a box edge. A welded closed box gives its 12 edges at
//!   0..180 and 0..90, and none at 0..89 or 91..180 (JoinResults Yes: 5 polylines, 120.0 in all). A
//!   flat strip's shared edge is taken at 0..180 and not at 0..179. Naked edges are not taken. A fold
//!   past flat is taken as the smaller angle between its faces: not measured in Rhino. A concave
//!   face's side comes from its own point order: a test checks it, Rhino does not.
//! - JoinResults: Rhino also joins through points where three or more edges meet, so its joined
//!   layout differs (an unwelded box with one segment a side joins into 5 polylines). This join goes
//!   only through points where exactly two edges meet, so a box's corners keep its edges apart.
//!
//! The command is ExtractMeshEdges (`curva-commands`' `commands/mesh/extract_edges.rs`).

use crate::{Mesh, Point};
use std::collections::BTreeMap;

/// Which edges ExtractMeshEdges takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgeRule {
    /// Naked edges, and edges whose faces name them by different points (the default).
    Unwelded,
    /// Edges whose two faces meet at an angle from `greater` to `less` degrees, both inclusive.
    BreakAngle {
        /// The smallest angle taken, in degrees.
        greater: f64,
        /// The largest angle taken, in degrees.
        less: f64,
    },
    /// Edges that one face uses.
    Naked,
}

/// A piece of the edges taken: its points in order, and whether its last point joins its first.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeChain {
    /// The points, in order.
    pub points: Vec<Point>,
    /// Whether the chain is a loop.
    pub closed: bool,
}

/// One face using an edge, and the two point numbers that face names the edge by (smaller first).
type Use = (usize, (u32, u32));

/// Angles this close (in degrees) to a bound count as on it.
const ANGLE_EPS: f64 = 1e-9;

impl Mesh {
    /// The edges `rule` takes out, each geometric edge once, in a stable order: one two-point chain
    /// each, or, with `join`, chains joined through the points where exactly two of the edges meet
    /// (closed when they form a loop).
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-extract-edges
    pub fn extract_edges(&self, rule: EdgeRule, join: bool) -> Vec<EdgeChain> {
        let points = self.vertices();
        let place = self.places();
        let faces: Vec<&[u32]> = self.faces().collect();
        let mut uses: BTreeMap<(u32, u32), Vec<Use>> = BTreeMap::new();
        for (f, face) in faces.iter().enumerate() {
            for (k, &a) in face.iter().enumerate() {
                let b = face[(k + 1) % face.len()];
                let (pa, pb) = (place[a as usize], place[b as usize]);
                if pa != pb {
                    uses.entry((pa.min(pb), pa.max(pb)))
                        .or_default()
                        .push((f, (a.min(b), a.max(b))));
                }
            }
        }
        let mut segments = Vec::new();
        for (&edge, named) in &uses {
            if keeps(rule, points, &place, &faces, edge, named) {
                segments.push(edge);
            }
        }
        if join {
            joined(points, &segments)
        } else {
            segments
                .iter()
                .map(|&(a, b)| EdgeChain {
                    points: vec![points[a as usize], points[b as usize]],
                    closed: false,
                })
                .collect()
        }
    }
}

/// Whether `rule` takes the edge between the places `edge`, which the faces in `named` use.
fn keeps(
    rule: EdgeRule,
    points: &[Point],
    place: &[u32],
    faces: &[&[u32]],
    edge: (u32, u32),
    named: &[Use],
) -> bool {
    match rule {
        EdgeRule::Unwelded => named.len() != 2 || named[0].1 != named[1].1,
        EdgeRule::Naked => named.len() == 1,
        EdgeRule::BreakAngle { greater, less } => match named {
            [(first, _), (second, _)] => meeting_angle(points, place, faces, edge, *first, *second)
                .is_some_and(|angle| (greater - ANGLE_EPS..=less + ANGLE_EPS).contains(&angle)),
            _ => false,
        },
    }
}

/// The angle in degrees between the faces `first` and `second` at the edge `edge` (two places):
/// 180 for flat faces, 90 at a box's edge, and the smaller angle between them otherwise. `None`
/// when a face is degenerate or does not use the edge.
fn meeting_angle(
    points: &[Point],
    place: &[u32],
    faces: &[&[u32]],
    edge: (u32, u32),
    first: usize,
    second: usize,
) -> Option<f64> {
    let one = side_of_edge(points, place, faces[first], edge)?;
    let two = side_of_edge(points, place, faces[second], edge)?;
    Some(dot(one, two).clamp(-1.0, 1.0).acos().to_degrees())
}

/// The unit direction, perpendicular to the edge between the places `edge`, from the edge into
/// `face`. The face's normal comes from its points in their order, and the face lies to the left
/// of each of its edges as they run, so a concave face gets its own side too.
fn side_of_edge(points: &[Point], place: &[u32], face: &[u32], edge: (u32, u32)) -> Option<Point> {
    let n = unit(normal(points, face))?;
    let at = |k: usize| face[k % face.len()] as usize;
    let k = (0..face.len()).find(|&k| {
        let (p, q) = (place[at(k)], place[at(k + 1)]);
        (p, q) == edge || (q, p) == edge
    })?;
    let along = sub(points[at(k + 1)], points[at(k)]);
    unit(cross(n, along))
}

/// The face's normal from its points in order (Newell's method), twice its area in length.
fn normal(points: &[Point], face: &[u32]) -> Point {
    (0..face.len()).fold([0.0; 3], |sum, k| {
        let p = points[face[k] as usize];
        let q = points[face[(k + 1) % face.len()] as usize];
        add(sum, cross(p, q))
    })
}

/// The point of length 1 in the direction of `p`, or `None` for a point of no length.
fn unit(p: Point) -> Option<Point> {
    let length = dot(p, p).sqrt();
    (length > 1e-12).then(|| scale(p, 1.0 / length))
}

fn cross(p: Point, q: Point) -> Point {
    [
        p[1] * q[2] - p[2] * q[1],
        p[2] * q[0] - p[0] * q[2],
        p[0] * q[1] - p[1] * q[0],
    ]
}

/// The segments joined through the places where exactly two of them meet: chains that stop at
/// other places first, then the loops.
fn joined(points: &[Point], segments: &[(u32, u32)]) -> Vec<EdgeChain> {
    let mut at: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (s, &(a, b)) in segments.iter().enumerate() {
        at.entry(a).or_default().push(s);
        at.entry(b).or_default().push(s);
    }
    let mut used = vec![false; segments.len()];
    let mut chains = Vec::new();
    for (&start, here) in &at {
        if here.len() == 2 {
            continue;
        }
        for &s in here {
            if !used[s] {
                let mut run = vec![start];
                follow(segments, &at, &mut used, s, start, &mut run);
                chains.push(EdgeChain {
                    points: positions(points, &run),
                    closed: false,
                });
            }
        }
    }
    for (s, &(start, _)) in segments.iter().enumerate() {
        if !used[s] {
            let mut run = vec![start];
            follow(segments, &at, &mut used, s, start, &mut run);
            if run.len() > 1 && run.last() == run.first() {
                run.pop();
            }
            chains.push(EdgeChain {
                points: positions(points, &run),
                closed: true,
            });
        }
    }
    chains
}

/// Walks from the place `point` along segment `first`, then on through places where exactly two
/// segments meet, adding each place reached to `run`. Stops at a place where the join stops, or
/// where the next segment is already used (a loop closing).
fn follow(
    segments: &[(u32, u32)],
    at: &BTreeMap<u32, Vec<usize>>,
    used: &mut [bool],
    first: usize,
    point: u32,
    run: &mut Vec<u32>,
) {
    let mut segment = first;
    let mut here = point;
    loop {
        used[segment] = true;
        let (a, b) = segments[segment];
        here = if a == here { b } else { a };
        run.push(here);
        let joins = &at[&here];
        if joins.len() != 2 {
            return;
        }
        let next = if joins[0] == segment {
            joins[1]
        } else {
            joins[0]
        };
        if used[next] {
            return;
        }
        segment = next;
    }
}

/// The points at the places `run`.
fn positions(points: &[Point], run: &[u32]) -> Vec<Point> {
    run.iter().map(|&p| points[p as usize]).collect()
}

fn add(p: Point, q: Point) -> Point {
    [p[0] + q[0], p[1] + q[1], p[2] + q[2]]
}

fn sub(p: Point, q: Point) -> Point {
    [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}

fn scale(p: Point, s: f64) -> Point {
    [p[0] * s, p[1] * s, p[2] * s]
}

fn dot(p: Point, q: Point) -> f64 {
    p[0] * q[0] + p[1] * q[1] + p[2] * q[2]
}

#[cfg(test)]
mod tests {
    use crate::{EdgeChain, EdgeRule, Mesh};

    /// The length of a two-point chain.
    fn length(chain: &EdgeChain) -> f64 {
        let (a, b) = (chain.points[0], chain.points[1]);
        let d: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
        d.iter().map(|x| x * x).sum::<f64>().sqrt()
    }

    /// How many edges a BreakAngle range takes.
    fn at_angle(mesh: &Mesh, greater: f64, less: f64) -> usize {
        mesh.extract_edges(EdgeRule::BreakAngle { greater, less }, false)
            .len()
    }

    /// Two quads sharing an edge, welded there and folded by `degrees` from flat (0 is flat, 90 a
    /// right angle, so the interior angle is 180 minus it).
    fn welded_strip(degrees: f64) -> Mesh {
        let t = degrees.to_radians();
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0 + 10.0 * t.cos(), 10.0 * t.sin()],
            [0.0, 10.0 + 10.0 * t.cos(), 10.0 * t.sin()],
        ];
        let faces: [[u32; 4]; 2] = [[0, 1, 2, 3], [3, 2, 4, 5]];
        Mesh::new(points, &faces).unwrap()
    }

    /// A box of 10 on a side with its eight corners shared: welded everywhere.
    fn welded_cube() -> Mesh {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
            [10.0, 0.0, 10.0],
            [10.0, 10.0, 10.0],
            [0.0, 10.0, 10.0],
        ];
        let faces: [[u32; 4]; 6] = [
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [3, 7, 6, 2],
            [0, 4, 7, 3],
            [1, 2, 6, 5],
        ];
        Mesh::new(corners, &faces).unwrap()
    }

    /// A box of 10 on a side whose faces are each an n-by-n grid of their own points: welded inside
    /// each face, unwelded at the seams between faces.
    fn cube_of_faces(n: usize) -> Mesh {
        // Each face: its corner, and its two edge vectors.
        let sides: [([f64; 3], [f64; 3], [f64; 3]); 6] = [
            ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]),
            ([0.0, 0.0, 10.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]),
            ([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 10.0]),
            ([0.0, 10.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 10.0]),
            ([0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 10.0]),
            ([10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 10.0]),
        ];
        let mut points: Vec<[f64; 3]> = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        let row = n as u32 + 1;
        for (origin, u, v) in sides {
            let base = points.len() as u32;
            for i in 0..=n {
                for j in 0..=n {
                    let (s, t) = (i as f64 / n as f64, j as f64 / n as f64);
                    points.push(std::array::from_fn(|k| origin[k] + u[k] * s + v[k] * t));
                }
            }
            for i in 0..n as u32 {
                for j in 0..n as u32 {
                    let at = |a: u32, b: u32| base + a * row + b;
                    faces.push(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                }
            }
        }
        Mesh::new(points, &faces).unwrap()
    }

    #[test]
    fn a_welded_strip_gives_only_its_naked_boundary() {
        // Measured in Rhino 8: 6 lines of 10.0 at a 90° fold; the welded fold is not taken.
        let edges = welded_strip(90.0).extract_edges(EdgeRule::Unwelded, false);
        assert_eq!(edges.len(), 6);
        assert!(edges.iter().all(|c| (length(c) - 10.0).abs() < 1e-9));
    }

    #[test]
    fn an_unwelded_strip_gives_its_boundary_and_the_fold_once() {
        // Measured in Rhino 8: 7 lines of 10.0. Each face has its own copies of the fold's points, so
        // the fold's two faces name it differently and it comes out once.
        let t = 30f64.to_radians();
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0 + 10.0 * t.cos(), 10.0 * t.sin()],
            [0.0, 10.0 + 10.0 * t.cos(), 10.0 * t.sin()],
        ];
        let faces: [[u32; 4]; 2] = [[0, 1, 2, 3], [4, 6, 7, 5]];
        let strip = Mesh::new(points, &faces).unwrap();
        let edges = strip.extract_edges(EdgeRule::Unwelded, false);
        assert_eq!(edges.len(), 7);
        assert!(edges.iter().all(|c| (length(c) - 10.0).abs() < 1e-9));
    }

    #[test]
    fn a_welded_box_gives_nothing_and_an_unwelded_box_its_twelve_edges() {
        // Measured in Rhino 8: a welded closed box gives nothing; an unwelded one, 12 lines of 10.0.
        assert!(
            welded_cube()
                .extract_edges(EdgeRule::Unwelded, false)
                .is_empty()
        );
        let edges = cube_of_faces(1).extract_edges(EdgeRule::Unwelded, false);
        assert_eq!(edges.len(), 12);
        assert!(edges.iter().all(|c| (length(c) - 10.0).abs() < 1e-9));
    }

    #[test]
    fn a_box_with_two_segments_a_side_gives_twenty_four_lines_of_five() {
        // Measured in Rhino 8 (JoinResults No): 24 lines of 5.0, each box edge split at its middle.
        let edges = cube_of_faces(2).extract_edges(EdgeRule::Unwelded, false);
        assert_eq!(edges.len(), 24);
        assert!(edges.iter().all(|c| (length(c) - 5.0).abs() < 1e-9));
    }

    #[test]
    fn a_naked_strip_is_its_boundary_and_joins_into_one_loop() {
        // Measured in Rhino 8: 6 naked edges of 10.0; joined, one closed loop of 60.0.
        let strip = welded_strip(90.0);
        assert_eq!(strip.extract_edges(EdgeRule::Naked, false).len(), 6);
        let loops = strip.extract_edges(EdgeRule::Naked, true);
        assert_eq!(loops.len(), 1);
        assert!(loops[0].closed);
        assert_eq!(loops[0].points.len(), 6);
    }

    #[test]
    fn break_angle_takes_the_box_edges_when_the_range_holds_ninety() {
        // Measured in Rhino 8: a box's edges are at 90. Ranges holding 90 take them; 0..89 and
        // 91..180 take none.
        let cube = welded_cube();
        assert_eq!(at_angle(&cube, 0.0, 180.0), 12);
        assert_eq!(at_angle(&cube, 0.0, 90.0), 12);
        assert_eq!(at_angle(&cube, 90.0, 180.0), 12);
        assert_eq!(at_angle(&cube, 0.0, 89.0), 0);
        assert_eq!(at_angle(&cube, 91.0, 180.0), 0);
    }

    #[test]
    fn a_flat_shared_edge_is_taken_at_one_eighty_only() {
        // Measured in Rhino 8: a flat welded strip's shared edge is taken at 0..180, not at 0..179.
        let flat = welded_strip(0.0);
        assert_eq!(at_angle(&flat, 0.0, 180.0), 1);
        assert_eq!(at_angle(&flat, 0.0, 179.0), 0);
    }

    #[test]
    fn a_flat_edge_of_a_concave_face_is_taken_at_one_eighty() {
        // An L-shaped face, whose centre lies outside it, lies flat with a quad at its edge 3-4.
        // Its side comes from its own point order, so the two faces meet at 180, not at 0 (the
        // centre would point the wrong way). Not measured in Rhino: checked against the geometry.
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [11.0, 1.0, 0.0],
            [11.0, 10.0, 0.0],
        ];
        let faces: Vec<Vec<u32>> = vec![vec![0, 1, 2, 3, 4, 5], vec![3, 6, 7, 4]];
        let mesh = Mesh::new(points, &faces).unwrap();
        assert_eq!(at_angle(&mesh, 90.0, 180.0), 1);
        assert_eq!(at_angle(&mesh, 0.0, 179.0), 0);
    }

    #[test]
    fn joins_stop_where_three_edges_meet() {
        // Rhino also joins through corners where three edges meet; this join does not, so a box with
        // two segments a side gives 12 chains of three points, each edge through its middle point.
        let rule = EdgeRule::BreakAngle {
            greater: 89.5,
            less: 90.5,
        };
        let cube = cube_of_faces(2);
        assert_eq!(cube.extract_edges(rule, false).len(), 24);
        let chains = cube.extract_edges(rule, true);
        assert_eq!(chains.len(), 12);
        assert!(chains.iter().all(|c| !c.closed && c.points.len() == 3));
    }
}
