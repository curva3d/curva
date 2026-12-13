//! Rhino 8's `WeldEdge` and `WeldVertices` for meshes (#847). On a mesh, `RemoveCrease` is
//! WeldEdge and `Crease` is UnweldEdge with ModifyNormals (`mesh_unweld.rs`).
//!
//! Measured in Rhino 8 on 6 December 2026 on grids, folds, rows and fans of faces apart, a tilted
//! grid and Rhino's mesh box. The mesh points and edges were picked with RhinoCommon, then the
//! command was run and Enter pressed. `-WeldEdge` asks "Select edges" and `-WeldVertices` asks
//! "Select mesh or SubD vertices to weld"; neither has options.
//!
//! WeldEdge:
//! - The picked edges are worked one at a time in topology order (by the places at their ends,
//!   lower first), whatever order they were picked in. An edge without two faces is left alone.
//! - Of an edge's two faces, the later one takes the earlier one's points at the edge's two
//!   places, and no other face changes. So welding two of the three edges at a corner of the box
//!   leaves the third side's point there apart, and a later edge can part what an earlier one
//!   joined.
//! - Where the two points differed, both take the sum of their normals made one unit long. An
//!   edge already welded changes nothing.
//! - Points no face uses go; the rest keep their old order.
//!
//! WeldVertices:
//! - A picked point welds its whole place: every point there counts as picked.
//! - Rhino goes round the place's edges in turn (openNURBS's `SortEdges`). From each edge it
//!   takes the face that leaves the place by it, and goes on to the edge that face comes in by.
//!   Round a border point it starts at the border edge whose face leaves by it. Round an inner
//!   point it starts at the lowest edge when that edge's lower face leaves by it, and at the next
//!   edge otherwise.
//! - The faces come in that order. Round an inner point, the face the first edge comes in by
//!   comes first. Along each edge with two faces both ends join, and the face that comes first
//!   keeps its points (a point kept before stays kept).
//! - Each join averages the normals (their sum made one unit long), so the place leans to the
//!   later faces. The far end of the edge that closes the ring round an inner point is the
//!   exception: there the kept point keeps its own normal.
//! - Points no face uses go; the rest keep their old order.
//!
//! Texture coordinates and colours are averaged as the normals are, as Weld averages them; that
//! was not measured for these two commands. Also not measured:
//! - the order of several picked places (taken lowest first, which is how the measured picks
//!   went);
//! - places whose faces do not make one ring or fan: an edge with more than two faces, faces
//!   turned against each other, or fans touching at a point. There the faces join along each
//!   edge at the place, and the earlier face keeps its points.

use crate::weld_angle::{Mix, Welding, face_normals};
use crate::{Mesh, MeshError};
use std::collections::{BTreeMap, BTreeSet};

/// An edge by its ends' places, lower first.
type Key = (u32, u32);

fn key(a: u32, b: u32) -> Key {
    (a.min(b), a.max(b))
}

impl Mesh {
    /// The picked edges welded, as Rhino's `WeldEdge` on meshes (see the module notes). Along
    /// each edge the later face takes the earlier one's points. Points that differed share the
    /// average of their normals, texture coordinates and colours. Edges are given by their end
    /// points; points at one place count as one. A mesh whose picked edges are welded already
    /// comes back as it was.
    ///
    /// # Errors
    /// When no picked edge has two faces, or the welded faces do not make a mesh.
    pub fn with_edges_welded(&self, edges: &[[u32; 2]]) -> Result<Self, MeshError> {
        // CUSTOM MESH OPERATION: weld-picked-edges
        let places = Places::new(self);
        let picked: BTreeSet<Key> = edges
            .iter()
            .filter_map(|&edge| places.inner_edge(edge))
            .collect();
        if picked.is_empty() {
            return Err(MeshError::UnusableEdge {
                edge: edges.first().copied().unwrap_or([0, 0]),
            });
        }
        let mut welding = Welding::new(self, &face_normals(self));
        let mut on = self.corners().to_vec();
        let mut changed = false;
        for edge in &picked {
            let (f, g) = (places.faces_on[edge][0], places.faces_on[edge][1]);
            for p in [edge.0, edge.1] {
                let (Some(cf), Some(cg)) = (places.corner(f, p), places.corner(g, p)) else {
                    continue;
                };
                let (x, y) = (on[cf], on[cg]);
                if x != y {
                    on[cg] = x;
                    welding.share(x, y);
                    changed = true;
                }
            }
        }
        if !changed {
            return Ok(self.clone());
        }
        Ok(welding.finish_on(self, &on)?.0)
    }

