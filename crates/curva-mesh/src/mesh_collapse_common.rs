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

use crate::mesh::NewCorner;
use crate::{Mesh, Point};
use std::collections::HashMap;

/// The mesh with each face `picked` collapsed, and the number of faces that went. As Rhino 8
/// does for both area and aspect ratio, the faces are chosen once, from the mesh as it was, and
/// taken in their order; one collapses if it is still there and still passes by then. `picked`
/// sees a face's corner points in the face's order. `None` when no face is left; the count is then
/// one short when the faces shared points, as Rhino's is (5 for the six-triangle strip).
///
/// Each collapse only touches the faces that use a point it moves, found from a table of the
/// faces at each point and the count of each edge's faces, both kept up to date. The result is the
/// same as collapsing on the whole mesh each time (see `tests::the_fast_way_matches_the_whole_mesh_way`).
pub(crate) fn with_faces_closed(
    mesh: &Mesh,
    picked: impl Fn(&[Point]) -> bool,
) -> (Option<Mesh>, usize) {
    let points = mesh.vertices();
    let chosen: Vec<usize> = (0..mesh.face_count())
        .filter(|&f| picked(&face_points(points, mesh.face(f))))
        .collect();
    let mut live = Live::new(mesh);
    let mut collapsed = false;
    for face in chosen {
        if live.alive[face] && picked(&live.points_of(points, face)) {
            live.collapse(face);
            collapsed = true;
        }
    }
    if !collapsed {
        return ((mesh.face_count() > 0).then(|| mesh.clone()), 0);
    }
    let gone = mesh.face_count() - live.alive_count();
    if live.alive_count() > 0 {
        return (Some(live.rebuilt(mesh)), gone);
    }
    let mut seen = vec![false; mesh.vertex_count()];
    let shared = !mesh
        .faces()
        .flatten()
        .all(|&v| !std::mem::replace(&mut seen[v as usize], true));
    (None, gone - usize::from(shared))
}

fn face_points(points: &[Point], face: &[u32]) -> Vec<Point> {
    face.iter().map(|&v| points[v as usize]).collect()
}

/// The faces while they are being collapsed. A face is kept as its corners now: each point it
/// has, and the corner it came from in the mesh as it was.
struct Live {
    /// Per face of the mesh as it was: its corners now, empty once the face has gone.
    faces: Vec<Vec<(u32, usize)>>,
    alive: Vec<bool>,
    /// How many live faces use each edge, by its two points in order.
    uses: HashMap<(u32, u32), u32>,
    /// Per point, the faces that had it. Entries can be stale; `faces_at` checks them.
    touching: Vec<Vec<usize>>,
}

fn edge_key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

impl Live {
    fn new(mesh: &Mesh) -> Self {
        let mut live = Self {
            faces: vec![Vec::new(); mesh.face_count()],
            alive: vec![true; mesh.face_count()],
            uses: HashMap::new(),
            touching: vec![Vec::new(); mesh.vertex_count()],
        };
        for face in 0..mesh.face_count() {
            let corners: Vec<(u32, usize)> = mesh
                .face_range(face)
                .map(|c| (mesh.corners()[c], c))
                .collect();
            live.add(face, corners);
        }
        live
    }

    fn alive_count(&self) -> usize {
        self.alive.iter().filter(|&&a| a).count()
    }

    fn add(&mut self, face: usize, corners: Vec<(u32, usize)>) {
        let n = corners.len();
        for i in 0..n {
            let key = edge_key(corners[i].0, corners[(i + 1) % n].0);
            *self.uses.entry(key).or_default() += 1;
        }
        for &(v, _) in &corners {
            self.touching[v as usize].push(face);
        }
        self.faces[face] = corners;
    }

    fn remove_edges(&mut self, face: usize) {
        let n = self.faces[face].len();
        for i in 0..n {
            let key = edge_key(self.faces[face][i].0, self.faces[face][(i + 1) % n].0);
            if let Some(count) = self.uses.get_mut(&key) {
                *count -= 1;
                if *count == 0 {
                    self.uses.remove(&key);
                }
            }
        }
    }

    fn points_of(&self, points: &[Point], face: usize) -> Vec<Point> {
        self.faces[face]
            .iter()
            .map(|&(v, _)| points[v as usize])
            .collect()
    }

    /// The live faces that have point `v` now, in order.
    fn faces_at(&self, v: u32) -> Vec<usize> {
        let mut faces: Vec<usize> = self.touching[v as usize]
            .iter()
            .copied()
            .filter(|&f| self.alive[f] && self.faces[f].iter().any(|&(w, _)| w == v))
            .collect();
        faces.sort_unstable();
        faces.dedup();
        faces
    }

