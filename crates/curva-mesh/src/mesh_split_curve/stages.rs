//! The stages of SplitMeshWithCurve, as the module notes of `super` describe them: the mesh laid
//! flat in its plane, the cut in that plane, where the cut crosses the mesh, and the pieces it makes.
//! Each stage takes the one before it and fails the same way the whole does.

use super::{
    Edge, Frame, Hit, Item, P2, SplitCurveError, cross2, find, inside_loop, key, lerp,
    near_segment, nearest_outline, norm, norm_2, on_mesh, split_loop, sub,
};
use crate::triangulate::ear_clip;
use crate::{Mesh, Point};
use std::collections::{HashMap, HashSet};

/// The tolerance, in parameter units, for a cut point to sit on an end of its segment or of an edge.
const EPS: f64 = 1e-9;

/// The cut's crossings with each edge of the mesh, by the edge's two corners: the position along
/// the edge, and the vertex put there.
pub(super) type OnEdge = HashMap<(u32, u32), Vec<(f64, u32)>>;

/// The mesh laid flat in its plane, with what the cut needs to know about it.
pub(super) struct Plane {
    vertices: Vec<Point>,
    faces: Vec<Vec<u32>>,
    frame: Frame,
    /// How far a point may be from the plane, or from an edge, and still count as on it.
    tol: f64,
    edges: Vec<Edge>,
    on_outline_vertex: Vec<bool>,
    loops2: Vec<Vec<P2>>,
}

impl Plane {
    /// The mesh's edges in the plane, in a fixed order; an edge with one face is on the outline.
    pub(super) fn new(vertices: Vec<Point>, faces: Vec<Vec<u32>>, frame: Frame) -> Self {
        let extent = 1.0
            + vertices
                .iter()
                .map(|&p| norm(sub(p, frame.origin)))
                .fold(0.0_f64, f64::max);
        let tol = 1e-9 * extent;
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
        Self {
            vertices,
            faces,
            frame,
            tol,
            edges,
            on_outline_vertex,
            loops2,
        }
    }
}

/// The cut in the plane: its points in 3D and in the plane, and its segments.
pub(super) struct Cut {
    closed: bool,
    /// The cut's points in 3D; an open cut's end that was off the mesh is moved onto its outline.
    curve3: Vec<Point>,
    /// The same points in the plane.
    curve2: Vec<P2>,
    /// The segments between consecutive points; a closed cut has one more, back to its start.
    segments: Vec<(usize, usize)>,
}

impl Cut {
    /// The cut from `curve`. An open cut's end that lies off the mesh moves to the nearest point
    /// of the mesh's outline, and the cut runs between the moved ends.
    pub(super) fn new(curve: &[Point], closed: bool, plane: &Plane) -> Self {
        let n = curve.len();
        let mut curve3: Vec<Point> = curve.to_vec();
        let mut curve2: Vec<P2> = curve.iter().map(|&p| plane.frame.project(p)).collect();
        if !closed {
            for k in [0, n - 1] {
                if on_mesh(curve2[k], &plane.loops2, &plane.edges, plane.tol) {
                    continue;
                }
                if let Some((i, s)) = nearest_outline(curve2[k], &plane.edges) {
                    let e = &plane.edges[i];
                    curve3[k] = lerp(
                        plane.vertices[e.lo as usize],
                        plane.vertices[e.hi as usize],
                        s,
                    );
                    curve2[k] = plane.frame.project(curve3[k]);
                }
            }
        }
        let mut segments: Vec<(usize, usize)> = (0..n - 1).map(|k| (k, k + 1)).collect();
        if closed {
            segments.push((n - 1, 0));
        }
        Self {
            closed,
            curve3,
            curve2,
            segments,
        }
    }

    /// Whether a hit at `t` on segment `seg` is one of an open cut's two ends.
    fn at_end(&self, seg: usize, t: f64) -> bool {
        let last = self.segments.len() - 1;
        !self.closed && ((seg == 0 && t <= EPS) || (seg == last && t >= 1.0 - EPS))
    }

