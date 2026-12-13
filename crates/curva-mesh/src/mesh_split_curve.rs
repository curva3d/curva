//! Rhino 8's SplitMeshWithCurve, as far as Curva does it. Rhino's raw output is in
//! `C:\curva-scratch\mesh\item26-splitmeshwithcurve-raw.txt` (a 2 × 2 grid cut at y = 3) and
//! `item26-splitmeshwithcurve-hypothesis-raw.txt` (cases A to G, 13 December 2026; the tests below
//! check A, B, D, E, F and G, and case C, triangles only, is not checked yet).
//!
//! The mesh must be flat and the curve must lie in its plane. Each quad is first split into two
//! triangles along its shorter diagonal (where the two are equal, from its first corner to its
//! third), as Rhino splits it before a cut. An open curve with an end outside the mesh has that end
//! moved to the nearest point of the mesh's outline, and the cut runs between the moved ends: it
//! lands on that chord, not on the curve's own line. Where the cut crosses an edge a vertex is put
//! on the edge; where it passes through a vertex, that vertex is used. Each face is then cut along
//! the pieces of the cut inside it, every resulting region is filled with triangles (ear clipping),
//! and triangles are grouped into pieces across every edge the cut does not use. Each piece is
//! returned as a mesh of its own.
//!
//! On the 2 × 2 grid cut at y = 3 this gives 6 and 10 triangles (8 and 11 vertices), as Rhino does.
//! A cut that ends inside the mesh, or runs along one of its edges, is refused with
//! [`SplitCurveError::Dangling`]. A closed curve is not moved.

use crate::triangulate::{ear_clip, newell_normal};
use crate::{Mesh, MeshError, Point};
use std::collections::{HashMap, HashSet};
use std::fmt;

/// Why a mesh cannot be split with a curve.
#[derive(Debug)]
pub enum SplitCurveError {
    /// The mesh is not flat: its vertices do not lie in one plane.
    NotFlat,
    /// The curve does not lie in the mesh's plane.
    OffPlane,
    /// The curve does not cross the mesh, so there is nothing to split.
    NoCut,
    /// The curve ends inside the mesh, or runs along one of its edges.
    Dangling,
    /// A piece could not be made into a mesh.
    Build(MeshError),
}

impl fmt::Display for SplitCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFlat => write!(f, "the mesh is not flat"),
            Self::OffPlane => write!(f, "the curve is not in the mesh's plane"),
            Self::NoCut => write!(f, "the curve does not cross the mesh"),
            Self::Dangling => write!(
                f,
                "the curve ends inside the mesh or runs along one of its edges"
            ),
            Self::Build(e) => write!(f, "{e}"),
        }
    }
}

type P2 = [f64; 2];

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: Point) -> f64 {
    dot(a, a).sqrt()
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    [
        a[0] + t * (b[0] - a[0]),
        a[1] + t * (b[1] - a[1]),
        a[2] + t * (b[2] - a[2]),
    ]
}

