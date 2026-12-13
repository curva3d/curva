//! Rhino 8's `MeshSplit`, as measured on 7 December 2026 (#847): a mesh cut into pieces along
//! where other meshes cut it.
//!
//! Each of the mesh's faces is split into triangles as Curva draws them (quads along their shorter
//! diagonal, as Rhino split them). The cuts on each triangle are where `MeshIntersect` finds the
//! cutters crossing it (`mesh_split_cuts.rs`), its new points where an edge of one goes through the
//! other: so a cutter's diagonals cut too, as in Rhino. Every face a cut runs across or along is
//! redone (S4): each of its triangles is divided along its cuts (`mesh_split_divide.rs`), and the
//! faces and parts of faces fall into pieces between the cuts (`mesh_split_pieces.rs`). Points
//! nearer each other than the tolerance are one point. A point on an edge two faces share is one
//! point in both, so a welded mesh's pieces stay welded along the cut (U1), and an unwelded mesh's
//! faces each get their own.
//!
//! A piece's points are the mesh's own, in their order, then the new ones, numbered cut face by cut
//! face, triangle by triangle, along each run of cuts from where it starts, which is the order
//! Rhino 8 gave them where a flat cutter crossed a flat mesh (S2, D1, A1, M1). Its faces are those
//! not cut, in their order, then the parts of the cut faces, in the faces' order.
//!
//! Where Curva differs: Rhino's pieces come in no order found; Curva's come in the order of their
//! first faces. Rhino numbered new points in other orders in some cases (S1, D2, U1). Rhino's n-gons
//! start at no corner found; Curva's parts of faces start at the face's first corner they keep. A
//! part of a face with a cut ending inside it (a slit) stays an n-gon in Rhino, its triangles
//! hidden inside; Curva's faces cannot hold a slit, so such a part is left as its triangles. Rhino
//! put a slit's ends 0.0002 short of where the cutter ended (S6); Curva puts them where it ends.

use crate::mesh_intersect::{ROUNDING, Tri, triangles_of};
use crate::mesh_split_cuts::{Cuts, find_cuts, sorted};
use crate::mesh_split_divide::{Divided, Key, OnTriangle, Place, divide, place, whole};
use crate::mesh_split_pieces::{Job, NewPoint, assemble};
use crate::{Mesh, Triangles};
use std::collections::{HashMap, HashSet};

/// How [`split_mesh`] cuts: Rhino's options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitOptions {
    /// Points nearer each other than this are one, and faces within it of one plane lie in it.
    pub tolerance: f64,
    /// Rhino's `CreateNgons`: each part of a cut face becomes one face (Rhino's n-gon), where it
    /// can; otherwise the parts are left as triangles.
    pub ngons: bool,
    /// Rhino's `DiscardUnsplitMeshes=No`: a mesh cut, but not into more pieces than it was in,
    /// still comes back, with the cuts in its faces.
    pub keep_unsplit: bool,
}

