//! MatchMeshEdge: RhinoCommon's `Mesh.MatchEdges(distance, rachet)`, which moves the open edges of a
//! mesh into line with the open edges near them.
//!
//! Measured in Rhino 8 on 12 December 2026, headless, in memory, through `Mesh.MatchEdges(0.05, ...)`.
//! The command's own prompts and defaults are **to confirm on screen**.
//!
//! - **Pairs:** two open edges within the distance match. An end of the later edge that lies within the
//!   distance of an end of the earlier one moves onto it; the edge with the lower vertex indices stays.
//!   Edges at x = 2.00 and x = 2.02 with distance 0.05: the second edge's ends move to x = 2.00, and the
//!   answer is true. At x = 2.10 nothing moves, and the answer is false.
//! - **Inclusive:** a gap equal to the distance matches (0.05 at 0.05 moved; 0.06 at 0.05 did not).
//! - **One end alone:** an end moves when only it is within the distance of the other edge.
//! - **T-junction:** an open vertex within the distance of the middle of another open edge splits the
//!   face on that edge into two triangles, from the vertex to the face's opposite corner. The vertex
//!   keeps its place, and nothing is inserted on the edge. Measured with the short edges of a triangle
//!   meeting at (1, 0.05) above the middle of the long edge (0,0)-(2,0) of the face with apex (1,-1): 3
//!   faces and 9 points became 4 faces and 12 points. With the two short edges sharing their point, 8
//!   points became 11.
//! - **Points:** the two new triangles take fresh points, and the split face's old points go when no
//!   other face uses them. That is why one split adds one face and three points.
//! - **Not done:** `rachet`. On a three-edge case it changed the point count (12 without it, 10 with it);
//!   it changed nothing on the pair or the T-junction. Also not done: a split of a face that is not a
//!   triangle, a second split on a face already split, and a distance of zero or less. The search is
//!   quadratic in the number of open edges.

use std::collections::{HashMap, HashSet};

use crate::mesh::{NewCorner, index};
use crate::{Mesh, Point};

/// A gap counts as the distance however the sums round.
const SLACK: f64 = 1e-9;