    /// The picked points welded, as Rhino's `WeldVertices` on meshes (see the module notes).
    /// Round each picked place the faces join along their edges there, both ends of each edge,
    /// in Rhino's order round the place, averaging normals, texture coordinates and colours.
    /// Points at one place count as one. A mesh with nothing to join comes back as it was.
    ///
    /// # Errors
    /// When the welded faces do not make a mesh.
    pub fn with_vertices_welded(&self, points: &[u32]) -> Result<Self, MeshError> {
        // CUSTOM MESH OPERATION: weld-picked-vertices
        let places = Places::new(self);
        let picked: BTreeSet<u32> = points
            .iter()
            .filter_map(|&v| places.place.get(v as usize).copied())
            .collect();
        let mut welding = Welding::new(self, &face_normals(self));
        let mut joined = false;
        for &p in &picked {
            joined |= match places.round(p) {
                Some(round) => places.weld_round(&mut welding, p, &round),
                None => places.weld_each_edge(&mut welding, p),
            };
        }
        if !joined {
            return Ok(self.clone());
        }
        Ok(welding.finish(self)?.0)
    }
}

/// A mesh seen by place: points at one place count as one.
struct Places<'a> {
    mesh: &'a Mesh,
    /// Each point's place.
    place: Vec<u32>,
    /// Each face's places, in its order.
    rings: Vec<Vec<u32>>,
    /// The faces on each edge, in face order.
    faces_on: BTreeMap<Key, Vec<usize>>,
    /// The faces at each place, in face order.
    faces_at: Vec<Vec<usize>>,
}

/// The edges round a place in Rhino's order and the faces between them.
struct Round {
    /// The edges, by the place at their far end.
    edges: Vec<u32>,
    /// The faces, in the order that decides which keeps its points.
    faces: Vec<usize>,
    /// Whether the faces go all the way round.
    closed: bool,
}

impl<'a> Places<'a> {
    fn new(mesh: &'a Mesh) -> Self {
        let place = mesh.places();
        let rings: Vec<Vec<u32>> = mesh
            .faces()
            .map(|ring| ring.iter().map(|&v| place[v as usize]).collect())
            .collect();
        let mut faces_on: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
        let mut faces_at = vec![Vec::new(); mesh.vertex_count()];
        for (f, ring) in rings.iter().enumerate() {
            for (k, &a) in ring.iter().enumerate() {
                let b = ring[(k + 1) % ring.len()];
                if a != b {
                    faces_on.entry(key(a, b)).or_default().push(f);
                }
                let at: &mut Vec<usize> = &mut faces_at[a as usize];
                if at.last() != Some(&f) {
                    at.push(f);
                }
            }
        }
        Self {
            mesh,
            place,
            rings,
            faces_on,
            faces_at,
        }
    }

    /// The edge between two points, by place, when it has two faces.
    fn inner_edge(&self, [a, b]: [u32; 2]) -> Option<Key> {
        let edge = key(*self.place.get(a as usize)?, *self.place.get(b as usize)?);
        (self.faces_on.get(&edge)?.len() == 2).then_some(edge)
    }

    /// Face `f`'s corner at place `p`, as an index into the mesh's corners.
    fn corner(&self, f: usize, p: u32) -> Option<usize> {
        let k = self.rings[f].iter().position(|&q| q == p)?;
        Some(self.mesh.face_range(f).start + k)
    }

    /// The point face `f` uses at place `p`.
    fn point(&self, f: usize, p: u32) -> Option<u32> {
        self.corner(f, p).map(|c| self.mesh.corners()[c])
    }

