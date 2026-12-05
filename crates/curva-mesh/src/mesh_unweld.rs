//! Rhino 8's `UnweldEdge` for meshes. Measured on a welded 4 m mesh box of 2 × 2 × 2 faces
//! (23 November 2026), and on fans of tilted faces round a point, half fans and a strip with a
//! wall, some with faces already apart (5 and 6 December 2026); RhinoCommon picks of topology
//! edges, `-UnweldEdge` with its starting options ModifyNormals=Yes and SharpCorners=Yes:
//!
//! - the picked edges are worked one at a time in topology order (by their ends' places, lower
//!   first), whatever order they were picked in; an edge with one face is left alone;
//! - at each end of an edge, the lower first, face A is the face the edge leaves that end in and
//!   face B the other. From each, two walks go round the point away from the edge, across its
//!   edges, and stop before the other face, at a picked edge or at a border. The side walk also
//!   stops at an edge whose faces share no vertex at either end (openNURBS's `IsUnweldedEdge`);
//!   the vertex walk also stops where the next face is on another vertex there;
//! - A's vertex walk, less B's side walk, gets a new vertex, then B's vertex walk another. Faces
//!   in neither keep theirs. So each end of each edge gets two new vertices, even where its faces
//!   were apart already: one made at an earlier edge is made again, and the earlier one goes;
//! - with ModifyNormals each new vertex takes the plain sum of its vertex walk's face normals,
//!   which can count faces it does not get: in a fan cut by one edge, both walks run all round.
//!   Without it, each copy keeps the old normal. Kept vertices keep theirs;
//! - vertices no face uses go, ones unused from the start too. Kept vertices come first, in their
//!   old order, then the new ones in the order made.
//!
//! On the box one edge makes 26 vertices 28, two in a row 29; at the end where four faces meet the
//! new normals are (−0.447, −0.894, 0) and (−0.894, −0.447, 0). SharpCorners changed nothing in
//! these cases and is not here. Not measured: edges with three or more faces, where walks stop.

use crate::mesh::Attribute;
use crate::triangulate::newell_normal;
use crate::{Mesh, MeshError, Point};
use std::collections::{BTreeMap, BTreeSet};

fn index(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

fn unit(s: Point) -> Point {
    let l = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
    if l > 0.0 { s.map(|c| c / l) } else { s }
}

/// An edge by its ends' places, lower first.
type Key = (u32, u32);

fn key(a: u32, b: u32) -> Key {
    (a.min(b), a.max(b))
}

/// Where a walk round a point stops, besides before the other face, at a picked edge and at a
/// border.
#[derive(Clone, Copy)]
enum Walk {
    /// Also at an edge whose two faces share no vertex at either end.
    Side,
    /// Also where the next face is on another vertex at the point.
    Vertex,
}

/// Per-vertex `values` for vertices copying the old vertices `from`; others as they were.
fn carried<T: Clone>(values: &Attribute<T>, from: &[u32]) -> Attribute<T> {
    match values {
        Attribute::PerVertex(v) => {
            Attribute::PerVertex(from.iter().map(|&s| v[s as usize].clone()).collect())
        }
        other => other.clone(),
    }
}

/// An unwelding under way: the mesh's faces by place, and each face corner's vertex so far.
struct Unwelding<'a> {
    mesh: &'a Mesh,
    /// Each face's places, in its order.
    rings: Vec<Vec<u32>>,
    /// The faces on each edge, in face order.
    faces_on: BTreeMap<Key, Vec<usize>>,
    picked: BTreeSet<Key>,
    /// Each face's unit normal.
    normals: Vec<Point>,
    corners: Vec<u32>,
    /// Each new vertex: the old vertex it copies, and the normal of its walk.
    made: Vec<(u32, Point)>,
}