impl Mesh {
    /// The mesh with its open edges matched within `distance`, and whether any end moved or any face
    /// split. See the module notes.
    #[must_use]
    // CUSTOM MESH OPERATION: match-mesh-edges
    pub fn with_edges_matched(&self, distance: f64) -> (Self, bool) {
        if distance.is_nan() || distance <= 0.0 {
            return (self.clone(), false);
        }
        let mut naked: Vec<[u32; 2]> = self
            .naked_edges()
            .into_iter()
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        naked.sort_unstable();
        let moved = moved_ends(self, &naked, distance);
        let mut changed = moved.iter().any(Option::is_some);
        let mut mesh = self.clone();
        if changed {
            let vertices: Vec<Point> = moved
                .iter()
                .zip(self.vertices())
                .map(|(m, &p)| m.unwrap_or(p))
                .collect();
            mesh = self.with_vertices(vertices, self.normals().clone());
        }
        let splits = t_splits(&mesh, &naked, distance);
        if !splits.is_empty() {
            mesh = split_faces(&mesh, &splits);
            changed = true;
        }
        (mesh, changed)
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

/// The mesh with each face in `splits` replaced by two triangles from its split point, whose corners
/// are fresh points, and every other face kept with its points. Points no face uses any more go.
fn split_faces(mesh: &Mesh, splits: &HashMap<usize, (usize, u32)>) -> Mesh {
    let first = first_corners(mesh);
    let mut kept: Vec<u32> = Vec::new();
    let mut shared: Vec<Option<u32>> = vec![None; mesh.vertex_count()];
    let mut faces: Vec<Vec<NewCorner>> = Vec::new();
    for face in 0..mesh.face_count() {
        let start = mesh.face_range(face).start;
        let ring = mesh.face(face);
        if let Some(&(k, point)) = splits.get(&face) {
            let from_point = first[point as usize];
            let (pk, qk, sk) = (k, (k + 1) % 3, (k + 2) % 3);
            let mut fresh_corner = |v: u32, from: usize| NewCorner {
                vertex: fresh(&mut kept, v),
                from,
                flip: false,
            };
            faces.push(vec![
                fresh_corner(ring[pk], start + pk),
                fresh_corner(point, from_point),
                fresh_corner(ring[sk], start + sk),
            ]);
            faces.push(vec![
                fresh_corner(point, from_point),
                fresh_corner(ring[qk], start + qk),
                fresh_corner(ring[sk], start + sk),
            ]);
        } else {
            faces.push(
                ring.iter()
                    .enumerate()
                    .map(|(k, &v)| NewCorner {
                        vertex: share(&mut kept, &mut shared, v),
                        from: start + k,
                        flip: false,
                    })
                    .collect(),
            );
        }
    }
    mesh.rebuilt(&kept, &faces)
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

/// The new vertex for old vertex `v`, made once and shared by the faces that keep it.
fn share(kept: &mut Vec<u32>, shared: &mut [Option<u32>], v: u32) -> u32 {
    *shared[v as usize].get_or_insert_with(|| fresh(kept, v))
}

/// A new vertex that is a copy of old vertex `v`.
fn fresh(kept: &mut Vec<u32>, v: u32) -> u32 {
    kept.push(v);
    index(kept.len() - 1)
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

    /// The unwelded T-junction of Rhino 8 (12 December 2026): the long face (0,0), (2,0), (1,-1), and two
    /// triangles whose short edges meet at (1, `gap`).
    fn unwelded_t(gap: f64) -> Mesh {
        mesh_of(
            vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [1.0, -1.0, 0.0],
                [0.0, gap, 0.0],
                [1.0, gap, 0.0],
                [0.5, 1.0, 0.0],
                [1.0, gap, 0.0],
                [2.0, gap, 0.0],
                [1.5, 1.0, 0.0],
            ],
            vec![vec![0, 1, 2], vec![3, 4, 5], vec![6, 7, 8]],
        )
    }

    /// The same T-junction, with the two short edges sharing their point at (1, `gap`).
    fn welded_t(gap: f64) -> Mesh {
        mesh_of(
            vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [1.0, -1.0, 0.0],
                [0.0, gap, 0.0],
                [1.0, gap, 0.0],
                [0.5, 1.0, 0.0],
                [2.0, gap, 0.0],
                [1.5, 1.0, 0.0],
            ],
            vec![vec![0, 1, 2], vec![3, 4, 5], vec![4, 6, 7]],
        )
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
    fn a_t_junction_splits_the_long_face_and_keeps_the_vertex_in_place() {
        // Rhino 8, gap 0.05 at distance 0.05: 3 faces and 9 points became 4 faces and 12 points, and
        // the point at (1, 0.05) is still there, four times.
        let (matched, changed) = unwelded_t(0.05).with_edges_matched(0.05);
        assert!(changed);
        assert_eq!((matched.face_count(), matched.vertex_count()), (4, 12));
        let at_middle = matched
            .vertices()
            .iter()
            .filter(|&&p| p == [1.0, 0.05, 0.0])
            .count();
        assert_eq!(at_middle, 4);
    }

    #[test]
    fn a_t_junction_with_a_shared_point_gives_one_face_and_three_points() {
        // Rhino 8, the short edges sharing their point: 3 faces and 8 points became 4 faces and 11.
        let (matched, changed) = welded_t(0.05).with_edges_matched(0.05);
        assert!(changed);
        assert_eq!((matched.face_count(), matched.vertex_count()), (4, 11));
    }

    #[test]
    fn a_t_junction_beyond_the_distance_is_left_alone() {
        // Rhino 8, gap 0.06 at distance 0.05: nothing changed.
        let mesh = unwelded_t(0.06);
        let (matched, changed) = mesh.with_edges_matched(0.05);
        assert!(!changed);
        assert_eq!((matched.face_count(), matched.vertex_count()), (3, 9));
    }

    #[test]
    fn a_closed_mesh_has_no_open_edges_to_match() {
        let mesh = cube();
        let (matched, changed) = mesh.with_edges_matched(1.0);
        assert!(!changed);
        assert_eq!(matched.face_count(), mesh.face_count());
    }
}