    /// Where the cut meets the edges of the mesh: each edge it crosses gets a new vertex, added to
    /// `out_vertices`, and the crossing is a hit and is recorded along its edge.
    pub(super) fn crossings(
        &self,
        plane: &Plane,
        out_vertices: &mut Vec<Point>,
    ) -> Result<(Vec<Hit>, OnEdge), SplitCurveError> {
        let mut hits: Vec<Hit> = Vec::new();
        let mut on_edge: OnEdge = HashMap::new();
        for e in &plane.edges {
            let (a3, b3) = (plane.vertices[e.lo as usize], plane.vertices[e.hi as usize]);
            let ev = [e.b2[0] - e.a2[0], e.b2[1] - e.a2[1]];
            for (si, &(k0, k1)) in self.segments.iter().enumerate() {
                let p2 = self.curve2[k0];
                let r = [self.curve2[k1][0] - p2[0], self.curve2[k1][1] - p2[1]];
                let denom = cross2(r, ev);
                if denom.abs() <= 1e-12 * (norm_2(r) * norm_2(ev)).max(1e-300) {
                    continue;
                }
                let w = [e.a2[0] - p2[0], e.a2[1] - p2[1]];
                let t = cross2(w, ev) / denom;
                let u = cross2(w, r) / denom;
                if t < -EPS || t > 1.0 + EPS || u < -EPS || u > 1.0 + EPS {
                    continue;
                }
                if u <= EPS || u >= 1.0 - EPS {
                    // At one of the edge's vertices: the vertex pass finds it.
                    continue;
                }
                let t = t.clamp(0.0, 1.0);
                if (t <= EPS || t >= 1.0 - EPS) && !(e.outline && self.at_end(si, t)) {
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
        Ok((hits, on_edge))
    }

    /// Where the cut passes through a vertex of the mesh, that vertex is used as it is: a hit.
    pub(super) fn pass_through_vertices(
        &self,
        plane: &Plane,
        hits: &mut Vec<Hit>,
    ) -> Result<(), SplitCurveError> {
        for (vi, &pv3) in plane.vertices.iter().enumerate() {
            let pv2 = plane.frame.project(pv3);
            for (si, &(k0, k1)) in self.segments.iter().enumerate() {
                let p2 = self.curve2[k0];
                let r = [self.curve2[k1][0] - p2[0], self.curve2[k1][1] - p2[1]];
                let len2 = r[0] * r[0] + r[1] * r[1];
                if len2 <= 0.0 {
                    continue;
                }
                let w = [pv2[0] - p2[0], pv2[1] - p2[1]];
                let t = (w[0] * r[0] + w[1] * r[1]) / len2;
                let off = cross2(r, w).abs() / len2.sqrt();
                if off > plane.tol || t < -EPS || t > 1.0 + EPS {
                    continue;
                }
                let t = t.clamp(0.0, 1.0);
                if (t <= EPS || t >= 1.0 - EPS)
                    && !(plane.on_outline_vertex[vi] && self.at_end(si, t))
                {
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
        Ok(())
    }

    /// The cut as items, in order: its start, then each hit and the curve's own points, with its
    /// end.
    pub(super) fn items(&self, hits: &[Hit]) -> Vec<Item> {
        let last = self.segments.len() - 1;
        let mut items: Vec<Item> = Vec::new();
        match hits.iter().find(|h| h.seg == 0 && h.t <= EPS) {
            Some(h) => items.push(Item {
                pos2: h.pos2,
                pos3: h.pos3,
                cross: Some(h.id),
            }),
            None => items.push(Item {
                pos2: self.curve2[0],
                pos3: self.curve3[0],
                cross: None,
            }),
        }
        for (si, &(_, k1)) in self.segments.iter().enumerate() {
            for h in hits
                .iter()
                .filter(|h| h.seg == si && h.t > EPS && h.t < 1.0 - EPS)
            {
                items.push(Item {
                    pos2: h.pos2,
                    pos3: h.pos3,
                    cross: Some(h.id),
                });
            }
            match hits.iter().find(|h| h.seg == si && h.t >= 1.0 - EPS) {
                Some(h) if si == last => items.push(Item {
                    pos2: h.pos2,
                    pos3: h.pos3,
                    cross: Some(h.id),
                }),
                _ => items.push(Item {
                    pos2: self.curve2[k1],
                    pos3: self.curve3[k1],
                    cross: None,
                }),
            }
        }
        items
    }
}

/// The face each stretch between two items lies in, by its index in `plane.loops2`, or none. A
/// stretch along the outline is outside (it cuts nothing); one along an inner edge is refused, as
/// the cut would lie on the edge.
pub(super) fn stretches(
    plane: &Plane,
    items: &[Item],
) -> Result<Vec<Option<usize>>, SplitCurveError> {
    let mut stretch: Vec<Option<usize>> = Vec::with_capacity(items.len() - 1);
    for pair in items.windows(2) {
        let mid = [
            (pair[0].pos2[0] + pair[1].pos2[0]) / 2.0,
            (pair[0].pos2[1] + pair[1].pos2[1]) / 2.0,
        ];
        let mut along_outline = false;
        for e in &plane.edges {
            if near_segment(mid, e.a2, e.b2).0 <= plane.tol {
                if !e.outline {
                    return Err(SplitCurveError::Dangling);
                }
                along_outline = true;
            }
        }
        stretch.push(if along_outline {
            None
        } else {
            plane.loops2.iter().position(|l| inside_loop(mid, l))
        });
    }
    Ok(stretch)
}

/// The runs of the cut inside the mesh, each from one hit to the next within one face: the face,
/// and the items along the run.
pub(super) fn cut_paths(
    stretch: &[Option<usize>],
    items: &[Item],
) -> Result<Vec<(usize, Vec<usize>)>, SplitCurveError> {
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
    Ok(paths)
}

/// Each path as its face and its vertices, and every vertex any path uses.
pub(super) type PathVertices = (Vec<(usize, Vec<u32>)>, HashSet<u32>);

/// The cut's own points inside the mesh become vertices where a path uses them. Returns each path
/// as its face and its vertices, and every vertex a path uses.
pub(super) fn path_vertices(
    paths: Vec<(usize, Vec<usize>)>,
    items: &[Item],
    out_vertices: &mut Vec<Point>,
) -> Result<PathVertices, SplitCurveError> {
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
    Ok((path_ids, used))
}

/// Each face as a loop of its corners, with the points on its edges that the cut uses, then cut
/// along its pieces of the cut. Each face is a list of loops; a piece of the cut splits one loop
/// into two.
pub(super) fn cut_faces(
    plane: &Plane,
    on_edge: &OnEdge,
    used: &HashSet<u32>,
    path_ids: &[(usize, Vec<u32>)],
) -> Result<Vec<Vec<Vec<u32>>>, SplitCurveError> {
    let mut polys: Vec<Vec<Vec<u32>>> = plane
        .faces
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
    for (f, ids) in path_ids {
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
        let (a, b) = split_loop(&poly, start, end, interior).ok_or(SplitCurveError::Dangling)?;
        polys[*f].push(a);
        polys[*f].push(b);
    }
    Ok(polys)
}

/// Every region of the cut's faces filled with triangles, by ear clipping.
pub(super) fn fill_regions(polys: &[Vec<Vec<u32>>], out_vertices: &[Point]) -> Vec<[u32; 3]> {
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for face_polys in polys {
        for poly in face_polys {
            let corners: Vec<Point> = poly.iter().map(|&v| out_vertices[v as usize]).collect();
            for t in ear_clip(&corners) {
                triangles.push([poly[t[0]], poly[t[1]], poly[t[2]]]);
            }
        }
    }
    triangles
}

/// The pieces of the mesh: triangles joined across every edge the cut does not use. Each piece
/// comes in the order its first triangle does.
pub(super) fn join_pieces(
    triangles: &[[u32; 3]],
    path_ids: &[(usize, Vec<u32>)],
) -> Vec<Vec<[u32; 3]>> {
    let mut cut: HashSet<(u32, u32)> = HashSet::new();
    for (_, ids) in path_ids {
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
    order
        .into_iter()
        .filter_map(|root| groups.remove(&root))
        .collect()
}

/// Each piece made into a mesh of its own, its corners numbered from 0 in the order they appear.
pub(super) fn piece_meshes(
    groups: &[Vec<[u32; 3]>],
    out_vertices: &[Point],
) -> Result<Vec<Mesh>, SplitCurveError> {
    let mut pieces: Vec<Mesh> = Vec::with_capacity(groups.len());
    for tris in groups {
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
