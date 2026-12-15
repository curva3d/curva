//! MatchMeshEdge, as Rhino 8's command does it (measured on 13 December 2026; see `rhino-reference.md`).
//! The open edges of the chosen meshes are matched to one another within the distance, as one set: an
//! open edge can move onto an open edge of another mesh, and an open vertex can split a triangle of
//! another mesh. Each mesh keeps its own faces and points; no point is shared between two meshes.
//!
//! - **Pairs:** two open edges within the distance match. An end of the later edge that lies within the
//!   distance of an end of the earlier one moves onto it, and only its position changes. The edge with
//!   the lower vertex indices stays; for separate meshes the indices run through the meshes in the order
//!   they were chosen. Measured in the command: two quads in one mesh, and two separate quads, each with
//!   a 0.0009 gap at the 0.001 tolerance. The later quad's near corners moved onto the other quad's edge,
//!   its far corners stayed, and the two stayed separate objects with no point shared.
//! - **Inclusive:** a gap equal to the distance matches (RhinoCommon, 12 December: 0.05 at 0.05 moved;
//!   0.06 at 0.05 did not).
//! - **One end alone:** an end moves when only it is within the distance of the other edge.
//! - **T-junction:** an open vertex within the distance of the middle of another open edge splits that
//!   edge's triangle into two, from the vertex to the triangle's opposite corner. The triangle keeps its
//!   three points and the vertex keeps its place; one copy of the vertex is added to the triangle's mesh,
//!   and the two new triangles go after the untouched faces. Measured in the command: the triangle
//!   (0,0), (2,0), (1,-1) and a triangle with apex (1, 0.0009) above the middle of its long edge gave 3
//!   faces and 7 points from 2 faces and 6 points: the new triangles (0,6,2) and (6,1,2) after the
//!   untouched (3,4,5). With the apex in another mesh, the copy goes into the split triangle's mesh and
//!   the apex's mesh is unchanged.
//! - **RhinoCommon differs:** `Mesh.MatchEdges` (12 December, headless) gave the two new triangles fresh
//!   points, so one split added three points, not one. The command's result above is the one followed.
//! - **Not done:** `rachet`, the fourth argument of RhinoCommon's `Mesh.MatchEdges`; on a three-edge case
//!   it changed the point count (12 without it, 10 with it) and nothing on the pair or the T-junction.
//!   Also not done: a split of a face that is not a triangle, a second split on a face already split,
//!   and a distance of zero or less. The search is quadratic in the number of open edges.

use std::collections::{HashMap, HashSet};

use crate::mesh::{Attribute, NewCorner, index};
use crate::{Mesh, Point};

/// A gap counts as the distance however the sums round.
const SLACK: f64 = 1e-9;

impl Mesh {
    /// This mesh with its open edges matched within `distance`, and whether anything changed. On its own
    /// a mesh's open edges match only each other; see [`Mesh::with_edges_matched_across`].
    #[must_use]
    pub fn with_edges_matched(&self, distance: f64) -> (Self, bool) {
        match Self::with_edges_matched_across(&[self], distance)
            .pop()
            .flatten()
        {
            Some(mesh) => (mesh, true),
            None => (self.clone(), false),
        }
    }