impl<'a> Unwelding<'a> {
    fn new(mesh: &'a Mesh, edges: &[[u32; 2]]) -> Self {
        let place = mesh.places();
        let rings: Vec<Vec<u32>> = mesh
            .faces()
            .map(|ring| ring.iter().map(|&v| place[v as usize]).collect())
            .collect();
        let mut faces_on: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
        for (f, ring) in rings.iter().enumerate() {
            for (k, &a) in ring.iter().enumerate() {
                let b = ring[(k + 1) % ring.len()];
                faces_on.entry(key(a, b)).or_default().push(f);
            }
        }
        let picked = edges
            .iter()
            .filter_map(|&[a, b]| Some(key(*place.get(a as usize)?, *place.get(b as usize)?)))
            .filter(|edge| faces_on.get(edge).is_some_and(|faces| faces.len() == 2))
            .collect();
        let normals = mesh
            .faces()
            .map(|ring| {
                let points: Vec<Point> =
                    ring.iter().map(|&v| mesh.vertices()[v as usize]).collect();
                unit(newell_normal(&points))
            })
            .collect();
        Self {
            mesh,
            rings,
            faces_on,
            picked,
            normals,
            corners: mesh.corners().to_vec(),
            made: Vec::new(),
        }
    }

    /// Face `f`'s corner at place `v`, as an index into the corners.
    fn corner(&self, f: usize, v: u32) -> Option<usize> {
        let k = self.rings[f].iter().position(|&p| p == v)?;
        Some(self.mesh.face_range(f).start + k)
    }

    /// The vertex face `f` is on at place `v`.
    fn vertex(&self, f: usize, v: u32) -> Option<u32> {
        self.corner(f, v).map(|c| self.corners[c])
    }

    /// Whether face `f` runs from place `v` to place `o`.
    fn runs(&self, f: usize, v: u32, o: u32) -> bool {
        let ring = &self.rings[f];
        let next = |k: usize| ring[(k + 1) % ring.len()];
        ring.iter()
            .position(|&p| p == v)
            .is_some_and(|k| next(k) == o)
    }

    /// The faces met going round place `v` from face `start`, away from its edge to place
    /// `from`, until face `stop` or an edge where `walk` stops.
    fn walk(&self, v: u32, from: u32, start: usize, stop: usize, walk: Walk) -> Vec<usize> {
        let mut out = vec![start];
        let (mut face, mut came) = (start, from);
        while let Some(k) = self.rings[face].iter().position(|&p| p == v) {
            let ring = &self.rings[face];
            let n = ring.len();
            let (before, after) = (ring[(k + n - 1) % n], ring[(k + 1) % n]);
            let next = if before == came { after } else { before };
            let edge = key(v, next);
            let Some(&[f, g]) = self.faces_on.get(&edge).map(Vec::as_slice) else {
                break;
            };
            let other = if f == face { g } else { f };
            let stops = match walk {
                Walk::Side => [edge.0, edge.1]
                    .iter()
                    .all(|&w| self.vertex(f, w) != self.vertex(g, w)),
                Walk::Vertex => self.vertex(other, v) != self.vertex(face, v),
            };
            if stops || other == stop || out.contains(&other) || self.picked.contains(&edge) {
                break;
            }
            out.push(other);
            (face, came) = (other, next);
        }
        out
    }

    /// A new vertex at place `v` for the faces `piece`, copying the old vertex under the first,
    /// with the normal of the faces `walk`.
    fn give(&mut self, v: u32, piece: &[usize], walk: &[usize]) {
        let Some(under) = piece.first().and_then(|&f| self.vertex(f, v)) else {
            return;
        };
        let n = self.mesh.vertex_count();
        let old = match (under as usize).checked_sub(n) {
            Some(k) => self.made[k].0,
            None => under,
        };
        let mut sum = [0.0; 3];
        for &f in walk {
            (0..3).for_each(|k| sum[k] += self.normals[f][k]);
        }
        let vertex = index(n + self.made.len());
        self.made.push((old, unit(sum)));
        for &f in piece {
            if let Some(c) = self.corner(f, v) {
                self.corners[c] = vertex;
            }
        }
    }