    /// Whether an edge on the border (used by one live face) meets point `v`.
    fn border_at(&self, v: u32) -> bool {
        self.faces_at(v).into_iter().any(|face| {
            let n = self.faces[face].len();
            (0..n).any(|i| {
                let (a, b) = (self.faces[face][i].0, self.faces[face][(i + 1) % n].0);
                (a == v || b == v) && self.uses[&edge_key(a, b)] == 1
            })
        })
    }

    /// Collapses face `face` as Rhino 8 does (see the module notes of `mesh_collapse_faces_by_area`
    /// and this module's notes).
    fn collapse(&mut self, face: usize) {
        let corners: Vec<u32> = self.faces[face].iter().map(|&(v, _)| v).collect();
        let n = corners.len();
        let border = |k: usize| self.uses[&edge_key(corners[k], corners[(k + 1) % n])] == 1;
        let (to, stays) = destination(n, border, |k| self.border_at(corners[k]));
        let moved: Vec<(u32, u32)> = (0..n)
            .filter(|&k| k != stays)
            .map(|k| (corners[k], corners[to]))
            .collect();
        let place = |v: u32| moved.iter().find(|m| m.0 == v).map_or(v, |m| m.1);
        let mut hit: Vec<usize> = moved.iter().flat_map(|&(v, _)| self.faces_at(v)).collect();
        hit.sort_unstable();
        hit.dedup();
        for g in hit {
            let next = joined_face(&self.faces[g], &place);
            self.remove_edges(g);
            match next {
                Some(corners) => self.add(g, corners),
                None => {
                    self.alive[g] = false;
                    self.faces[g].clear();
                }
            }
        }
    }

    /// The mesh the live faces make, with the points they use, in the order of the mesh as it was.
    fn rebuilt(&self, mesh: &Mesh) -> Mesh {
        let mut used = vec![false; mesh.vertex_count()];
        for (face, corners) in self.faces.iter().enumerate() {
            if self.alive[face] {
                for &(v, _) in corners {
                    used[v as usize] = true;
                }
            }
        }
        let kept: Vec<u32> = (0..mesh.vertex_count() as u32)
            .filter(|&v| used[v as usize])
            .collect();
        let mut new_of = vec![0u32; mesh.vertex_count()];
        for (new, &old) in kept.iter().enumerate() {
            new_of[old as usize] = new as u32;
        }
        let faces: Vec<Vec<NewCorner>> = self
            .faces
            .iter()
            .enumerate()
            .filter(|&(face, _)| self.alive[face])
            .map(|(_, corners)| {
                corners
                    .iter()
                    .map(|&(v, from)| NewCorner {
                        vertex: new_of[v as usize],
                        from,
                        flip: false,
                    })
                    .collect()
            })
            .collect();
        mesh.rebuilt(&kept, &faces)
    }
}