    /// The chosen meshes with their open edges matched to one another within `distance`, as one set (see
    /// the module notes). Each entry is the mesh made from the mesh at its place when anything in it
    /// changed, and `None` when nothing in it did.
    #[must_use]
    // CUSTOM MESH OPERATION: match-mesh-edges
    pub fn with_edges_matched_across(meshes: &[&Mesh], distance: f64) -> Vec<Option<Self>> {
        let unchanged = vec![None; meshes.len()];
        if distance.is_nan() || distance <= 0.0 {
            return unchanged;
        }
        let Some(combined) = union_of(meshes) else {
            return unchanged;
        };
        let mut naked: Vec<[u32; 2]> = combined
            .naked_edges()
            .into_iter()
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        naked.sort_unstable();
        let moved = moved_ends(&combined, &naked, distance);
        let places: Vec<Point> = moved
            .iter()
            .zip(combined.vertices())
            .map(|(m, &p)| m.unwrap_or(p))
            .collect();
        let moved_mesh = combined.with_vertices(places, combined.normals().clone());
        let splits = t_splits(&moved_mesh, &naked, distance);
        let (joined, face_of, copy_face) = if splits.is_empty() {
            let count = moved_mesh.face_count();
            (moved_mesh, (0..count).collect(), Vec::new())
        } else {
            split_faces(&moved_mesh, &splits)
        };
        let mut base = Vec::with_capacity(meshes.len());
        let mut face_mesh = Vec::new();
        let mut total = 0;
        for (m, source) in meshes.iter().enumerate() {
            base.push(total);
            total += source.vertex_count();
            face_mesh.extend((0..source.face_count()).map(|_| m));
        }
        let matched = Matched {
            mesh: joined,
            face_of,
            copy_face,
            face_mesh,
            base,
            union_vertices: total,
        };
        meshes
            .iter()
            .enumerate()
            .map(|(m, &original)| {
                if matched.copy_face.iter().any(|&f| matched.face_mesh[f] == m) {
                    return matched.object(m, original);
                }
                let own = matched.base[m]..matched.base[m] + original.vertex_count();
                if !own.clone().any(|v| moved[v].is_some()) {
                    return None;
                }
                let places: Vec<Point> = own.map(|v| matched.mesh.vertices()[v]).collect();
                Some(original.with_vertices(places, original.normals().clone()))
            })
            .collect()
    }
}

/// The chosen meshes after matching, as one mesh, and where each of its faces and points came from.
struct Matched {
    /// The joined mesh: the chosen meshes' points in order, then one copy for each split.
    mesh: Mesh,
    /// The face of the chosen meshes (in their order) that each face of `mesh` comes from.
    face_of: Vec<usize>,
    /// The face that each copy of a point comes from, in the order of the copies.
    copy_face: Vec<usize>,
    /// The mesh that each face of the chosen meshes belongs to.
    face_mesh: Vec<usize>,
    /// The first point of each chosen mesh, among the chosen meshes' points.
    base: Vec<usize>,
    /// How many points the chosen meshes have together; the copies come after these in `mesh`.
    union_vertices: usize,
}

impl Matched {
    /// Mesh `m`, `original`, after matching, when copies of points were added to it.
    fn object(&self, m: usize, original: &Mesh) -> Option<Mesh> {
        let own = self.base[m]..self.base[m] + original.vertex_count();
        let mut places: Vec<Point> = own.map(|v| self.mesh.vertices()[v]).collect();
        let mut copy_at: HashMap<usize, u32> = HashMap::new();
        for (j, &face) in self.copy_face.iter().enumerate() {
            if self.face_mesh[face] == m {
                let joined = self.union_vertices + j;
                copy_at.insert(joined, index(places.len()));
                places.push(self.mesh.vertices()[joined]);
            }
        }
        let local = |v: u32| -> u32 {
            let v = v as usize;
            if v < self.union_vertices {
                index(v - self.base[m])
            } else {
                copy_at[&v]
            }
        };
        let mut faces: Vec<Vec<u32>> = Vec::new();
        let (mut normals, mut texture, mut colours) = (Vec::new(), Vec::new(), Vec::new());
        for (i, &source) in self.face_of.iter().enumerate() {
            if self.face_mesh[source] != m {
                continue;
            }
            faces.push(self.mesh.face(i).iter().map(|&v| local(v)).collect());
            for c in self.mesh.face_range(i) {
                let v = self.mesh.corners()[c] as usize;
                normals.push(self.mesh.normals().at(c, v).copied().unwrap_or([0.0; 3]));
                texture.push(self.mesh.texture().at(c, v).copied().unwrap_or([0.0; 2]));
                colours.push(self.mesh.colours().at(c, v).copied().unwrap_or([0.0; 3]));
            }
        }
        Mesh::new(places, &faces[..])
            .ok()?
            .with_normals(kept_per_corner(!original.normals().is_none(), normals))
            .ok()?
            .with_texture(kept_per_corner(!original.texture().is_none(), texture))
            .ok()?
            .with_colours(kept_per_corner(!original.colours().is_none(), colours))
            .ok()
    }
}