    /// The picked edge from place `v` to place `o`, on faces `faces`, unwelded at `v`.
    fn end(&mut self, v: u32, o: u32, faces: [usize; 2]) {
        let [f, g] = faces;
        let (a, b) = if self.runs(g, v, o) && !self.runs(f, v, o) {
            (g, f)
        } else {
            (f, g)
        };
        let side_b = self.walk(v, o, b, a, Walk::Side);
        let near_a = self.walk(v, o, a, b, Walk::Vertex);
        let near_b = self.walk(v, o, b, a, Walk::Vertex);
        let piece_a: Vec<usize> = near_a
            .iter()
            .copied()
            .filter(|h| !side_b.contains(h))
            .collect();
        self.give(v, &piece_a, &near_a);
        self.give(v, &near_b, &near_b);
    }

    /// The mesh with each face on its vertices so far and the unused vertices gone; with
    /// `modify_normals`, each new vertex with its walk's normal.
    fn finish(self, modify_normals: bool) -> Result<Mesh, MeshError> {
        let n = self.mesh.vertex_count();
        let mut used = vec![false; n + self.made.len()];
        for &c in &self.corners {
            used[c as usize] = true;
        }
        let mut number = vec![0; used.len()];
        let (mut from, mut fresh) = (Vec::new(), Vec::new());
        for i in (0..used.len()).filter(|&i| used[i]) {
            number[i] = index(from.len());
            let (old, normal) = match i.checked_sub(n) {
                Some(k) => (self.made[k].0, Some(self.made[k].1)),
                None => (index(i), None),
            };
            from.push(old);
            fresh.push(normal);
        }
        let corners: Vec<u32> = self.corners.iter().map(|&c| number[c as usize]).collect();
        let faces: Vec<&[u32]> = (0..self.mesh.face_count())
            .map(|f| &corners[self.mesh.face_range(f)])
            .collect();
        let points: Vec<Point> = from
            .iter()
            .map(|&s| self.mesh.vertices()[s as usize])
            .collect();
        let mut normals = carried(self.mesh.normals(), &from);
        if modify_normals {
            match &mut normals {
                Attribute::PerVertex(values) => {
                    for (value, normal) in values.iter_mut().zip(&fresh) {
                        if let Some(normal) = normal {
                            *value = *normal;
                        }
                    }
                }
                Attribute::PerCorner(values) => {
                    for (value, &c) in values.iter_mut().zip(&corners) {
                        if let Some(normal) = fresh[c as usize] {
                            *value = normal;
                        }
                    }
                }
                Attribute::None => {}
            }
        }
        Mesh::new(points, &faces)?
            .with_normals(normals)?
            .with_texture(carried(self.mesh.texture(), &from))?
            .with_colours(carried(self.mesh.colours(), &from))
    }
}

impl Mesh {
    /// The picked edges unwelded, as Rhino's `UnweldEdge` (see the module notes): each end of
    /// each picked edge gets a new vertex for each side, and with `modify_normals` each new
    /// vertex the plain sum of its side's face normals. Edges are given by their end vertices;
    /// vertices at one place count as one, as Rhino joins faces.
    ///
    /// # Errors
    /// When no picked edge is an inner edge of the mesh.
    pub fn with_edges_unwelded(
        &self,
        edges: &[[u32; 2]],
        modify_normals: bool,
    ) -> Result<Self, MeshError> {
        let mut work = Unwelding::new(self, edges);
        if work.picked.is_empty() {
            return Err(MeshError::UnusableEdge {
                edge: edges.first().copied().unwrap_or([0, 0]),
            });
        }
        for (p, q) in work.picked.clone() {
            let faces = [work.faces_on[&(p, q)][0], work.faces_on[&(p, q)][1]];
            work.end(p, q, faces);
            work.end(q, p, faces);
        }
        work.finish(modify_normals)
    }
}