    /// The edges and faces round place `p` in Rhino's order (see the module notes); `None`
    /// where its faces do not make one ring or fan.
    fn round(&self, p: u32) -> Option<Round> {
        // Each face round p by the edge it leaves p by and the edge it comes in by.
        let (mut leaves, mut enters) = (BTreeMap::new(), BTreeMap::new());
        let mut comes_from = BTreeMap::new();
        let faces = &self.faces_at[p as usize];
        for &f in faces {
            let ring = &self.rings[f];
            let n = ring.len();
            let mut at = (0..n).filter(|&k| ring[k] == p);
            let (Some(k), None) = (at.next(), at.next()) else {
                return None;
            };
            let (from, to) = (ring[(k + n - 1) % n], ring[(k + 1) % n]);
            if from == to || leaves.insert(to, f).is_some() || enters.insert(from, f).is_some() {
                return None;
            }
            comes_from.insert(f, from);
        }
        let mut borders = leaves.keys().filter(|q| !enters.contains_key(q));
        let start = match (borders.next(), borders.next()) {
            (Some(&q), None) => q,
            (None, None) => {
                let (&lowest, &leaving) = leaves.iter().next()?;
                let lower = *self.faces_on.get(&key(p, lowest))?.first()?;
                if leaving == lower {
                    lowest
                } else {
                    comes_from[&leaving]
                }
            }
            _ => return None,
        };
        let mut round = Round {
            edges: vec![start],
            faces: Vec::new(),
            closed: false,
        };
        while let Some(&f) = leaves.get(round.edges.last()?) {
            round.faces.push(f);
            let next = comes_from[&f];
            if next == start || round.faces.len() > faces.len() {
                round.closed = next == start;
                break;
            }
            round.edges.push(next);
        }
        if round.faces.len() != faces.len() {
            return None;
        }
        if round.closed {
            // The face the first edge comes in by comes first.
            round.faces.rotate_right(1);
        }
        Some(round)
    }

    /// Joins the faces round place `p` along `round`; whether anything joined.
    fn weld_round(&self, welding: &mut Welding, p: u32, round: &Round) -> bool {
        let rank = |f: usize| round.faces.iter().position(|&g| g == f);
        let mut joined = false;
        for (i, &q) in round.edges.iter().enumerate() {
            let Some(&[f, g]) = self.faces_on.get(&key(p, q)).map(Vec::as_slice) else {
                continue;
            };
            let (first, then) = if rank(f) <= rank(g) { (f, g) } else { (g, f) };
            let closing = round.closed && i + 1 == round.edges.len();
            let far = if closing { Mix::Kept } else { Mix::Average };
            for (end, mix) in [(p, Mix::Average), (q, far)] {
                if let (Some(x), Some(y)) = (self.point(first, end), self.point(then, end)) {
                    joined |= welding.join(x, y, true, mix);
                }
            }
        }
        joined
    }

    /// Joins the faces at place `p` along each of its edges in turn, the earlier face keeping
    /// its points: for places whose faces do not make one ring or fan (not measured in Rhino).
    fn weld_each_edge(&self, welding: &mut Welding, p: u32) -> bool {
        let edges: BTreeSet<Key> = self.faces_at[p as usize]
            .iter()
            .flat_map(|&f| {
                let ring = &self.rings[f];
                let n = ring.len();
                (0..n)
                    .filter(move |&k| ring[k] == p)
                    .flat_map(move |k| [ring[(k + n - 1) % n], ring[(k + 1) % n]])
            })
            .filter(|&q| q != p)
            .map(|q| key(p, q))
            .collect();
        let mut joined = false;
        for edge in &edges {
            let Some((&first, rest)) = self.faces_on[edge].split_first() else {
                continue;
            };
            for &then in rest {
                for end in [edge.0, edge.1] {
                    if let (Some(x), Some(y)) = (self.point(first, end), self.point(then, end)) {
                        joined |= welding.join(x, y, true, Mix::Average);
                    }
                }
            }
        }
        joined
    }
}

#[cfg(test)]
#[path = "weld_picked_tests.rs"]
mod tests;