/// The chosen meshes as one mesh with no point shared between them: each mesh's points in turn, then its
/// faces. Every kind of data is carried per corner, so each corner keeps its own normal, texture and colour.
fn union_of(meshes: &[&Mesh]) -> Option<Mesh> {
    let mut points: Vec<Point> = Vec::new();
    let mut faces: Vec<Vec<u32>> = Vec::new();
    let (mut normals, mut texture, mut colours) = (Vec::new(), Vec::new(), Vec::new());
    for source in meshes {
        let base = index(points.len());
        points.extend_from_slice(source.vertices());
        for face in source.faces() {
            faces.push(face.iter().map(|&v| v + base).collect());
        }
        for (c, &v) in source.corners().iter().enumerate() {
            let v = v as usize;
            normals.push(source.normals().at(c, v).copied().unwrap_or([0.0; 3]));
            texture.push(source.texture().at(c, v).copied().unwrap_or([0.0; 2]));
            colours.push(source.colours().at(c, v).copied().unwrap_or([0.0; 3]));
        }
    }
    Mesh::new(points, &faces[..])
        .ok()?
        .with_normals(kept_per_corner(
            meshes.iter().any(|m| !m.normals().is_none()),
            normals,
        ))
        .ok()?
        .with_texture(kept_per_corner(
            meshes.iter().any(|m| !m.texture().is_none()),
            texture,
        ))
        .ok()?
        .with_colours(kept_per_corner(
            meshes.iter().any(|m| !m.colours().is_none()),
            colours,
        ))
        .ok()
}

/// Data kept per corner, when the mesh it came from had that kind of data at all; otherwise nothing.
fn kept_per_corner<T>(present: bool, values: Vec<T>) -> Attribute<T> {
    if present {
        Attribute::PerCorner(values)
    } else {
        Attribute::None
    }
}

/// Where each vertex moves to: an end of an open edge moves onto the nearest end, within the distance,
/// of an open edge that sorts before it. Only moves that change a place are kept.
fn moved_ends(mesh: &Mesh, naked: &[[u32; 2]], distance: f64) -> Vec<Option<Point>> {
    let at = mesh.vertices();
    let mut moved: Vec<Option<Point>> = vec![None; at.len()];
    for (i, later) in naked.iter().enumerate() {
        for &end in later {
            if moved[end as usize].is_none() {
                moved[end as usize] = nearest_end(at, end, &naked[..i], distance);
            }
        }
    }
    moved
}

/// The place of the end of the edges in `stay` nearest to vertex `end` (not `end` itself), when it is
/// within the distance and is not already `end`'s place.
fn nearest_end(at: &[Point], end: u32, stay: &[[u32; 2]], distance: f64) -> Option<Point> {
    let from = at[end as usize];
    let (near, _) = stay
        .iter()
        .flatten()
        .filter(|&&v| v != end)
        .map(|&v| (v, dist(from, at[v as usize])))
        .filter(|&(_, gap)| gap <= distance + SLACK)
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let target = at[near as usize];
    (target != from).then_some(target)
}

/// The faces to split, each with the position in its corners of the open edge split and the vertex
/// that splits it. A face takes the first such vertex, in the order of the open edges.
fn t_splits(mesh: &Mesh, naked: &[[u32; 2]], distance: f64) -> HashMap<usize, (usize, u32)> {
    let at = mesh.vertices();
    let mut ends: Vec<u32> = naked.iter().flatten().copied().collect();
    ends.sort_unstable();
    ends.dedup();
    let place = edge_places(mesh, naked);
    let mut splits = HashMap::new();
    for edge in naked {
        let Some(&(face, k)) = place.get(edge) else {
            continue;
        };
        if splits.contains_key(&face) || mesh.face(face).len() != 3 {
            continue;
        }
        let corners = mesh.face(face);
        let hit = ends.iter().copied().find(|p| {
            !corners.contains(p)
                && !edge.contains(p)
                && on_edge_within(
                    at[*p as usize],
                    at[edge[0] as usize],
                    at[edge[1] as usize],
                    distance,
                )
        });
        if let Some(p) = hit {
            splits.insert(face, (k, p));
        }
    }
    splits
}