/// A face's corners once `place` moves its points: a corner that repeats the one before it is
/// dropped, and the face goes (`None`) when fewer than three corners or a point twice are left. A
/// quad that becomes a triangle starts after the joined point, as Rhino 8 keeps it.
fn joined_face(old: &[(u32, usize)], place: &impl Fn(u32) -> u32) -> Option<Vec<(u32, usize)>> {
    let mut corners: Vec<(u32, usize)> = old.iter().map(|&(v, c)| (place(v), c)).collect();
    corners.dedup_by_key(|c| c.0);
    if corners.len() > 1 && corners[0].0 == corners[corners.len() - 1].0 {
        corners.pop();
    }
    let twice = (1..corners.len()).any(|i| corners[..i].iter().any(|c| c.0 == corners[i].0));
    if corners.len() < 3 || twice {
        return None;
    }
    if old.len() == 4 && corners.len() == 3 {
        let joins = |v: u32| old.iter().filter(|&&(o, _)| place(o) == v).count() > 1;
        if let Some(k) = (0..3).find(|&k| joins(corners[k].0)) {
            corners.rotate_left((k + 1) % 3);
        }
    }
    Some(corners)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Mesh;
    use crate::triangulate::newell_normal;

    /// A small deterministic generator, so the random meshes are the same on every run.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1u64 << 53) as f64
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    /// A jittered grid of `nx` by `ny` cells: some cells dropped (holes), some split in two,
    /// and a few extra triangles that reuse points (so faces share points, and edges more than two
    /// faces). Points are not at fixed places, so the areas and ratios differ.
    fn random_mesh(seed: u64, nx: usize, ny: usize) -> Mesh {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let at = |i: usize, j: usize| (j * (nx + 1) + i) as u32;
        let mut points: Vec<Point> = Vec::new();
        for j in 0..=ny {
            for i in 0..=nx {
                points.push([
                    i as f64 + 0.6 * (rng.unit() - 0.5),
                    j as f64 + 0.6 * (rng.unit() - 0.5),
                    0.2 * (rng.unit() - 0.5),
                ]);
            }
        }
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for j in 0..ny {
            for i in 0..nx {
                let roll = rng.below(10);
                let quad = vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                if roll == 0 {
                    continue;
                } else if roll < 4 {
                    faces.push(vec![quad[0], quad[1], quad[2]]);
                    faces.push(vec![quad[0], quad[2], quad[3]]);
                } else if roll < 6 {
                    faces.push(vec![quad[1], quad[2], quad[3]]);
                    faces.push(vec![quad[1], quad[3], quad[0]]);
                } else {
                    faces.push(quad);
                }
            }
        }
        for _ in 0..(nx * ny / 12) {
            let a = rng.below(points.len()) as u32;
            let b = rng.below(points.len()) as u32;
            let c = rng.below(points.len()) as u32;
            if a != b && b != c && a != c {
                faces.push(vec![a, b, c]);
            }
        }
        Mesh::new(points, &faces[..]).expect("a valid random mesh")
    }

    /// Predicates on corner points only (what the real ones use), so they hold for both versions.
    type Pick = Box<dyn Fn(&[Point]) -> bool>;

    fn predicates() -> Vec<(&'static str, Pick)> {
        let area = |points: &[Point]| polygon_area_for_tests(points);
        vec![
            (
                "area up to 0.6",
                Box::new(move |p: &[Point]| area(p) <= 0.6),
            ),
            (
                "area in a band",
                Box::new(move |p: &[Point]| area(p) > 0.3 && area(p) <= 1.5),
            ),
            (
                "points by hash",
                Box::new(|p: &[Point]| (p[0][0].to_bits() >> 20).is_multiple_of(3)),
            ),
            (
                "triangles and quads with a long side",
                Box::new(|p: &[Point]| {
                    p.len() <= 4
                        && p.iter()
                            .any(|a| p.iter().any(|b| (a[0] - b[0]).abs() > 1.5))
                }),
            ),
        ]
    }

    /// The same area as the area command uses, for the tests.
    fn polygon_area_for_tests(points: &[Point]) -> f64 {
        let n = newell_normal(points);
        (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
    }

    #[test]
    fn the_fast_way_matches_the_whole_mesh_way() {
        let mut cases_with_collapses = 0;
        for seed in 1..=24 {
            let (nx, ny) = (3 + seed as usize % 5, 3 + seed as usize % 4);
            let mesh = random_mesh(seed, nx, ny);
            for (name, pick) in predicates() {
                let fast = with_faces_closed(&mesh, |p| pick(p));
                let slow = reference_with_faces_closed(&mesh, |m, f| {
                    pick(&face_points(m.vertices(), m.face(f)))
                });
                if fast.1 > 0 {
                    cases_with_collapses += 1;
                }
                assert_eq!(fast, slow, "seed {seed}, {name}");
            }
        }
        // Most cases must really collapse something, or the comparison proves little.
        assert!(
            cases_with_collapses > 60,
            "only {cases_with_collapses} cases collapsed"
        );
    }

    #[test]
    fn the_fast_way_matches_on_a_bigger_mesh_and_when_every_face_goes() {
        let mesh = random_mesh(99, 22, 20);
        let everything = |_: &[Point]| true;
        let fast = with_faces_closed(&mesh, everything);
        let slow = reference_with_faces_closed(&mesh, |_, _| true);
        assert_eq!(fast, slow);
        assert_eq!(fast.0, None);
        let (_, picked) = predicates().remove(0);
        assert_eq!(
            with_faces_closed(&mesh, |p| picked(p)),
            reference_with_faces_closed(&mesh, |m, f| picked(&face_points(
                m.vertices(),
                m.face(f)
            )))
        );
    }

    /// The collapse as it was first written: the whole mesh is rebuilt for each collapse, and
    /// every collapse looks through all faces for each point. Slow, but plain; the fast way must
    /// give the same mesh and count.
    fn reference_with_faces_closed(
        mesh: &Mesh,
        picked: impl Fn(&Mesh, usize) -> bool,
    ) -> (Option<Mesh>, usize) {
        let mut left = mesh.clone();
        let mut was: Vec<usize> = (0..mesh.face_count()).collect();
        let chosen: Vec<usize> = was.iter().copied().filter(|&f| picked(mesh, f)).collect();
        for face in chosen {
            let Ok(now) = was.binary_search(&face) else {
                continue;
            };
            if picked(&left, now) {
                let (closed, kept) = reference_face_closed(&left, now);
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

    /// The mesh with face `face` collapsed as Rhino 8's CollapseMeshFacesBy... commands do (see the
    /// module notes).
    fn reference_face_closed(mesh: &Mesh, face: usize) -> (Mesh, Vec<usize>) {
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
}