#[cfg(test)]
#[allow(clippy::approx_constant)] // normals rounded to 4 places, as compared
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_3, FRAC_PI_4};

    /// Rhino's 4 m mesh box of 2 × 2 × 2 faces at x = 200, welded, with its normals.
    fn mesh_box() -> Mesh {
        let subd = crate::SubD::subd_box(
            &crate::Frame {
                origin: [200.0, 0.0, 0.0],
                ..crate::Frame::world()
            },
            [4.0; 3],
            [2, 2, 2],
        );
        subd.cage().clone().with_rebuilt_normals()
    }

    fn at(mesh: &Mesh, p: Point) -> u32 {
        index(mesh.vertices().iter().position(|&q| q == p).unwrap())
    }

    /// The normals at the vertices at `p`, rounded, sorted.
    fn normals_at(mesh: &Mesh, p: Point) -> Vec<[f64; 3]> {
        let Attribute::PerVertex(n) = mesh.normals() else {
            panic!("per-vertex normals")
        };
        let mut out: Vec<[f64; 3]> = (0..mesh.vertex_count())
            .filter(|&v| mesh.vertices()[v] == p)
            .map(|v| n[v].map(|c| (c * 1e4).round() / 1e4))
            .collect();
        out.sort_by(|a, b| a.partial_cmp(b).unwrap());
        out
    }

    #[test]
    fn one_folded_edge_unwelds_as_in_rhino() {
        let mesh = mesh_box();
        assert_eq!(mesh.vertex_count(), 26);
        let edge = [at(&mesh, [200.0, 0.0, 0.0]), at(&mesh, [200.0, 0.0, 2.0])];
        let out = mesh.with_edges_unwelded(&[edge], true).unwrap();
        assert_eq!((out.vertex_count(), out.face_count()), (28, 24));
        assert_eq!(
            normals_at(&out, [200.0, 0.0, 2.0]),
            vec![[-0.8944, -0.4472, 0.0], [-0.4472, -0.8944, 0.0]]
        );
        assert_eq!(
            normals_at(&out, [200.0, 0.0, 0.0]),
            vec![[-0.7071, 0.0, -0.7071], [0.0, -0.7071, -0.7071]]
        );
        let kept = mesh.with_edges_unwelded(&[edge], false).unwrap();
        assert_eq!(
            normals_at(&kept, [200.0, 0.0, 2.0]),
            vec![[-0.7071, -0.7071, 0.0]; 2]
        );
    }

    #[test]
    fn two_edges_in_a_row_unweld_as_in_rhino() {
        let mesh = mesh_box();
        let p = |z: f64| at(&mesh, [200.0, 0.0, z]);
        let out = mesh
            .with_edges_unwelded(&[[p(0.0), p(2.0)], [p(2.0), p(4.0)]], true)
            .unwrap();
        assert_eq!((out.vertex_count(), out.face_count()), (29, 24));
        assert_eq!(
            normals_at(&out, [200.0, 0.0, 2.0]),
            vec![[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]]
        );
        assert_eq!(
            normals_at(&out, [200.0, 0.0, 4.0]),
            vec![[-0.7071, 0.0, 0.7071], [0.0, -0.7071, 0.7071]]
        );
        assert_eq!(out.edge_count(), mesh.edge_count(), "faces still join");
    }

    #[test]
    fn a_flat_run_copies_every_point() {
        let mesh = mesh_box();
        let p = |z: f64| at(&mesh, [202.0, 0.0, z]);
        let out = mesh
            .with_edges_unwelded(&[[p(0.0), p(2.0)], [p(2.0), p(4.0)]], true)
            .unwrap();
        assert_eq!(out.vertex_count(), 29);
    }

    /// Rhino's printout of numbered points or normals, "0(x,y,z) 1(x,y,z) …".
    fn printed(s: &str) -> Vec<Point> {
        s.split_whitespace()
            .map(|item| {
                let inside = &item[item.find('(').unwrap() + 1..item.len() - 1];
                let v: Vec<f64> = inside.split(',').map(|c| c.parse().unwrap()).collect();
                [v[0], v[1], v[2]]
            })
            .collect()
    }

    /// Rhino's printout of faces, "(0,1,2) (0,2,3,4) …".
    fn printed_faces(s: &str) -> Vec<Vec<u32>> {
        s.split_whitespace()
            .map(|f| {
                let inside = f.trim_matches(['(', ')']);
                inside.split(',').map(|c| c.parse().unwrap()).collect()
            })
            .collect()
    }

    /// A measured mesh: `points`, with Rhino's faces and vertex normals.
    fn measured(points: &[Point], faces: &str, normals: &str) -> Mesh {
        Mesh::new(points.to_vec(), &printed_faces(faces))
            .unwrap()
            .with_normals(Attribute::PerVertex(printed(normals)))
            .unwrap()
    }

    /// Checks that `out` is Rhino's result: its points are `points[k]` for each `k` in `kept`,
    /// and its faces and normals Rhino's (normals to Rhino's 4 places, from single-precision
    /// points away from the origin).
    fn rhinos(out: &Mesh, points: &[Point], kept: &[usize], faces: &str, normals: &str) {
        let want: Vec<Point> = kept.iter().map(|&k| points[k]).collect();
        assert_eq!(out.vertices(), &want[..], "points");
        let got: Vec<Vec<u32>> = out.faces().map(<[u32]>::to_vec).collect();
        assert_eq!(got, printed_faces(faces), "faces");
        let Attribute::PerVertex(n) = out.normals() else {
            panic!("per-vertex normals")
        };
        let want = printed(normals);
        assert_eq!(n.len(), want.len(), "normals");
        for (k, (a, b)) in n.iter().zip(&want).enumerate() {
            let near = (0..3).all(|i| (a[i] - b[i]).abs() < 3e-4);
            assert!(near, "normal {k}: {a:?}, Rhino's {b:?}");
        }
    }

    /// Six uneven tilted triangles round point 0, as measured (`847-weld-v9.py`).
    fn fan() -> Vec<Point> {
        let r = [1.0, 1.5, 0.8, 1.2, 1.0, 1.3];
        let z = [0.0, 0.2, -0.1, 0.3, 0.0, -0.2];
        let mut points = vec![[0.0, 0.0, 0.1]];
        for (k, (r, z)) in (0u32..).zip(r.into_iter().zip(z)) {
            let t = f64::from(k) * FRAC_PI_3;
            points.push([r * t.cos(), r * t.sin(), z]);
        }
        points
    }

    const FAN: &str = "(0,1,2) (0,2,3) (0,3,4) (0,4,5) (0,5,6) (0,6,1)";
    const FAN_NORMALS: &str = "0(0.0584,-0.0469,0.9972) 1(0.0981,-0.1682,0.9809) \
        2(-0.1037,-0.0167,0.9945) 3(-0.0760,0.2358,0.9688) 4(0.1639,0.0784,0.9834) \
        5(0.1442,-0.1953,0.9701) 6(0.1124,-0.1947,0.9744)";

    #[test]
    fn one_edge_into_a_fan_numbers_as_rhino() {
        // Rhino 8: point 0 parts into face 0 alone and the rest; face 0's vertex sums the
        // normals of faces 0 to 4, its walk round the point.
        let p = fan();
        let out = measured(&p, FAN, FAN_NORMALS)
            .with_edges_unwelded(&[[0, 1]], true)
            .unwrap();
        rhinos(
            &out,
            &p,
            &[2, 3, 4, 5, 6, 0, 0, 1, 1],
            "(5,8,0) (6,0,1) (6,1,2) (6,2,3) (6,3,4) (6,4,7)",
            "0(-0.1037,-0.0167,0.9945) 1(-0.0760,0.2358,0.9688) 2(0.1639,0.0784,0.9834) \
             3(0.1442,-0.1953,0.9701) 4(0.1124,-0.1947,0.9744) 5(0.0500,-0.0142,0.9986) \
             6(0.0499,-0.0289,0.9983) 7(0.0974,-0.2034,0.9742) 8(0.0986,-0.1329,0.9862)",
        );
    }

    #[test]
    fn edges_go_in_topology_order_not_pick_order() {
        let p = fan();
        let mesh = measured(&p, FAN, FAN_NORMALS);
        for edges in [[[0, 1], [0, 4]], [[0, 4], [0, 1]]] {
            let out = mesh.with_edges_unwelded(&edges, true).unwrap();
            rhinos(
                &out,
                &p,
                &[2, 3, 5, 6, 1, 1, 0, 0, 4, 4],
                "(7,5,0) (7,0,1) (7,1,8) (6,9,2) (6,2,3) (6,3,4)",
                "0(-0.1037,-0.0167,0.9945) 1(-0.0760,0.2358,0.9688) 2(0.1442,-0.1953,0.9701) \
                 3(0.1124,-0.1947,0.9744) 4(0.0974,-0.2034,0.9742) 5(0.0986,-0.1329,0.9862) \
                 6(0.1286,-0.1980,0.9717) 7(-0.0167,0.1122,0.9936) 8(0.1537,0.3549,0.9222) \
                 9(0.1609,-0.2044,0.9656)",
            );
        }
    }

    #[test]
    fn three_edges_into_a_fan_remake_earlier_copies() {
        let p = fan();
        let out = measured(&p, FAN, FAN_NORMALS)
            .with_edges_unwelded(&[[0, 1], [0, 3], [0, 5]], true)
            .unwrap();
        rhinos(
            &out,
            &p,
            &[2, 4, 6, 1, 1, 0, 3, 3, 0, 0, 5, 5],
            "(5,4,0) (5,0,6) (9,7,1) (9,1,10) (8,11,2) (8,2,3)",
            "0(-0.1037,-0.0167,0.9945) 1(0.1639,0.0784,0.9834) 2(0.1124,-0.1947,0.9744) \
             3(0.0974,-0.2034,0.9742) 4(0.0986,-0.1329,0.9862) 5(-0.1037,-0.0167,0.9945) \
             6(-0.3004,0.1004,0.9485) 7(0.1537,0.3549,0.9222) 8(0.1124,-0.1947,0.9744) \
             9(0.1639,0.0784,0.9834) 10(0.1609,-0.2044,0.9656) 11(0.1274,-0.1861,0.9742)",
        );
        // A border edge changes nothing in Rhino.
        let mesh = measured(&p, FAN, FAN_NORMALS);
        assert!(mesh.with_edges_unwelded(&[[2, 3]], true).is_err());
    }

    #[test]
    fn half_fans_unweld_as_in_rhino() {
        // Three faces round a border point, point 5 used by no face: it goes.
        let c: Vec<Point> = std::iter::once([0.0; 3])
            .chain((0u32..4).map(|k| {
                let t = f64::from(k) * FRAC_PI_3;
                [t.cos(), t.sin(), 0.1 * f64::from(k * k)]
            }))
            .chain([[3.0, 3.0, 0.0]])
            .collect();
        let mesh = measured(
            &c,
            "(0,1,2) (0,2,3) (0,3,4)",
            "0(0.3326,-0.1190,0.9355) 1(0.0000,-0.1147,0.9934) 2(0.1403,-0.1931,0.9711) \
             3(0.4902,-0.1160,0.8639) 4(0.6683,0.0429,0.7426) 5(0.0000,0.0000,1.0000)",
        );
        rhinos(
            &mesh.with_edges_unwelded(&[[0, 3]], true).unwrap(),
            &c,
            &[1, 2, 4, 0, 0, 3, 3],
            "(4,0,1) (4,1,5) (3,6,2)",
            "0(0.0000,-0.1147,0.9934) 1(0.1403,-0.1931,0.9711) 2(0.6683,0.0429,0.7426) \
             3(0.6683,0.0429,0.7426) 4(0.1403,-0.1931,0.9711) 5(0.2770,-0.2665,0.9232) \
             6(0.6683,0.0429,0.7426)",
        );
        // Four faces round a border point, two edges: the first edge's copy at point 0 is made
        // again at the second.
        let d: Vec<Point> = std::iter::once([0.0; 3])
            .chain((0u32..5).map(|k| {
                let t = f64::from(k) * FRAC_PI_4;
                [t.cos(), t.sin(), 0.05 * f64::from(k * (5 - k))]
            }))
            .collect();
        let mesh = measured(
            &d,
            "(0,1,2) (0,2,3) (0,3,4) (0,4,5)",
            "0(0.0818,-0.2658,0.9605) 1(0.0000,-0.2722,0.9623) 2(0.0082,-0.2798,0.9600) \
             3(0.0674,-0.2867,0.9556) 4(0.1551,-0.2504,0.9556) 5(0.1915,-0.2148,0.9577)",
        );
        rhinos(
            &mesh.with_edges_unwelded(&[[0, 2], [0, 4]], true).unwrap(),
            &d,
            &[1, 3, 5, 0, 2, 2, 0, 0, 4, 4],
            "(3,0,4) (7,5,1) (7,1,8) (6,9,2)",
            "0(0.0000,-0.2722,0.9623) 1(0.0674,-0.2867,0.9556) 2(0.1915,-0.2148,0.9577) \
             3(0.0000,-0.2722,0.9623) 4(0.0000,-0.2722,0.9623) 5(0.0164,-0.2873,0.9577) \
             6(0.1915,-0.2148,0.9577) 7(0.0674,-0.2867,0.9556) 8(0.1182,-0.2853,0.9511) \
             9(0.1915,-0.2148,0.9577)",
        );
    }

    #[test]
    fn a_narrow_and_a_wide_face_count_the_same() {
        // A narrow tilted triangle, a wide flat quad and a wall: the quad and the wall's copy
        // sums their two normals, not weighted by their corners (110 and 90 degrees).
        let w = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.5, 1.2, 0.0],
            [-0.34202, 0.93969, 0.0],
            [0.93969, -0.34202, 0.02992],
            [-0.34202, 0.93969, -1.0],
            [0.0, 0.0, -1.0],
        ];
        let mesh = measured(
            &w,
            "(0,4,1) (0,1,2,3) (0,3,5,6)",
            "0(-0.4231,-0.1148,0.8988) 1(0.0000,0.0436,0.9990) 2(0.0000,0.0000,1.0000) \
             3(-0.6645,-0.2418,0.7071) 4(0.0000,0.0871,0.9962) 5(-0.9397,-0.3420,0.0000) \
             6(-0.9397,-0.3420,0.0000)",
        );
        rhinos(
            &mesh.with_edges_unwelded(&[[0, 1]], true).unwrap(),
            &w,
            &[2, 3, 4, 5, 6, 0, 0, 1, 1],
            "(6,2,7) (5,8,0,1) (5,1,3,4)",
            "0(0.0000,0.0000,1.0000) 1(-0.6645,-0.2418,0.7071) 2(0.0000,0.0871,0.9962) \
             3(-0.9397,-0.3420,0.0000) 4(-0.9397,-0.3420,0.0000) 5(-0.6645,-0.2418,0.7071) \
             6(0.0000,0.0871,0.9962) 7(0.0000,0.0871,0.9962) 8(0.0000,0.0000,1.0000)",
        );
    }

    #[test]
    fn faces_already_apart_stop_the_walks_as_in_rhino() {
        // The fan with a copy (7) of point 0. Faces 4 and 5 on it: face 2 parts alone, and face
        // 3 stays on point 0, its vertex walk ending at the copy and B's side walk crossing it.
        let mut p = fan();
        p.push(p[0]);
        let mesh = measured(
            &p,
            "(0,1,2) (0,2,3) (0,3,4) (0,4,5) (7,5,6) (7,6,1)",
            "0(0.0295,0.0309,0.9991) 1(0.0981,-0.1682,0.9809) 2(-0.1037,-0.0167,0.9945) \
             3(-0.0760,0.2358,0.9688) 4(0.1639,0.0784,0.9834) 5(0.1442,-0.1953,0.9701) \
             6(0.1124,-0.1947,0.9744) 7(0.1124,-0.1947,0.9744)",
        );
        rhinos(
            &mesh.with_edges_unwelded(&[[0, 3]], true).unwrap(),
            &p,
            &[0, 1, 2, 4, 5, 6, 7, 0, 0, 3, 3],
            "(8,1,2) (8,2,9) (7,10,3) (0,3,4) (6,4,5) (6,5,1)",
            "0(0.0295,0.0309,0.9991) 1(0.0981,-0.1682,0.9809) 2(-0.1037,-0.0167,0.9945) \
             3(0.1639,0.0784,0.9834) 4(0.1442,-0.1953,0.9701) 5(0.1124,-0.1947,0.9744) \
             6(0.1124,-0.1947,0.9744) 7(0.1639,0.0784,0.9834) 8(-0.1037,-0.0167,0.9945) \
             9(-0.3004,0.1004,0.9485) 10(0.1537,0.3549,0.9222)",
        );
        // Face 0 alone on the copy, apart at point 0 only: face 3 parts alone.
        let mesh = measured(
            &p,
            "(7,1,2) (0,2,3) (0,3,4) (0,4,5) (0,5,6) (0,6,1)",
            "0(0.0499,-0.0289,0.9983) 1(0.0981,-0.1682,0.9809) 2(-0.1037,-0.0167,0.9945) \
             3(-0.0760,0.2358,0.9688) 4(0.1639,0.0784,0.9834) 5(0.1442,-0.1953,0.9701) \
             6(0.1124,-0.1947,0.9744) 7(0.0986,-0.1329,0.9862)",
        );
        rhinos(
            &mesh.with_edges_unwelded(&[[0, 4]], true).unwrap(),
            &p,
            &[0, 1, 2, 3, 5, 6, 7, 0, 0, 4, 4],
            "(6,1,2) (8,2,3) (8,3,9) (7,10,4) (0,4,5) (0,5,1)",
            "0(0.0499,-0.0289,0.9983) 1(0.0981,-0.1682,0.9809) 2(-0.1037,-0.0167,0.9945) \
             3(-0.0760,0.2358,0.9688) 4(0.1442,-0.1953,0.9701) 5(0.1124,-0.1947,0.9744) \
             6(0.0986,-0.1329,0.9862) 7(0.1286,-0.1980,0.9717) 8(-0.0760,0.2358,0.9688) \
             9(0.1537,0.3549,0.9222) 10(0.1609,-0.2044,0.9656)",
        );
    }

    #[test]
    fn a_second_unweld_stops_at_edges_apart_at_both_ends() {
        // Rhino 8: edge 0-1 into the fan, then old edge 0-4 of the result. Old edge 0-1 is now
        // apart at both ends, so the side walks stop there and faces 3 to 5 part together.
        let p = fan();
        let first = measured(&p, FAN, FAN_NORMALS)
            .with_edges_unwelded(&[[0, 1]], true)
            .unwrap();
        rhinos(
            &first.with_edges_unwelded(&[[6, 2]], true).unwrap(),
            &p,
            &[2, 3, 5, 6, 0, 1, 1, 4, 4, 0, 0],
            "(4,6,0) (10,0,1) (10,1,7) (9,8,2) (9,2,3) (9,3,5)",
            "0(-0.1037,-0.0167,0.9945) 1(-0.0760,0.2358,0.9688) 2(0.1442,-0.1953,0.9701) \
             3(0.1124,-0.1947,0.9744) 4(0.0500,-0.0142,0.9986) 5(0.0974,-0.2034,0.9742) \
             6(0.0986,-0.1329,0.9862) 7(0.1537,0.3549,0.9222) 8(0.1609,-0.2044,0.9656) \
             9(0.1286,-0.1980,0.9717) 10(-0.0760,0.2358,0.9688)",
        );
    }
}