/// Where each open edge is: the face that uses it, and the position in that face of its first corner.
fn edge_places(mesh: &Mesh, naked: &[[u32; 2]]) -> HashMap<[u32; 2], (usize, usize)> {
    let open: HashSet<[u32; 2]> = naked.iter().copied().collect();
    let mut place = HashMap::new();
    for face in 0..mesh.face_count() {
        let ring = mesh.face(face);
        for (k, &a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            let edge = [a.min(b), a.max(b)];
            if open.contains(&edge) {
                place.insert(edge, (face, k));
            }
        }
    }
    place
}

/// Whether `p` lies within the distance of the segment from `a` to `b`, strictly between its ends.
fn on_edge_within(p: Point, a: Point, b: Point, distance: f64) -> bool {
    let along = minus(b, a);
    let len2 = dot(along, along);
    let t = dot(minus(p, a), along) / len2;
    if t.is_nan() || t <= 0.0 || t >= 1.0 {
        return false;
    }
    let foot = [0, 1, 2].map(|i| a[i] + t * along[i]);
    dist(p, foot) <= distance + SLACK
}

/// The mesh with each face in `splits` replaced by two triangles through a copy of its split point, as
/// the command makes them: every point keeps its place, each split adds one copy of its point, the
/// untouched faces keep their order, and the new triangles go after them. Also returns the face each
/// new face came from, and the face each copy came from.
fn split_faces(
    mesh: &Mesh,
    splits: &HashMap<usize, (usize, u32)>,
) -> (Mesh, Vec<usize>, Vec<usize>) {
    let first = first_corners(mesh);
    let mut kept: Vec<u32> = (0..mesh.vertex_count()).map(index).collect();
    let mut faces: Vec<Vec<NewCorner>> = Vec::new();
    let mut face_of: Vec<usize> = Vec::new();
    let mut copy_face: Vec<usize> = Vec::new();
    for face in (0..mesh.face_count()).filter(|face| !splits.contains_key(face)) {
        let start = mesh.face_range(face).start;
        let corners: Vec<NewCorner> = mesh
            .face(face)
            .iter()
            .enumerate()
            .map(|(k, &v)| NewCorner {
                vertex: v,
                from: start + k,
                flip: false,
            })
            .collect();
        faces.push(corners);
        face_of.push(face);
    }
    let mut split: Vec<usize> = splits.keys().copied().collect();
    split.sort_unstable();
    for face in split {
        let (k, point) = splits[&face];
        let start = mesh.face_range(face).start;
        let ring = mesh.face(face);
        let (pk, qk, sk) = (k, (k + 1) % 3, (k + 2) % 3);
        let copy = index(kept.len());
        kept.push(point);
        let from_point = first[point as usize];
        let corner = |vertex: u32, from: usize| NewCorner {
            vertex,
            from,
            flip: false,
        };
        faces.push(vec![
            corner(ring[pk], start + pk),
            corner(copy, from_point),
            corner(ring[sk], start + sk),
        ]);
        faces.push(vec![
            corner(copy, from_point),
            corner(ring[qk], start + qk),
            corner(ring[sk], start + sk),
        ]);
        face_of.extend([face, face]);
        copy_face.push(face);
    }
    (mesh.rebuilt(&kept, &faces), face_of, copy_face)
}

/// For each vertex, the first corner that uses it.
fn first_corners(mesh: &Mesh) -> Vec<usize> {
    let mut first = vec![usize::MAX; mesh.vertex_count()];
    for face in 0..mesh.face_count() {
        let start = mesh.face_range(face).start;
        for (k, &v) in mesh.face(face).iter().enumerate() {
            let slot = &mut first[v as usize];
            if *slot == usize::MAX {
                *slot = start + k;
            }
        }
    }
    first
}