fn cross2(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn norm_2(a: P2) -> f64 {
    a[0].hypot(a[1])
}

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// Each quad as two triangles along its shorter diagonal, as Rhino splits quads before a cut
/// (measured 13 December 2026: the shorter diagonal, and where the two are equal the one from the
/// quad's first corner to its third). Other faces are kept as they are.
fn halve_quads(vertices: &[Point], faces: Vec<Vec<u32>>) -> Vec<Vec<u32>> {
    let mut out = Vec::with_capacity(faces.len());
    for face in faces {
        if face.len() != 4 {
            out.push(face);
            continue;
        }
        let p = |k: usize| vertices[face[k] as usize];
        let d02 = dot(sub(p(2), p(0)), sub(p(2), p(0)));
        let d13 = dot(sub(p(3), p(1)), sub(p(3), p(1)));
        if d13 < d02 * (1.0 - 1e-9) {
            out.push(vec![face[0], face[1], face[3]]);
            out.push(vec![face[1], face[2], face[3]]);
        } else {
            out.push(vec![face[0], face[1], face[2]]);
            out.push(vec![face[0], face[2], face[3]]);
        }
    }
    out
}

/// The plane of a flat mesh, and the tolerance to which points count as in it.
struct Frame {
    origin: Point,
    u: Point,
    v: Point,
    n: Point,
    tol: f64,
}

impl Frame {
    fn project(&self, p: Point) -> P2 {
        let d = sub(p, self.origin);
        [dot(d, self.u), dot(d, self.v)]
    }

    fn height(&self, p: Point) -> f64 {
        dot(sub(p, self.origin), self.n)
    }
}

fn frame(vertices: &[Point], faces: &[Vec<u32>]) -> Result<Frame, SplitCurveError> {
    let mut n = [0.0; 3];
    for face in faces {
        let corners: Vec<Point> = face.iter().map(|&v| vertices[v as usize]).collect();
        let fnormal = newell_normal(&corners);
        n = [n[0] + fnormal[0], n[1] + fnormal[1], n[2] + fnormal[2]];
    }
    let length = norm(n);
    if !length.is_finite() || length <= 0.0 {
        return Err(SplitCurveError::NotFlat);
    }
    let n = [n[0] / length, n[1] / length, n[2] / length];
    let origin = vertices[0];
    let extent = vertices
        .iter()
        .map(|&p| norm(sub(p, origin)))
        .fold(0.0_f64, f64::max);
    let tol = 1e-7 * extent.max(1.0);
    if vertices.iter().any(|&p| dot(sub(p, origin), n).abs() > tol) {
        return Err(SplitCurveError::NotFlat);
    }
    let axis = if n[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = cross(n, axis);
    let u_length = norm(u);
    let u = [u[0] / u_length, u[1] / u_length, u[2] / u_length];
    let v = cross(n, u);
    Ok(Frame {
        origin,
        u,
        v,
        n,
        tol,
    })
}

/// Whether a point lies inside a loop (crossing count; the loop does not cross itself).
fn inside_loop(p: P2, l: &[P2]) -> bool {
    let n = l.len();
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = (l[i][0], l[i][1]);
        let (xj, yj) = (l[j][0], l[j][1]);
        if (yi > p[1]) != (yj > p[1]) && p[0] < (xj - xi) * (p[1] - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// The loop with `start` to `end` cut out along `interior` (the points between them, from start to
/// end): the two loops on either side.
fn split_loop(
    poly: &[u32],
    start: u32,
    end: u32,
    interior: &[u32],
) -> Option<(Vec<u32>, Vec<u32>)> {
    let l = poly.len();
    let i = poly.iter().position(|&v| v == start)?;
    let rot: Vec<u32> = (0..l).map(|k| poly[(i + k) % l]).collect();
    let j = rot.iter().position(|&v| v == end)?;
    if j == 0 {
        return None;
    }
    let mut a: Vec<u32> = rot[..=j].to_vec();
    a.extend(interior.iter().rev().copied());
    let mut b: Vec<u32> = rot[j..].to_vec();
    b.push(rot[0]);
    b.extend(interior.iter().copied());
    Some((a, b))
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// The distance from `p` to the segment `a b`, and where along it (0 to 1) the nearest point is.
fn near_segment(p: P2, a: P2, b: P2) -> (f64, f64) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    let s = if len2 > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = [a[0] + s * d[0], a[1] + s * d[1]];
    ((p[0] - q[0]).hypot(p[1] - q[1]), s)
}

/// A mesh edge in the plane: its vertices (lower number first), their points, and whether it is on
/// the outline (one face uses it) or inside (two do).
struct Edge {
    lo: u32,
    hi: u32,
    a2: P2,
    b2: P2,
    outline: bool,
}

/// Where the cut meets the mesh: on an edge, where a new vertex is made, or at a vertex of the mesh.
struct Hit {
    seg: usize,
    t: f64,
    id: u32,
    pos2: P2,
    pos3: Point,
}

/// A point along the cut, with the vertex it becomes if it is a hit.
struct Item {
    pos2: P2,
    pos3: Point,
    cross: Option<u32>,
}

/// Whether a point is on the mesh: inside one of its faces, or on one of its edges.
fn on_mesh(p: P2, loops2: &[Vec<P2>], edges: &[Edge], tol: f64) -> bool {
    loops2.iter().any(|l| inside_loop(p, l))
        || edges.iter().any(|e| near_segment(p, e.a2, e.b2).0 <= tol)
}

/// The outline edge nearest to `p`, and where on it (0 to 1) the nearest point is.
fn nearest_outline(p: P2, edges: &[Edge]) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64, f64)> = None;
    for (i, e) in edges.iter().enumerate() {
        if !e.outline {
            continue;
        }
        let (d, s) = near_segment(p, e.a2, e.b2);
        let closer = match best {
            Some((_, _, bd)) => d < bd,
            None => true,
        };
        if closer {
            best = Some((i, s, d));
        }
    }
    best.map(|(i, s, _)| (i, s))
}

impl Mesh {
    /// The pieces of this mesh cut along `curve` (its points, closed or not), each a mesh of its
    /// own (see the module notes).
    ///
    /// # Errors
    /// Not flat, not in its plane, not crossing it, or ending inside it or running along one of
    /// its edges.
    // CUSTOM MESH OPERATION: split-mesh-with-curve
    pub fn split_with_polyline(
        &self,
        curve: &[Point],
        closed: bool,
    ) -> Result<Vec<Mesh>, SplitCurveError> {
        let vertices: Vec<Point> = self.vertices().to_vec();
        let faces: Vec<Vec<u32>> =
            halve_quads(&vertices, self.faces().map(<[u32]>::to_vec).collect());
        let frame = frame(&vertices, &faces)?;
        if curve.len() < 2 || curve.iter().any(|&p| frame.height(p).abs() > frame.tol) {
            return Err(SplitCurveError::OffPlane);
        }
        let n = curve.len();
        let eps = 1e-9;
        let extent = 1.0
            + vertices
                .iter()
                .map(|&p| norm(sub(p, frame.origin)))
                .fold(0.0_f64, f64::max);
        let tol = 1e-9 * extent;

        // The mesh's edges in the plane, in a fixed order; an edge with one face is on the outline.
        let mut uses: HashMap<(u32, u32), usize> = HashMap::new();
        for face in &faces {
            for k in 0..face.len() {
                *uses
                    .entry(key(face[k], face[(k + 1) % face.len()]))
                    .or_insert(0) += 1;
            }
        }
        let mut keys: Vec<(u32, u32)> = uses.keys().copied().collect();
        keys.sort_unstable();
        let edges: Vec<Edge> = keys
            .iter()
            .map(|&(lo, hi)| Edge {
                lo,
                hi,
                a2: frame.project(vertices[lo as usize]),
                b2: frame.project(vertices[hi as usize]),
                outline: uses[&(lo, hi)] == 1,
            })
            .collect();
        let mut on_outline_vertex = vec![false; vertices.len()];
        for e in edges.iter().filter(|e| e.outline) {
            on_outline_vertex[e.lo as usize] = true;
            on_outline_vertex[e.hi as usize] = true;
        }
        let loops2: Vec<Vec<P2>> = faces
            .iter()
            .map(|f| {
                f.iter()
                    .map(|&v| frame.project(vertices[v as usize]))
                    .collect()
            })
            .collect();

        // The cut in the plane. An open cut's end that lies off the mesh moves to the nearest point
        // of the outline, and the cut runs between the moved ends.
        let mut curve3: Vec<Point> = curve.to_vec();
        let mut curve2: Vec<P2> = curve.iter().map(|&p| frame.project(p)).collect();
        if !closed {
            for k in [0, n - 1] {
                if on_mesh(curve2[k], &loops2, &edges, tol) {
                    continue;
                }
                if let Some((i, s)) = nearest_outline(curve2[k], &edges) {
                    let e = &edges[i];
                    curve3[k] = lerp(vertices[e.lo as usize], vertices[e.hi as usize], s);
                    curve2[k] = frame.project(curve3[k]);
                }
            }
        }
        let mut segments: Vec<(usize, usize)> = (0..n - 1).map(|k| (k, k + 1)).collect();
        if closed {
            segments.push((n - 1, 0));
        }
        let last = segments.len() - 1;
        // Whether a hit at `t` on segment `seg` is one of an open cut's two ends.
        let at_end = |seg: usize, t: f64| {
            !closed && ((seg == 0 && t <= eps) || (seg == last && t >= 1.0 - eps))
        };

        // Where the cut meets the mesh: each edge it crosses gets a new vertex, and each vertex it
        // passes through is used as it is.
        let mut out_vertices = vertices.clone();
        let mut hits: Vec<Hit> = Vec::new();
        let mut on_edge: HashMap<(u32, u32), Vec<(f64, u32)>> = HashMap::new();
        for e in &edges {
            let (a3, b3) = (vertices[e.lo as usize], vertices[e.hi as usize]);
            let ev = [e.b2[0] - e.a2[0], e.b2[1] - e.a2[1]];
            for (si, &(k0, k1)) in segments.iter().enumerate() {
                let p2 = curve2[k0];
                let r = [curve2[k1][0] - p2[0], curve2[k1][1] - p2[1]];
                let denom = cross2(r, ev);
                if denom.abs() <= 1e-12 * (norm_2(r) * norm_2(ev)).max(1e-300) {
                    continue;
                }
                let w = [e.a2[0] - p2[0], e.a2[1] - p2[1]];
                let t = cross2(w, ev) / denom;
                let u = cross2(w, r) / denom;
                if t < -eps || t > 1.0 + eps || u < -eps || u > 1.0 + eps {
                    continue;
                }
                if u <= eps || u >= 1.0 - eps {
                    // At one of the edge's vertices: the vertex pass below finds it.
                    continue;
                }
                let t = t.clamp(0.0, 1.0);
                if (t <= eps || t >= 1.0 - eps) && !(e.outline && at_end(si, t)) {
                    return Err(SplitCurveError::Dangling);
                }
                let id =
                    u32::try_from(out_vertices.len()).map_err(|_| SplitCurveError::Dangling)?;
                let point3 = lerp(a3, b3, u);
                out_vertices.push(point3);
                hits.push(Hit {
                    seg: si,
                    t,
                    id,
                    pos2: [p2[0] + t * r[0], p2[1] + t * r[1]],
                    pos3: point3,
                });
                on_edge.entry((e.lo, e.hi)).or_default().push((u, id));
            }
        }
        for (vi, &pv3) in vertices.iter().enumerate() {
            let pv2 = frame.project(pv3);
            for (si, &(k0, k1)) in segments.iter().enumerate() {
                let p2 = curve2[k0];
                let r = [curve2[k1][0] - p2[0], curve2[k1][1] - p2[1]];
                let len2 = r[0] * r[0] + r[1] * r[1];
                if len2 <= 0.0 {
                    continue;
                }
                let w = [pv2[0] - p2[0], pv2[1] - p2[1]];
                let t = (w[0] * r[0] + w[1] * r[1]) / len2;
                let off = cross2(r, w).abs() / len2.sqrt();
                if off > tol || t < -eps || t > 1.0 + eps {
                    continue;
                }
                let t = t.clamp(0.0, 1.0);
                if (t <= eps || t >= 1.0 - eps) && !(on_outline_vertex[vi] && at_end(si, t)) {
                    return Err(SplitCurveError::Dangling);
                }
                hits.push(Hit {
                    seg: si,
                    t,
                    id: u32::try_from(vi).map_err(|_| SplitCurveError::Dangling)?,
                    pos2: pv2,
                    pos3: pv3,
                });
            }
        }
        if hits.is_empty() {
            return Err(SplitCurveError::NoCut);
        }
        hits.sort_by(|a, b| a.seg.cmp(&b.seg).then(a.t.total_cmp(&b.t)));
        for list in on_edge.values_mut() {
            list.sort_by(|a, b| a.0.total_cmp(&b.0));
        }

        // The cut as items: its start, then each hit and the curve's own points, in order.
        let mut items: Vec<Item> = Vec::new();
        match hits.iter().find(|h| h.seg == 0 && h.t <= eps) {
            Some(h) => items.push(Item {
                pos2: h.pos2,
                pos3: h.pos3,
                cross: Some(h.id),
            }),
            None => items.push(Item {
                pos2: curve2[0],
                pos3: curve3[0],
                cross: None,
            }),
        }
        for (si, &(_, k1)) in segments.iter().enumerate() {
            for h in hits
                .iter()
                .filter(|h| h.seg == si && h.t > eps && h.t < 1.0 - eps)
            {
                items.push(Item {
                    pos2: h.pos2,
                    pos3: h.pos3,
                    cross: Some(h.id),
                });
            }
            match hits.iter().find(|h| h.seg == si && h.t >= 1.0 - eps) {
                Some(h) if si == last => items.push(Item {
                    pos2: h.pos2,
                    pos3: h.pos3,
                    cross: Some(h.id),
                }),
                _ => items.push(Item {
                    pos2: curve2[k1],
                    pos3: curve3[k1],
                    cross: None,
                }),
            }
        }

        // The face each stretch between two items lies in. A stretch along the outline is outside
        // (it cuts nothing); one along an inner edge is refused, as the cut would lie on the edge.
        let mut stretch: Vec<Option<usize>> = Vec::with_capacity(items.len() - 1);
        for pair in items.windows(2) {
            let mid = [
                (pair[0].pos2[0] + pair[1].pos2[0]) / 2.0,
                (pair[0].pos2[1] + pair[1].pos2[1]) / 2.0,
            ];
            let mut along_outline = false;
            for e in &edges {
                if near_segment(mid, e.a2, e.b2).0 <= tol {
                    if !e.outline {
                        return Err(SplitCurveError::Dangling);
                    }
                    along_outline = true;
                }
            }
            stretch.push(if along_outline {
                None
            } else {
                loops2.iter().position(|l| inside_loop(mid, l))
            });
        }

        // The runs of the cut inside the mesh, each from one hit to the next within one face.
        let mut paths: Vec<(usize, Vec<usize>)> = Vec::new();
        let mut open: Option<(usize, Vec<usize>)> = None;
        for (i, face) in stretch.iter().enumerate() {
            let Some(f) = *face else {
                if open.is_some() {
                    return Err(SplitCurveError::Dangling);
                }
                continue;
            };
            open = match open.take() {
                Some((pf, mut idx)) => {
                    if pf != f {
                        return Err(SplitCurveError::Dangling);
                    }
                    idx.push(i + 1);
                    Some((pf, idx))
                }
                None => {
                    if items[i].cross.is_none() {
                        return Err(SplitCurveError::Dangling);
                    }
                    Some((f, vec![i, i + 1]))
                }
            };
            if items[i + 1].cross.is_some()
                && let Some(done) = open.take()
            {
                paths.push(done);
            }
        }
        if open.is_some() {
            return Err(SplitCurveError::Dangling);
        }
        if paths.is_empty() {
            return Err(SplitCurveError::NoCut);
        }

        // The cut's own points inside the mesh become vertices where a path uses them.
        let mut item_vertex: HashMap<usize, u32> = HashMap::new();
        let mut path_ids: Vec<(usize, Vec<u32>)> = Vec::new();
        for (f, idx) in paths {
            let mut ids: Vec<u32> = Vec::with_capacity(idx.len());
            for &k in &idx {
                let id = match items[k].cross {
                    Some(id) => id,
                    None => match item_vertex.get(&k) {
                        Some(&id) => id,
                        None => {
                            let id = u32::try_from(out_vertices.len())
                                .map_err(|_| SplitCurveError::Dangling)?;
                            out_vertices.push(items[k].pos3);
                            item_vertex.insert(k, id);
                            id
                        }
                    },
                };
                ids.push(id);
            }
            path_ids.push((f, ids));
        }
        let used: HashSet<u32> = path_ids
            .iter()
            .flat_map(|(_, ids)| ids.iter().copied())
            .collect();

        // Each face as a loop of its corners, with the points on its edges that the cut uses, then
        // cut along its pieces of the cut.
        let mut polys: Vec<Vec<Vec<u32>>> = faces
            .iter()
            .map(|face| {
                let mut out: Vec<u32> = Vec::with_capacity(2 * face.len());
                for k in 0..face.len() {
                    let (a, b) = (face[k], face[(k + 1) % face.len()]);
                    out.push(a);
                    if let Some(list) = on_edge.get(&key(a, b)) {
                        let mut along: Vec<u32> = list
                            .iter()
                            .filter(|e| used.contains(&e.1))
                            .map(|e| e.1)
                            .collect();
                        if a > b {
                            along.reverse();
                        }
                        out.extend(along);
                    }
                }
                vec![out]
            })
            .collect();
        for (f, ids) in &path_ids {
            let (start, end) = (ids[0], ids[ids.len() - 1]);
            if start == end {
                return Err(SplitCurveError::Dangling);
            }
            let interior = &ids[1..ids.len() - 1];
            let k = polys[*f]
                .iter()
                .position(|poly| poly.contains(&start) && poly.contains(&end))
                .ok_or(SplitCurveError::Dangling)?;
            let poly = polys[*f].swap_remove(k);
            let (a, b) =
                split_loop(&poly, start, end, interior).ok_or(SplitCurveError::Dangling)?;
            polys[*f].push(a);
            polys[*f].push(b);
        }

        // Every region filled with triangles.
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        for face_polys in &polys {
            for poly in face_polys {
                let corners: Vec<Point> = poly.iter().map(|&v| out_vertices[v as usize]).collect();
                for t in ear_clip(&corners) {
                    triangles.push([poly[t[0]], poly[t[1]], poly[t[2]]]);
                }
            }
        }

        // Pieces: triangles joined across every edge the cut does not use.
        let mut cut: HashSet<(u32, u32)> = HashSet::new();
        for (_, ids) in &path_ids {
            for w in ids.windows(2) {
                cut.insert(key(w[0], w[1]));
            }
        }
        let mut by_edge: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for (t, tri) in triangles.iter().enumerate() {
            for k in 0..3 {
                by_edge
                    .entry(key(tri[k], tri[(k + 1) % 3]))
                    .or_default()
                    .push(t);
            }
        }
        let mut parent: Vec<usize> = (0..triangles.len()).collect();
        for (e, ts) in &by_edge {
            if cut.contains(e) {
                continue;
            }
            for w in ts.windows(2) {
                let (ra, rb) = (find(&mut parent, w[0]), find(&mut parent, w[1]));
                if ra != rb {
                    parent[ra] = rb;
                }
            }
        }
        let mut order: Vec<usize> = Vec::new();
        let mut groups: HashMap<usize, Vec<[u32; 3]>> = HashMap::new();
        for (t, tri) in triangles.iter().enumerate() {
            let root = find(&mut parent, t);
            if !groups.contains_key(&root) {
                order.push(root);
            }
            groups.entry(root).or_default().push(*tri);
        }
        let mut pieces: Vec<Mesh> = Vec::with_capacity(order.len());
        for root in order {
            let tris = &groups[&root];
            let mut index: HashMap<u32, u32> = HashMap::new();
            let mut points: Vec<Point> = Vec::new();
            let mut local: Vec<[u32; 3]> = Vec::with_capacity(tris.len());
            for tri in tris {
                let mut corner = [0_u32; 3];
                for (c, &v) in tri.iter().enumerate() {
                    let id = *index.entry(v).or_insert_with(|| {
                        points.push(out_vertices[v as usize]);
                        u32::try_from(points.len() - 1).unwrap_or(u32::MAX)
                    });
                    corner[c] = id;
                }
                local.push(corner);
            }
            pieces.push(Mesh::new(points, local.as_slice()).map_err(SplitCurveError::Build)?);
        }
        Ok(pieces)
    }
}

#[cfg(test)]
mod tests {
    use super::halve_quads;
    use crate::{Mesh, Point};

    /// The 2 × 2 grid of quads on (x0..x0 + 4, 0..4), cells 2.0. Each quad is listed from its
    /// bottom-left corner, or from its bottom-right corner when `from_bottom_right`.
    fn grid_at(x0: f64, from_bottom_right: bool) -> Mesh {
        let mut vertices: Vec<Point> = Vec::new();
        for j in 0..3 {
            for i in 0..3 {
                vertices.push([x0 + i as f64 * 2.0, j as f64 * 2.0, 0.0]);
            }
        }
        let mut faces: Vec<[u32; 4]> = Vec::new();
        for j in 0..2_u32 {
            for i in 0..2_u32 {
                let a = j * 3 + i;
                faces.push(if from_bottom_right {
                    [a + 1, a + 4, a + 3, a]
                } else {
                    [a, a + 1, a + 4, a + 3]
                });
            }
        }
        Mesh::new(vertices, faces.as_slice()).unwrap()
    }

    /// The grid at the origin, each quad from its bottom-left corner.
    fn grid() -> Mesh {
        grid_at(0.0, false)
    }

    fn area(m: &Mesh) -> f64 {
        m.faces()
            .map(|f| {
                let p = |i: u32| m.vertices()[i as usize];
                let (a, b, c) = (p(f[0]), p(f[1]), p(f[2]));
                let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                cross.abs() / 2.0
            })
            .sum()
    }

    /// A piece's points as (x, y).
    fn points_of(piece: &Mesh) -> Vec<[f64; 2]> {
        piece.vertices().iter().map(|p| [p[0], p[1]]).collect()
    }

    fn same_point(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    /// The piece that has a point at `at` (x, y).
    fn piece_with(pieces: &[Mesh], at: [f64; 2]) -> &Mesh {
        pieces
            .iter()
            .find(|m| points_of(m).iter().any(|&p| same_point(p, at)))
            .expect("a piece with that point")
    }

    /// Asserts that a piece has exactly these points (x, y), each to a thousandth as Rhino prints.
    fn assert_points(piece: &Mesh, expected: &[[f64; 2]]) {
        let got = points_of(piece);
        assert_eq!(got.len(), expected.len(), "points {got:?}");
        for &e in expected {
            assert!(
                got.iter().any(|&g| same_point(g, e)),
                "{e:?} is not in {got:?}"
            );
        }
    }

    #[test]
    fn a_line_across_the_grid_gives_rhinos_two_pieces_of_triangles() {
        let cut = [[-1.0, 3.0, 0.0], [5.0, 3.0, 0.0]];
        let pieces = grid().split_with_polyline(&cut, false).unwrap();
        assert_eq!(pieces.len(), 2);
        assert!(pieces.iter().all(|m| m.faces().all(|f| f.len() == 3)));
        // Rhino 8 (13 December 2026): 6 triangles on 8 vertices above the line, 10 on 11 below.
        let mut counts: Vec<(usize, usize)> = pieces
            .iter()
            .map(|m| (m.faces().count(), m.vertices().len()))
            .collect();
        counts.sort_unstable();
        assert_eq!(counts, vec![(6, 8), (10, 11)]);
    }

    #[test]
    fn a_cut_at_two_and_a_half_gives_rhinos_points() {
        // Rhino 8, case A: the ends (-1, 2.5) and (5, 2.5) move to (0, 2.5) and (4, 2.5).
        let cut = [[-1.0, 2.5, 0.0], [5.0, 2.5, 0.0]];
        let pieces = grid().split_with_polyline(&cut, false).unwrap();
        assert_eq!(pieces.len(), 2);
        let upper = piece_with(&pieces, [0.0, 4.0]);
        let lower = piece_with(&pieces, [0.0, 0.0]);
        assert_points(
            upper,
            &[
                [0.0, 2.5],
                [0.0, 4.0],
                [0.5, 2.5],
                [2.0, 2.5],
                [2.0, 4.0],
                [2.5, 2.5],
                [4.0, 2.5],
                [4.0, 4.0],
            ],
        );
        assert_points(
            lower,
            &[
                [0.0, 0.0],
                [0.0, 2.0],
                [0.0, 2.5],
                [0.5, 2.5],
                [2.0, 0.0],
                [2.0, 2.0],
                [2.0, 2.5],
                [2.5, 2.5],
                [4.0, 0.0],
                [4.0, 2.0],
                [4.0, 2.5],
            ],
        );
        assert_eq!(upper.faces().count(), 6);
        assert_eq!(lower.faces().count(), 10);
    }

    #[test]
    fn a_cut_through_a_vertex_gives_rhinos_pieces() {
        // Rhino 8, case B: the cut from (9, 1) to (15, 3) passes through the vertex (12, 2). Its
        // ends move to (10, 1) and (14, 3), and each piece has 7 points and 5 triangles.
        let cut = [[9.0, 1.0, 0.0], [15.0, 3.0, 0.0]];
        let pieces = grid_at(10.0, false)
            .split_with_polyline(&cut, false)
            .unwrap();
        assert_eq!(pieces.len(), 2);
        let upper = piece_with(&pieces, [14.0, 4.0]);
        let lower = piece_with(&pieces, [14.0, 0.0]);
        assert_points(
            upper,
            &[
                [10.0, 1.0],
                [12.0, 2.0],
                [14.0, 3.0],
                [14.0, 4.0],
                [12.0, 4.0],
                [10.0, 4.0],
                [10.0, 2.0],
            ],
        );
        assert_points(
            lower,
            &[
                [10.0, 1.0],
                [12.0, 2.0],
                [14.0, 3.0],
                [14.0, 2.0],
                [14.0, 0.0],
                [12.0, 0.0],
                [10.0, 0.0],
            ],
        );
        assert_eq!(upper.faces().count(), 5);
        assert_eq!(lower.faces().count(), 5);
    }

    #[test]
    fn a_cut_whose_ends_move_to_the_outline_gives_rhinos_pieces() {
        // Rhino 8, case D: the ends (29, 1) and (35, 2.5) move to (30, 1) and (34, 2.5). The
        // chord crosses the lower-left quad's shorter diagonal at (31.6, 1.6).
        let cut = [[29.0, 1.0, 0.0], [35.0, 2.5, 0.0]];
        let pieces = grid_at(30.0, false)
            .split_with_polyline(&cut, false)
            .unwrap();
        assert_eq!(pieces.len(), 2);
        let upper = piece_with(&pieces, [34.0, 4.0]);
        let lower = piece_with(&pieces, [34.0, 0.0]);
        assert_points(
            upper,
            &[
                [30.0, 1.0],
                [31.6, 1.6],
                [32.0, 1.75],
                [32.667, 2.0],
                [34.0, 2.5],
                [34.0, 4.0],
                [32.0, 4.0],
                [30.0, 4.0],
                [30.0, 2.0],
                [32.0, 2.0],
            ],
        );
        assert_points(
            lower,
            &[
                [30.0, 1.0],
                [31.6, 1.6],
                [32.0, 1.75],
                [32.667, 2.0],
                [34.0, 2.5],
                [30.0, 0.0],
                [32.0, 0.0],
                [34.0, 0.0],
                [34.0, 2.0],
            ],
        );
        assert_eq!(upper.faces().count(), 9);
        assert_eq!(lower.faces().count(), 7);
    }

    #[test]
    fn a_cut_across_quads_listed_from_bottom_right_follows_their_other_diagonal() {
        // Rhino 8, case E: the ends (39, 1) and (45, 2.5) move to (40, 1) and (44, 2.5). Equal
        // diagonals run from each quad's first corner to its third, here bottom-right to top-left.
        let cut = [[39.0, 1.0, 0.0], [45.0, 2.5, 0.0]];
        let pieces = grid_at(40.0, true)
            .split_with_polyline(&cut, false)
            .unwrap();
        assert_eq!(pieces.len(), 2);
        let upper = piece_with(&pieces, [44.0, 4.0]);
        let lower = piece_with(&pieces, [44.0, 0.0]);
        assert_points(
            lower,
            &[
                [40.0, 1.0],
                [40.727, 1.273],
                [42.0, 1.75],
                [42.182, 1.818],
                [42.667, 2.0],
                [43.636, 2.364],
                [44.0, 2.5],
                [40.0, 0.0],
                [42.0, 0.0],
                [44.0, 0.0],
                [44.0, 2.0],
            ],
        );
        assert_points(
            upper,
            &[
                [40.0, 1.0],
                [40.727, 1.273],
                [42.0, 1.75],
                [42.182, 1.818],
                [42.667, 2.0],
                [43.636, 2.364],
                [44.0, 2.5],
                [40.0, 2.0],
                [42.0, 2.0],
                [40.0, 4.0],
                [42.0, 4.0],
                [44.0, 4.0],
            ],
        );
        assert_eq!(lower.faces().count(), 9);
        assert_eq!(upper.faces().count(), 11);
    }

    #[test]
    fn a_cut_across_a_trapezoid_follows_its_shorter_diagonal() {
        // Rhino 8, case F: the diagonal from (64, 0) to (61, 2) is shorter than the other, and the
        // cut crosses it at (63.25, 0.5). Both ends lie on the outline already.
        let trapezoid = Mesh::new(
            vec![
                [60.0, 0.0, 0.0],
                [64.0, 0.0, 0.0],
                [65.0, 2.0, 0.0],
                [61.0, 2.0, 0.0],
            ],
            &[[0u32, 1, 2, 3]],
        )
        .unwrap();
        let cut = [[60.25, 0.5, 0.0], [64.25, 0.5, 0.0]];
        let pieces = trapezoid.split_with_polyline(&cut, false).unwrap();
        assert_eq!(pieces.len(), 2);
        let upper = piece_with(&pieces, [65.0, 2.0]);
        let lower = piece_with(&pieces, [64.0, 0.0]);
        assert_points(
            lower,
            &[
                [60.0, 0.0],
                [64.0, 0.0],
                [60.25, 0.5],
                [63.25, 0.5],
                [64.25, 0.5],
            ],
        );
        assert_points(
            upper,
            &[
                [60.25, 0.5],
                [63.25, 0.5],
                [64.25, 0.5],
                [65.0, 2.0],
                [61.0, 2.0],
            ],
        );
        assert_eq!(lower.faces().count(), 3);
        assert_eq!(upper.faces().count(), 3);
    }

    #[test]
    fn a_kite_is_split_along_its_shorter_diagonal() {
        // Rhino 8, case G: the kite's shorter diagonal, from (99, 0) to (101, 0), does not meet
        // the cut, which runs between two points on the outline. The lower piece keeps that
        // diagonal, and nothing is added at the Delaunay diagonal's crossing.
        let kite = Mesh::new(
            vec![
                [99.0, 0.0, 0.0],
                [100.0, -0.1, 0.0],
                [101.0, 0.0, 0.0],
                [100.0, 9.0, 0.0],
            ],
            &[[0u32, 1, 2, 3]],
        )
        .unwrap();
        let left = 99.0 + 0.5 / 9.0;
        let right = 101.0 - 0.5 / 9.0;
        let cut = [[left, 0.5, 0.0], [right, 0.5, 0.0]];
        let pieces = kite.split_with_polyline(&cut, false).unwrap();
        assert_eq!(pieces.len(), 2);
        let upper = piece_with(&pieces, [100.0, 9.0]);
        let lower = piece_with(&pieces, [99.0, 0.0]);
        assert_points(upper, &[[left, 0.5], [right, 0.5], [100.0, 9.0]]);
        assert_points(
            lower,
            &[
                [99.0, 0.0],
                [100.0, -0.1],
                [101.0, 0.0],
                [left, 0.5],
                [right, 0.5],
            ],
        );
        assert_eq!(upper.faces().count(), 1);
        assert_eq!(lower.faces().count(), 3);
    }

    #[test]
    fn a_quad_is_split_along_its_shorter_diagonal() {
        // A trapezoid: the diagonal from corner 1 to corner 3 (length sqrt 13) is shorter than
        // the one from corner 0 to corner 2 (sqrt 29).
        let trapezoid: Vec<Point> = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [5.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
        ];
        assert_eq!(
            halve_quads(&trapezoid, vec![vec![0, 1, 2, 3]]),
            vec![vec![0, 1, 3], vec![1, 2, 3]]
        );
        // A square: both diagonals are equal, so the one from corner 0 to corner 2.
        let square: Vec<Point> = vec![
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [2.0, 2.0, 0.0],
            [0.0, 2.0, 0.0],
        ];
        assert_eq!(
            halve_quads(&square, vec![vec![0, 1, 2, 3]]),
            vec![vec![0, 1, 2], vec![0, 2, 3]]
        );
    }

    #[test]
    fn the_pieces_keep_all_the_area() {
        let cut = [[-1.0, 3.0, 0.0], [5.0, 3.0, 0.0]];
        let pieces = grid().split_with_polyline(&cut, false).unwrap();
        let total: f64 = pieces.iter().map(area).sum();
        assert!((total - 16.0).abs() < 1e-9, "{total}");
    }

    #[test]
    fn a_line_that_misses_the_grid_cuts_nothing() {
        let cut = [[-1.0, 10.0, 0.0], [5.0, 10.0, 0.0]];
        assert!(matches!(
            grid().split_with_polyline(&cut, false),
            Err(crate::SplitCurveError::NoCut)
        ));
    }

    #[test]
    fn a_curve_off_the_mesh_plane_is_refused() {
        let cut = [[-1.0, 3.0, 1.0], [5.0, 3.0, 1.0]];
        assert!(matches!(
            grid().split_with_polyline(&cut, false),
            Err(crate::SplitCurveError::OffPlane)
        ));
    }

    #[test]
    fn a_curve_ending_inside_is_refused() {
        // The end (1, 3) lies on the grid's inner diagonal, not on the outline.
        let cut = [[-1.0, 3.0, 0.0], [1.0, 3.0, 0.0]];
        assert!(matches!(
            grid().split_with_polyline(&cut, false),
            Err(crate::SplitCurveError::Dangling)
        ));
    }
}