// CUSTOM MESH OPERATION: mesh-split
/// Rhino's `MeshSplit` for one mesh: its pieces, cut along where the cutters cross it and where
/// their faces lie on it. Nothing when no cut touches it, or when it is not cut into more pieces
/// than it was in and [`SplitOptions::keep_unsplit`] is not set.
#[must_use]
pub fn split_mesh(mesh: &Mesh, cutters: &[Mesh], options: SplitOptions) -> Vec<Mesh> {
    let largest = std::iter::once(mesh)
        .chain(cutters)
        .flat_map(Mesh::vertices)
        .flatten()
        .fold(1.0_f64, |m, c| m.max(c.abs()));
    let tolerance = options.tolerance.max(largest * ROUNDING);
    let triangles = mesh.triangles();
    let at = |v: u32| mesh.vertices()[v as usize];
    let shapes: Vec<Option<Tri>> = triangles
        .triangles
        .iter()
        .map(|t| Tri::new(t.map(at)))
        .collect();
    let blades: Vec<(Tri, usize)> = cutters
        .iter()
        .enumerate()
        .flat_map(|(m, c)| triangles_of(c).into_iter().map(move |t| (t, m)))
        .collect();
    let mut cuts = find_cuts(&shapes, &blades, cutters.len(), tolerance);
    let on_edges = edge_points(&triangles.triangles, &shapes, &cuts, tolerance);
    let changed = changed_faces(mesh.face_count(), &triangles, &cuts, &on_edges);
    if !changed.contains(&true) {
        return Vec::new();
    }
    let divided = divided(
        &triangles, &shapes, &mut cuts, &on_edges, &changed, tolerance,
    );
    let (numbered, new_points) = numbered(mesh, &triangles, &divided, &cuts.parts);
    let places: Vec<u32> = mesh.vertices().iter().map(|&p| cuts.points.id(p)).collect();
    let job = Job {
        mesh,
        triangles: &triangles,
        changed: &changed,
        divided: &divided,
        numbered: &numbered,
        new_points: &new_points,
        cuts: &cuts.sides,
        places: &places,
        ngons: options.ngons,
    };
    let (pieces, before) = assemble(&job);
    if pieces.len() > before || options.keep_unsplit {
        pieces
    } else {
        Vec::new()
    }
}

/// The cuts' points on each edge of the mesh's triangles, by the edge's vertices (lesser first),
/// with an empty list for an edge a cut runs along.
fn edge_points(
    corners: &[[u32; 3]],
    shapes: &[Option<Tri>],
    cuts: &Cuts,
    tolerance: f64,
) -> HashMap<[u32; 2], Vec<u32>> {
    let mut on: HashMap<[u32; 2], Vec<u32>> = HashMap::new();
    for (i, parts) in cuts.parts.iter().enumerate() {
        let Some(t) = &shapes[i] else {
            continue;
        };
        let edge = |k: usize| sorted([corners[i][k], corners[i][(k + 1) % 3]]);
        for &part in parts {
            let places = part.map(|id| place(t, cuts.points.at[id as usize], tolerance));
            for (id, p) in part.into_iter().zip(places) {
                if let Place::Edge(k, _) = p {
                    let list = on.entry(edge(k)).or_default();
                    if !list.contains(&id) {
                        list.push(id);
                    }
                }
            }
            // A cut along an edge touches the faces on both sides of it, and both are redone (S4).
            if let Some(k) = along(places) {
                on.entry(edge(k)).or_default();
            }
        }
    }
    on
}

/// The edge of a triangle both ends of a cut lie on, if any.
fn along(places: [Place; 2]) -> Option<usize> {
    let edges = |p: Place| match p {
        Place::Corner(c) => [Some(c), Some((c + 2) % 3)],
        Place::Edge(k, _) => [Some(k), None],
        Place::Inside => [None, None],
    };
    let second = edges(places[1]);
    edges(places[0])
        .into_iter()
        .flatten()
        .find(|k| second.contains(&Some(*k)))
}

/// Which faces a cut runs across or along, or has a point on an edge of.
fn changed_faces(
    face_count: usize,
    triangles: &Triangles,
    cuts: &Cuts,
    on_edges: &HashMap<[u32; 2], Vec<u32>>,
) -> Vec<bool> {
    let mut changed = vec![false; face_count];
    for (i, t) in triangles.triangles.iter().enumerate() {
        let edged = (0..3).any(|k| on_edges.contains_key(&sorted([t[k], t[(k + 1) % 3]])));
        if edged || !cuts.parts[i].is_empty() {
            changed[triangles.faces[i] as usize] = true;
        }
    }
    changed
}

