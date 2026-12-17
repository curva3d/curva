//! What the three CollapseMeshFacesBy... operations share: points joined to other points, and the
//! faces that closes up.
//!
//! **How Rhino 8 collapses a face** (worked out on 15 December 2026, headless, from quad grids with
//! one small cell listed from each corner, strips and triangle fans, through
//! `Mesh.CollapseFacesByArea`): every corner but one joins the destination corner, and the corner
//! before the destination stays where it is. The face is left as an edge and goes; a neighbouring
//! quad that loses one corner stays as a triangle. The destination is the far end of the last
//! border edge among the face's edges 0 to n-2, else corner 0 when the closing edge is on the
//! border. With no border edge it is the last of the border points in a row from corner 0, else
//! the last corner. A face whose only border edges are the two at corner 0 keeps its last corner
//! and joins the others to corner 1. A triangle with all its points on the border closes its last
//! border edge instead.
//!
//! **Known differences:** a triangle at a grid's own corner can keep a different point from Rhino's.
//! When many faces are chosen at once, about one mesh in five still comes out differently
//! (curva3d/curva#1297).

use crate::Mesh;
use crate::mesh::NewCorner;
use std::collections::HashMap;

/// The mesh with each face `picked` collapsed, and the number of faces that went. As Rhino 8
/// does for both area and aspect ratio, the faces are chosen once, from the mesh as it was, and
/// taken in their order; one collapses if it is still there and still passes by then. `None`
/// when no face is left; the count is then one short when the faces shared points, as Rhino's
/// is (5 for the six-triangle strip).
pub(crate) fn with_faces_closed(
    mesh: &Mesh,
    picked: impl Fn(&Mesh, usize) -> bool,
) -> (Option<Mesh>, usize) {
    let mut left = mesh.clone();
    // Each face's number in the mesh as it was.
    let mut was: Vec<usize> = (0..mesh.face_count()).collect();
    let chosen: Vec<usize> = was.iter().copied().filter(|&f| picked(mesh, f)).collect();
    for face in chosen {
        let Ok(now) = was.binary_search(&face) else {
            continue;
        };
        if picked(&left, now) {
            let (closed, kept) = with_face_closed(&left, now);
            left = closed;
            was = kept.into_iter().map(|f| was[f]).collect();
        }
    }
    let gone = mesh.face_count() - left.face_count();
    if left.face_count() > 0 {
        return (Some(left), gone);
    }
    let mut seen = vec![false; mesh.vertex_count()];
    let shared = !mesh
        .faces()
        .flatten()
        .all(|&v| !std::mem::replace(&mut seen[v as usize], true));
    (None, gone - usize::from(shared))
}

/// The mesh with each point `v` taken to be `place[v]`: a corner that repeats the one before it is
/// dropped, and a face left with fewer than three corners, or with a point twice, goes. Points no
/// face uses go too.
pub(crate) fn with_points_joined(mesh: &Mesh, place: &[u32]) -> Mesh {
    joined(mesh, place, false).0
}

/// [`with_points_joined`], with the numbers of the faces that are left. With `turn`, a quad
/// that becomes a triangle starts after the joined point, as Rhino 8 keeps it (the next
/// collapse's destination counts from there).
fn joined(mesh: &Mesh, place: &[u32], turn: bool) -> (Mesh, Vec<usize>) {
    let mut left = Vec::new();
    let mut faces: Vec<Vec<(u32, usize)>> = Vec::new();
    for face in 0..mesh.face_count() {
        let mut corners: Vec<(u32, usize)> = mesh
            .face_range(face)
            .map(|c| (place[mesh.corners()[c] as usize], c))
            .collect();
        corners.dedup_by_key(|c| c.0);
        if corners.len() > 1 && corners[0].0 == corners[corners.len() - 1].0 {
            corners.pop();
        }
        let twice = (1..corners.len()).any(|i| corners[..i].iter().any(|c| c.0 == corners[i].0));
        if corners.len() >= 3 && !twice {
            if turn && mesh.face(face).len() == 4 && corners.len() == 3 {
                let joins = |v: u32| {
                    let old = mesh.face(face).iter();
                    old.filter(|&&o| place[o as usize] == v).count() > 1
                };
                if let Some(k) = (0..3).find(|&k| joins(corners[k].0)) {
                    corners.rotate_left((k + 1) % 3);
                }
            }
            left.push(face);
            faces.push(corners);
        }
    }
    let mut used = vec![false; mesh.vertex_count()];
    for &(v, _) in faces.iter().flatten() {
        used[v as usize] = true;
    }
    let kept: Vec<u32> = (0..mesh.vertex_count() as u32)
        .filter(|&v| used[v as usize])
        .collect();
    // `rebuilt` takes each corner's point as its number in the new mesh.
    let mut new_of = vec![0u32; mesh.vertex_count()];
    for (new, &old) in kept.iter().enumerate() {
        new_of[old as usize] = new as u32;
    }
    let faces: Vec<Vec<NewCorner>> = faces
        .iter()
        .map(|face| {
            face.iter()
                .map(|&(v, from)| NewCorner {
                    vertex: new_of[v as usize],
                    from,
                    flip: false,
                })
                .collect()
        })
        .collect();
    (mesh.rebuilt(&kept, &faces), left)
}

/// The mesh with face `face` collapsed as Rhino 8's CollapseMeshFacesBy... commands do (see the
/// module notes).
fn with_face_closed(mesh: &Mesh, face: usize) -> (Mesh, Vec<usize>) {
    let corners = mesh.face(face);
    let n = corners.len();
    let key = |a: u32, b: u32| (a.min(b), a.max(b));
    let mut uses: HashMap<(u32, u32), usize> = HashMap::new();
    for other in mesh.faces() {
        for i in 0..other.len() {
            *uses
                .entry(key(other[i], other[(i + 1) % other.len()]))
                .or_default() += 1;
        }
    }
    let border = |k: usize| uses[&key(corners[k], corners[(k + 1) % n])] == 1;
    let (to, stays) = destination(n, border, |k| {
        uses.iter()
            .any(|(&(a, b), &count)| count == 1 && (a == corners[k] || b == corners[k]))
    });
    let mut place: Vec<u32> = (0..mesh.vertex_count() as u32).collect();
    for (k, &v) in corners.iter().enumerate() {
        if k != stays {
            place[v as usize] = corners[to];
        }
    }
    joined(mesh, &place, true)
}

/// The corner of an `n`-sided face that the others join, and the corner that stays where it is.
/// `edge(k)` says whether the edge from corner `k` is on the border, `point(k)` whether corner `k`
/// is.
fn destination(
    n: usize,
    edge: impl Fn(usize) -> bool,
    point: impl Fn(usize) -> bool,
) -> (usize, usize) {
    // With only the two edges at corner 0 on the border, the last corner stays.
    if edge(0) && edge(n - 1) && (1..n - 1).all(|k| !edge(k)) {
        return (1, n - 1);
    }
    let last = (0..n - 1).rev().find(|&k| edge(k));
    if let Some(k) = last
        && n == 3
        && (0..n).all(&point)
    {
        return (k + 1, (k + 2) % n);
    }
    let to = if let Some(k) = last {
        k + 1
    } else if edge(n - 1) {
        0
    } else {
        // No border edge: the last of the border points in a row from corner 0.
        let run = (0..n - 1).take_while(|&k| point(k)).count();
        if run == 0 { n - 1 } else { run - 1 }
    };
    (to, (to + n - 1) % n)
}