fn minus(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn dist(a: Point, b: Point) -> f64 {
    dot(minus(a, b), minus(a, b)).sqrt()
}

#[cfg(test)]
mod tests {
    use crate::mesh::tests::cube;
    use crate::{Mesh, Point};

    fn mesh_of(points: Vec<Point>, faces: Vec<Vec<u32>>) -> Mesh {
        Mesh::new(points, &faces[..]).unwrap()
    }

    /// Whether `face` lists the corners of `cycle` in the same order round, from any corner.
    fn same_cycle(face: &[u32], cycle: &[u32]) -> bool {
        face.len() == cycle.len()
            && (0..cycle.len())
                .any(|start| (0..cycle.len()).all(|i| face[i] == cycle[(start + i) % cycle.len()]))
    }

    /// Two triangles: the first's open edge at x = 2.00, the second's at x = `second`. Their outer
    /// corners lie far off, so no open vertex is near another open edge (a near one is a T-junction).
    fn two_edges(second: f64) -> Mesh {
        mesh_of(
            vec![
                [2.0, 0.0, 0.0],
                [2.0, 1.0, 0.0],
                [-1.0, 0.5, 0.0],
                [second, 0.0, 0.0],
                [second, 1.0, 0.0],
                [5.0, 0.5, 0.0],
            ],
            vec![vec![0, 1, 2], vec![3, 4, 5]],
        )
    }

    /// Rhino 8's T-junction in one mesh (13 December 2026): the triangle (0,0), (2,0), (1,-1), and the
    /// triangle whose apex is at (1, `gap`), above the middle of the first one's long edge.
    fn t_layout(gap: f64) -> Mesh {
        mesh_of(
            vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [1.0, -1.0, 0.0],
                [1.0, gap, 0.0],
                [1.6, 0.9, 0.0],
                [0.4, 0.9, 0.0],
            ],
            vec![vec![0, 1, 2], vec![3, 4, 5]],
        )
    }

    fn quad(x0: f64, x1: f64) -> Mesh {
        mesh_of(
            vec![
                [x0, 0.0, 0.0],
                [x1, 0.0, 0.0],
                [x1, 1.0, 0.0],
                [x0, 1.0, 0.0],
            ],
            vec![vec![0, 1, 2, 3]],
        )
    }

    fn triangle(points: [Point; 3]) -> Mesh {
        mesh_of(points.to_vec(), vec![vec![0, 1, 2]])
    }

    #[test]
    fn a_pair_within_the_distance_joins_with_its_second_edge_moved() {
        // Rhino 8: edges at x = 2.00 and 2.02 at distance 0.05; the second edge's ends moved to 2.00.
        let (matched, changed) = two_edges(2.02).with_edges_matched(0.05);
        assert!(changed);
        assert_eq!(matched.vertices()[3], [2.0, 0.0, 0.0]);
        assert_eq!(matched.vertices()[4], [2.0, 1.0, 0.0]);
        assert_eq!((matched.face_count(), matched.vertex_count()), (2, 6));
    }

    #[test]
    fn a_gap_beyond_the_distance_changes_nothing() {
        // Rhino 8: edges at x = 2.10 at distance 0.05: nothing moved, and it returned false.
        let mesh = two_edges(2.10);
        let (matched, changed) = mesh.with_edges_matched(0.05);
        assert!(!changed);
        assert_eq!(matched.vertices(), mesh.vertices());
    }

    #[test]
    fn the_distance_is_inclusive() {
        // A gap of exactly the distance matches. These values are exact in binary, so this is not a
        // question of rounding.
        assert!(two_edges(2.25).with_edges_matched(0.25).1);
        assert!(!two_edges(2.3125).with_edges_matched(0.25).1);
    }

    #[test]
    fn a_distance_of_zero_matches_nothing() {
        assert!(!two_edges(2.0).with_edges_matched(0.0).1);
    }

    #[test]
    fn the_edge_with_the_lower_indices_stays() {
        // Rhino 8: with the x = 2.02 edge first, it stays, and the x = 2.00 edge moves to it.
        let mesh = mesh_of(
            vec![
                [2.02, 0.0, 0.0],
                [2.02, 1.0, 0.0],
                [3.0, 0.5, 0.0],
                [2.0, 0.0, 0.0],
                [2.0, 1.0, 0.0],
                [4.0, 0.5, 0.0],
            ],
            vec![vec![0, 1, 2], vec![3, 4, 5]],
        );
        let (matched, changed) = mesh.with_edges_matched(0.05);
        assert!(changed);
        assert_eq!(matched.vertices()[0], [2.02, 0.0, 0.0]);
        assert_eq!(matched.vertices()[3], [2.02, 0.0, 0.0]);
        assert_eq!(matched.vertices()[4], [2.02, 1.0, 0.0]);
    }

    #[test]
    fn a_t_junction_splits_the_triangle_and_adds_one_copy_of_the_point() {
        // Rhino 8, 13 December: 2 faces and 6 points became 3 faces and 7 points. The copy of the apex is
        // point 6; the split triangle keeps its corners, and its two new triangles follow the untouched one.
        let (matched, changed) = t_layout(0.0009).with_edges_matched(0.001);
        assert!(changed);
        assert_eq!((matched.face_count(), matched.vertex_count()), (3, 7));
        assert_eq!(matched.vertices()[6], [1.0, 0.0009, 0.0]);
        assert_eq!(matched.face(0), [3, 4, 5]);
        assert!(same_cycle(matched.face(1), &[0, 6, 2]));
        assert!(same_cycle(matched.face(2), &[6, 1, 2]));
    }

    #[test]
    fn a_t_junction_beyond_the_distance_is_left_alone() {
        // Rhino 8, apex at 0.0011 with distance 0.001: nothing changed.
        let mesh = t_layout(0.0011);
        let (matched, changed) = mesh.with_edges_matched(0.001);
        assert!(!changed);
        assert_eq!(matched.vertices(), mesh.vertices());
    }

    #[test]
    fn a_t_junction_across_two_meshes_copies_the_point_into_the_split_mesh() {
        // The apex is in its own mesh, which stays unchanged; the long triangle gets the copy.
        let long = triangle([[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [1.0, -1.0, 0.0]]);
        let apex = triangle([[1.0, 0.0009, 0.0], [1.6, 0.9, 0.0], [0.4, 0.9, 0.0]]);
        let out = Mesh::with_edges_matched_across(&[&long, &apex], 0.001);
        assert_eq!(out.len(), 2);
        let split = out[0].as_ref().expect("the long triangle is split");
        assert_eq!((split.face_count(), split.vertex_count()), (2, 4));
        assert_eq!(split.vertices()[3], [1.0, 0.0009, 0.0]);
        assert!(same_cycle(split.face(0), &[0, 3, 2]));
        assert!(same_cycle(split.face(1), &[3, 1, 2]));
        assert!(out[1].is_none());
    }

    #[test]
    fn a_pair_across_two_meshes_moves_the_later_one_onto_the_earlier() {
        // Rhino 8, 13 December: the later quad's near corners moved onto the earlier quad's edge; its far
        // corners stayed; the earlier quad was unchanged.
        let first = quad(20.0, 21.0);
        let second = quad(21.0009, 22.0009);
        let out = Mesh::with_edges_matched_across(&[&first, &second], 0.001);
        assert!(out[0].is_none());
        let moved = out[1].as_ref().expect("the later quad moves");
        assert_eq!(moved.vertices()[0], [21.0, 0.0, 0.0]);
        assert_eq!(moved.vertices()[3], [21.0, 1.0, 0.0]);
        assert_eq!(moved.vertices()[1], [22.0009, 0.0, 0.0]);
        assert_eq!(moved.face_count(), 1);
    }

    #[test]
    fn a_closed_mesh_has_no_open_edges_to_match() {
        let mesh = cube();
        let (matched, changed) = mesh.with_edges_matched(1.0);
        assert!(!changed);
        assert_eq!(matched.face_count(), mesh.face_count());
    }
}