/// Each triangle of a changed face divided along its cuts (whole when spade cannot take its
/// points); nothing for the others and for triangles of no area.
fn divided(
    triangles: &Triangles,
    shapes: &[Option<Tri>],
    cuts: &mut Cuts,
    on_edges: &HashMap<[u32; 2], Vec<u32>>,
    changed: &[bool],
    tolerance: f64,
) -> Vec<Option<Divided>> {
    let Cuts { points, parts, .. } = cuts;
    let mut out = Vec::with_capacity(shapes.len());
    for (i, shape) in shapes.iter().enumerate() {
        let face = triangles.faces[i];
        let Some(tri) = shape.as_ref().filter(|_| changed[face as usize]) else {
            out.push(None);
            continue;
        };
        let vertices = triangles.triangles[i];
        let edges = std::array::from_fn(|k| {
            let ids = on_edges.get(&sorted([vertices[k], vertices[(k + 1) % 3]]));
            let mut list: Vec<(u32, f64)> = ids
                .into_iter()
                .flatten()
                .filter_map(|&id| match place(tri, points.at[id as usize], tolerance) {
                    Place::Edge(e, along) if e == k => Some((id, along)),
                    _ => None,
                })
                .collect();
            list.sort_by(|a, b| a.1.total_cmp(&b.1));
            list
        });
        let on = OnTriangle {
            tri,
            vertices,
            face,
            edges,
            parts: &parts[i],
        };
        out.push(Some(
            divide(&on, points, tolerance).unwrap_or_else(|| whole(&on)),
        ));
    }
    out
}

/// The new points in the order Rhino 8 numbered them: triangle by triangle of the changed faces,
/// along each run of the triangle's cuts from where it starts, then the rest of its new points in
/// the order they were added (those on its edges round it, those made where cuts cross).
fn numbered(
    mesh: &Mesh,
    triangles: &Triangles,
    divided: &[Option<Divided>],
    parts: &[Vec<[u32; 2]>],
) -> (HashMap<Key, usize>, Vec<NewPoint>) {
    let mut numbers = HashMap::new();
    let mut points = Vec::new();
    for (i, d) in divided.iter().enumerate() {
        let Some(d) = d else {
            continue;
        };
        let vertices = triangles.triangles[i];
        let by_id: HashMap<u32, usize> = d
            .points
            .iter()
            .enumerate()
            .filter_map(|(p, (key, _))| match key {
                Key::Edge(_, id) | Key::Inside(_, id) => Some((*id, p)),
                Key::Vertex(_) => None,
            })
            .collect();
        let runs = chained(&parts[i])
            .into_iter()
            .filter_map(|id| by_id.get(&id).copied());
        for p in runs.chain(0..d.points.len()) {
            let (key, w) = d.points[p];
            if matches!(key, Key::Vertex(_)) || numbers.contains_key(&key) {
                continue;
            }
            numbers.insert(key, points.len());
            let corner = |k: usize| mesh.vertices()[vertices[k] as usize];
            points.push(NewPoint {
                at: [0, 1, 2].map(|c| (0..3).map(|k| w[k] * corner(k)[c]).sum()),
                mix: [0, 1, 2].map(|k| (vertices[k] as usize, w[k])),
            });
        }
    }
    (numbers, points)
}

/// The points of some pieces of cut, run by run: each run starts where no piece ends, or failing
/// that at the first piece left, and goes on through the pieces starting where the last ended.
fn chained(parts: &[[u32; 2]]) -> Vec<u32> {
    let ends: HashSet<u32> = parts.iter().map(|p| p[1]).collect();
    let starts: Vec<usize> = (0..parts.len())
        .filter(|&k| !ends.contains(&parts[k][0]))
        .chain(0..parts.len())
        .collect();
    let mut used = vec![false; parts.len()];
    let mut seen = HashSet::new();
    let mut order = Vec::new();
    for start in starts {
        let mut at = Some(start);
        while let Some(k) = at.filter(|&k| !used[k]) {
            used[k] = true;
            order.extend(parts[k].into_iter().filter(|&id| seen.insert(id)));
            at = (0..parts.len()).find(|&n| !used[n] && parts[n][0] == parts[k][1]);
        }
    }
    order
}

#[cfg(test)]
#[path = "mesh_split_tests.rs"]
mod tests;
