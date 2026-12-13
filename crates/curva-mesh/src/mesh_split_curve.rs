//! Rhino 8's SplitMeshWithCurve, as far as Curva does it. Rhino's raw output for a 2 × 2 quad grid
//! cut at y = 3 is in `C:\curva-scratch\mesh\item26-splitmeshwithcurve-raw.txt`; the diagonal tests
//! are in `item26-splitmeshwithcurve-hypothesis-raw.txt` (both 13 December 2026).
//!
//! The mesh must be flat and the curve must lie in its plane. Each quad is first split into two
//! triangles along its shorter diagonal (where the two are equal, from its first corner to its
//! third), as Rhino splits it before a cut. Where the curve crosses an edge, a vertex is put on the
//! edge. Each face is then cut along the pieces of the curve inside it, every resulting region is
//! filled with triangles (ear clipping), and triangles are grouped into pieces across every edge
//! the curve does not cut. Each piece is returned as a mesh of its own.
//!
//! On the grid above this gives 6 and 10 triangles (8 and 11 vertices), as Rhino does. Rhino moves
//! the ends of a cut that lie outside the mesh to the nearest boundary point and runs the cut
//! between them; this follows the curve's own line, so an angled cut lands in other places. The
//! curve must cross the mesh from edge to edge: one that ends inside, or passes through a vertex,
//! is refused with [`SplitCurveError::Dangling`].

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
    /// The curve ends inside the mesh, or passes through a vertex or along an edge.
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
            Self::Dangling => write!(f, "the curve must cross the mesh from edge to edge"),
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
fn split_loop(poly: &[u32], start: u32, end: u32, interior: &[u32]) -> Option<(Vec<u32>, Vec<u32>)> {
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

/// A point along the curve, with the vertex it becomes if it is a crossing.
struct Item {
    pos2: P2,
    pos3: Point,
    cross: Option<u32>,
}

impl Mesh {
    /// The pieces of this mesh cut along `curve` (its points, closed or not), each a mesh of its
    /// own (see the module notes).
    ///
    /// # Errors
    /// Not flat, not in its plane, not crossing it, or ending or passing through it at a vertex or
    /// along an edge.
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
        let curve2: Vec<P2> = curve.iter().map(|&p| frame.project(p)).collect();
        let mut segments: Vec<(usize, usize)> = (0..n - 1).map(|k| (k, k + 1)).collect();
        if closed {
            segments.push((n - 1, 0));
        }
        let eps = 1e-9;

        // Where the curve crosses each mesh edge, with a new vertex there.
        let mut edges: Vec<(u32, u32)> = Vec::new();
        let mut seen = HashSet::new();
        for face in &faces {
            for k in 0..face.len() {
                let e = key(face[k], face[(k + 1) % face.len()]);
                if seen.insert(e) {
                    edges.push(e);
                }
            }
        }
        let mut out_vertices = vertices.clone();
        let mut crossings: Vec<(usize, f64, u32, P2, Point)> = Vec::new();
        let mut on_edge: HashMap<(u32, u32), Vec<(f64, u32)>> = HashMap::new();
        for &(lo, hi) in &edges {
            let a3 = vertices[lo as usize];
            let b3 = vertices[hi as usize];
            let a2 = frame.project(a3);
            let b2 = frame.project(b3);
            let e = [b2[0] - a2[0], b2[1] - a2[1]];
            for (si, &(k0, k1)) in segments.iter().enumerate() {
                let p2 = curve2[k0];
                let q2 = curve2[k1];
                let r = [q2[0] - p2[0], q2[1] - p2[1]];
                let denom = cross2(r, e);
                if denom.abs() <= 1e-12 * (norm_2(r) * norm_2(e)).max(1e-300) {
                    continue;
                }
                let w = [a2[0] - p2[0], a2[1] - p2[1]];
                let t = cross2(w, e) / denom;
                let u = cross2(w, r) / denom;
                if t < -eps || t > 1.0 + eps || u < -eps || u > 1.0 + eps {
                    continue;
                }
                let on_vertex = u <= eps || u >= 1.0 - eps;
                let on_curve_vertex = t <= eps || t >= 1.0 - eps;
                if on_vertex || on_curve_vertex {
                    return Err(SplitCurveError::Dangling);
                }
                let point3 = lerp(a3, b3, u);
                let id = u32::try_from(out_vertices.len()).map_err(|_| SplitCurveError::Dangling)?;
                out_vertices.push(point3);
                let pos2 = [p2[0] + t * r[0], p2[1] + t * r[1]];
                crossings.push((si, t, id, pos2, point3));
                on_edge.entry((lo, hi)).or_default().push((u, id));
            }
        }
        if crossings.is_empty() {
            return Err(SplitCurveError::NoCut);
        }
        for list in on_edge.values_mut() {
            list.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        crossings.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap_or(std::cmp::Ordering::Equal));

        // The curve as items: its vertices and crossings, in order.
        let mut items: Vec<Item> = vec![Item {
            pos2: curve2[0],
            pos3: curve[0],
            cross: None,
        }];
        for (si, &(_, k1)) in segments.iter().enumerate() {
            for &(_, _, id, pos2, pos3) in crossings.iter().filter(|c| c.0 == si) {
                items.push(Item {
                    pos2,
                    pos3,
                    cross: Some(id),
                });
            }
            let last = items.last().map(|i| i.pos2);
            let next = curve2[k1];
            let same = last.is_some_and(|l| (l[0] - next[0]).hypot(l[1] - next[1]) <= eps);
            if !same {
                items.push(Item {
                    pos2: next,
                    pos3: curve[k1],
                    cross: None,
                });
            }
        }

        // Which face each stretch between two items lies in; none where it is outside the mesh.
        let loops2: Vec<Vec<P2>> = faces
            .iter()
            .map(|f| f.iter().map(|&v| frame.project(vertices[v as usize])).collect())
            .collect();
        let stretch: Vec<Option<usize>> = (0..items.len() - 1)
            .map(|i| {
                let (a, b) = (items[i].pos2, items[i + 1].pos2);
                let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                loops2.iter().position(|l| inside_loop(mid, l))
            })
            .collect();

        // The runs of the curve inside the mesh, cut face by face, each from one crossing to the next.
        let mut paths: Vec<(usize, Vec<usize>)> = Vec::new();
        let mut open: Option<(usize, Vec<usize>)> = None;
        for (i, face) in stretch.iter().enumerate() {
            match face {
                None => {
                    if open.is_some() {
                        return Err(SplitCurveError::Dangling);
                    }
                }
                Some(f) => {
                    if let Some((pf, idx)) = open.as_mut() {
                        if *pf != *f {
                            return Err(SplitCurveError::Dangling);
                        }
                        idx.push(i + 1);
                    } else {
                        if items[i].cross.is_none() {
                            return Err(SplitCurveError::Dangling);
                        }
                        open = Some((*f, vec![i, i + 1]));
                    }
                    if items[i + 1].cross.is_some() {
                        if let Some(done) = open.take() {
                            paths.push(done);
                        }
                    }
                }
            }
        }
        if open.is_some() {
            return Err(SplitCurveError::Dangling);
        }

        // Vertices for the curve's own points inside the mesh, made only where a path uses them.
        let mut item_vertex: HashMap<usize, u32> = HashMap::new();
        let mut path_ids: Vec<(usize, Vec<u32>)> = Vec::new();
        for (f, idx) in paths {
            let mut ids = Vec::with_capacity(idx.len());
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

        // Each face as a loop with its crossings in, then cut along its pieces of the curve.
        let mut polys: Vec<Vec<Vec<u32>>> = faces
            .iter()
            .map(|face| {
                let mut out = Vec::with_capacity(face.len());
                for k in 0..face.len() {
                    let (a, b) = (face[k], face[(k + 1) % face.len()]);
                    out.push(a);
                    if let Some(list) = on_edge.get(&key(a, b)) {
                        if a < b {
                            out.extend(list.iter().map(|&(_, id)| id));
                        } else {
                            out.extend(list.iter().rev().map(|&(_, id)| id));
                        }
                    }
                }
                vec![out]
            })
            .collect();
        for (f, ids) in &path_ids {
            let start = ids[0];
            let end = ids[ids.len() - 1];
            if start == end {
                return Err(SplitCurveError::Dangling);
            }
            let interior = &ids[1..ids.len() - 1];
            let k = polys[*f]
                .iter()
                .position(|poly| poly.contains(&start) && poly.contains(&end))
                .ok_or(SplitCurveError::Dangling)?;
            let poly = polys[*f].swap_remove(k);
            let (a, b) = split_loop(&poly, start, end, interior).ok_or(SplitCurveError::Dangling)?;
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

        // Pieces: triangles joined across every edge the curve does not cut.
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
        let mut pieces = Vec::with_capacity(order.len());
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

fn norm_2(a: P2) -> f64 {
    a[0].hypot(a[1])
}

#[cfg(test)]
mod tests {
    use super::halve_quads;
    use crate::{Mesh, Point};

    /// A 2 × 2 grid of quads on (0..4, 0..4), cells 2.0.
    fn grid() -> Mesh {
        let mut vertices: Vec<Point> = Vec::new();
        for j in 0..3 {
            for i in 0..3 {
                vertices.push([i as f64 * 2.0, j as f64 * 2.0, 0.0]);
            }
        }
        let mut faces: Vec<[u32; 4]> = Vec::new();
        for j in 0..2_u32 {
            for i in 0..2_u32 {
                let a = j * 3 + i;
                faces.push([a, a + 1, a + 4, a + 3]);
            }
        }
        Mesh::new(vertices, faces.as_slice()).unwrap()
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
    fn a_quad_is_split_along_its_shorter_diagonal() {
        // A trapezoid: the diagonal from corner 1 to corner 3 (length sqrt 13) is shorter than
        // the one from corner 0 to corner 2 (sqrt 29).
        let trapezoid: Vec<Point> =
            vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [5.0, 2.0, 0.0], [1.0, 2.0, 0.0]];
        assert_eq!(
            halve_quads(&trapezoid, vec![vec![0, 1, 2, 3]]),
            vec![vec![0, 1, 3], vec![1, 2, 3]]
        );
        // A square: both diagonals are equal, so the one from corner 0 to corner 2.
        let square: Vec<Point> =
            vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 2.0, 0.0], [0.0, 2.0, 0.0]];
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
        let cut = [[-1.0, 3.0, 0.0], [1.0, 3.0, 0.0]];
        assert!(matches!(
            grid().split_with_polyline(&cut, false),
            Err(crate::SplitCurveError::Dangling)
        ));
    }
}
