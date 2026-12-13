//! Rhino 8's `Unweld`: a mesh comes apart along the edges where its faces fold by more than an
//! angle, each side of such an edge on vertices of its own, so it shades with a hard edge there.
//!
//! Measured in real Rhino 8 (5 December 2026) on welded and unwelded boxes, folded strips, a
//! roof, flat pairs already apart, and three or four faces on one edge:
//!
//! - Round each place (vertices at one position count as one) Rhino takes the faces in the order
//!   of its `SortEdges` (see `round`). Two faces in a row stay together when they use the same
//!   vertex there and their normals turn by no more than the angle, unless the edge between them
//!   has more than two faces. The runs between partings are the place's pieces, the first starting
//!   at the first parting.
//! - A place whose faces make one piece keeps its vertex. A place of two or more pieces gets a new
//!   vertex for each, even where its faces were apart already: a flat pair apart stays apart,
//!   renumbered.
//! - The kept vertices come first, in their order, then the new ones, place by place in the order
//!   of each place's first vertex, and piece by piece. Vertices no face uses go.
//! - A new vertex takes its piece's old vertex's texture coordinate and colour, and with
//!   ModifyNormals the sum of its faces' unit normals made unit (not weighted by corner angle: a
//!   narrow face counts as much as a wide one); without, the old vertex's normal. Kept vertices
//!   keep theirs.
//! - Faces keep their order and their first corners. An angle above every fold changes nothing.

use crate::mesh::{Attribute, index};
use crate::triangulate::newell_normal;
use crate::{Mesh, MeshError, Point};
use std::collections::{BTreeMap, BTreeSet};

/// A face corner at a place: its face, where it sits in the mesh's corners, its vertex, and the
/// places before and after it round the face.
#[derive(Clone, Copy, Debug)]
struct Corner {
    face: usize,
    at: usize,
    vertex: u32,
    before: u32,
    after: u32,
}

/// How a face in Rhino's order round a place meets the face before it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Link {
    /// Across the edge to this place.
    Edge(u32),
    /// Across a jump in the order, to the faces of an edge the walk round the place missed.
    Jump,
    /// Never together: the open ends of the order.
    Apart,
}

/// The faces along each edge, by the places at its ends (lower first), in face order.
type EdgeFaces = BTreeMap<(u32, u32), Vec<usize>>;

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

fn faces_along(faces_on: &EdgeFaces, a: u32, b: u32) -> &[usize] {
    faces_on.get(&key(a, b)).map_or(&[], Vec::as_slice)
}

fn unit(s: Point) -> Point {
    let l = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
    if l > 0.0 { s.map(|c| c / l) } else { s }
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Each place's face corners, by the place's first vertex, and the faces along each edge.
fn corners_round(mesh: &Mesh, place: &[u32]) -> (BTreeMap<u32, Vec<Corner>>, EdgeFaces) {
    let mut fans: BTreeMap<u32, Vec<Corner>> = BTreeMap::new();
    let mut faces_on = EdgeFaces::new();
    for f in 0..mesh.face_count() {
        let ring = mesh.face(f);
        let n = ring.len();
        let at = |k: usize| place[ring[k % n] as usize];
        for (k, c) in mesh.face_range(f).enumerate() {
            let (before, here, after) = (at(k + n - 1), at(k), at(k + 1));
            fans.entry(here).or_default().push(Corner {
                face: f,
                at: c,
                vertex: ring[k],
                before,
                after,
            });
            if here != after {
                let along = faces_on.entry(key(here, after)).or_default();
                if along.last() != Some(&f) {
                    along.push(f);
                }
            }
        }
    }
    (fans, faces_on)
}

/// The corner of `fan` that face `f` has on the edge to place `n`.
fn corner_on(fan: &[Corner], f: usize, n: u32) -> Option<usize> {
    fan.iter()
        .position(|c| c.face == f && (c.before == n || c.after == n))
}

/// Rhino's walk round place `v` from the edge to `start`: into the lowest-numbered face on that
/// edge, then from each face over its other edge here into the lowest-numbered other face on it,
/// until a border or the start. The edges crossed (the start once), the corners met, and whether
/// the walk came round.
fn walk(v: u32, start: u32, fan: &[Corner], faces_on: &EdgeFaces) -> (Vec<u32>, Vec<usize>, bool) {
    let mut edges = vec![start];
    let mut walked: Vec<usize> = Vec::new();
    let (mut n, mut from) = (start, None);
    loop {
        let along = faces_along(faces_on, v, n);
        let Some(&f) = along.iter().find(|&&f| Some(f) != from) else {
            return (edges, walked, false);
        };
        if walked.iter().any(|&i| fan[i].face == f) {
            let closed = n == start && walked.first().is_some_and(|&i| fan[i].face == f);
            if closed {
                edges.pop();
            }
            return (edges, walked, closed);
        }
        let Some(i) = corner_on(fan, f, n) else {
            return (edges, walked, false);
        };
        walked.push(i);
        n = if fan[i].before == n {
            fan[i].after
        } else {
            fan[i].before
        };
        if n == v {
            return (edges, walked, false);
        }
        edges.push(n);
        from = Some(f);
    }
}

/// The corners round place `v` in the order Rhino's `SortEdges` gives (measured): the walk (see
/// `walk`) from the edge to the lowest-numbered border neighbour, or round an inner place the
/// lowest-numbered neighbour, turned round whole if its first face runs into `v` from there;
/// then the faces not yet met on the edges the walk missed, edge by edge in rising order; then
/// any corner still left. Each with how it meets the one before it (the first, the last).
fn round(v: u32, fan: &[Corner], faces_on: &EdgeFaces) -> Vec<(usize, Link)> {
    let neighbours: BTreeSet<u32> = fan
        .iter()
        .flat_map(|c| [c.before, c.after])
        .filter(|&n| n != v)
        .collect();
    let border = neighbours
        .iter()
        .copied()
        .find(|&n| faces_along(faces_on, v, n).len() == 1);
    let Some(start) = border.or_else(|| neighbours.first().copied()) else {
        return (0..fan.len()).map(|i| (i, Link::Apart)).collect();
    };
    let (mut edges, mut walked, closed) = walk(v, start, fan, faces_on);
    if walked.first().is_some_and(|&i| fan[i].before == start) {
        edges.reverse();
        walked.reverse();
        if closed {
            // Each face stays after the edge it leaves `v` by.
            walked.rotate_left(1);
        }
    }
    let mut order: Vec<(usize, Link)> = walked
        .iter()
        .enumerate()
        .map(|(j, &i)| match (j, closed) {
            (0, false) => (i, Link::Apart),
            _ => (i, Link::Edge(edges[j])),
        })
        .collect();
    let crossed: BTreeSet<u32> = edges.iter().copied().collect();
    for &n in neighbours.difference(&crossed) {
        for &f in faces_along(faces_on, v, n) {
            if let Some(i) = corner_on(fan, f, n)
                && !order.iter().any(|&(j, _)| j == i)
            {
                order.push((i, Link::Jump));
            }
        }
    }
    for i in 0..fan.len() {
        if !order.iter().any(|&(j, _)| j == i) {
            order.push((i, Link::Jump));
        }
    }
    if order.len() > walked.len() {
        order[0].1 = Link::Apart;
    }
    order
}

/// The pieces of `order`: runs of corners between the faces in a row that do not stay
/// `together`, the first starting at the first parting (all one piece when none parts).
fn pieces(
    order: &[(usize, Link)],
    together: impl Fn(usize, usize, Link) -> bool,
) -> Vec<Vec<usize>> {
    let len = order.len();
    let joined = |j: usize| {
        let (b, link) = order[j];
        together(order[(j + len - 1) % len].0, b, link)
    };
    let Some(first) = (0..len).find(|&j| !joined(j)) else {
        return vec![order.iter().map(|&(i, _)| i).collect()];
    };
    let mut out: Vec<Vec<usize>> = Vec::new();
    for k in 0..len {
        let j = (first + k) % len;
        if k == 0 || !joined(j) {
            out.push(Vec::new());
        }
        if let Some(piece) = out.last_mut() {
            piece.push(order[j].0);
        }
    }
    out
}

/// What the new mesh is made of: for each of its vertices the old vertex it copies, the corners
/// on it, and the normal of its faces when it is new.
pub(crate) struct Unwelded {
    sources: Vec<u32>,
    corners: Vec<u32>,
    new_normals: Vec<Option<Point>>,
    /// Each corner on a new vertex, with that vertex's normal.
    corner_normals: Vec<(usize, Point)>,
}

impl Mesh {
    /// The mesh unwelded as Rhino's `Unweld` (see the module notes): apart along the edges where
    /// the faces turn by more than `angle` degrees, each new vertex with the normal of its faces
    /// when `modify_normals`, else its old one.
    ///
    /// # Errors
    /// When the unwelded faces do not make a mesh, which they always should.
    pub fn unwelded_by_angle(&self, angle: f64, modify_normals: bool) -> Result<Self, MeshError> {
        // CUSTOM MESH OPERATION: unweld-by-angle
        let parts = self.unweld_parts(angle, None);
        self.unwelded_from(&parts, modify_normals)
    }

    /// The mesh made from `parts`, each new vertex with the normal of its faces when
    /// `modify_normals`, else its old one.
    pub(crate) fn unwelded_from(
        &self,
        parts: &Unwelded,
        modify_normals: bool,
    ) -> Result<Self, MeshError> {
        let points: Vec<Point> = parts
            .sources
            .iter()
            .map(|&s| self.vertices()[s as usize])
            .collect();
        let faces: Vec<&[u32]> = (0..self.face_count())
            .map(|f| &parts.corners[self.face_range(f)])
            .collect();
        let normals = match self.normals() {
            Attribute::PerVertex(old) => Attribute::PerVertex(
                parts
                    .sources
                    .iter()
                    .zip(&parts.new_normals)
                    .map(|(&s, n)| match n {
                        Some(n) if modify_normals => *n,
                        _ => old[s as usize],
                    })
                    .collect(),
            ),
            Attribute::PerCorner(old) => {
                let mut values = old.clone();
                if modify_normals {
                    for &(c, n) in &parts.corner_normals {
                        values[c] = n;
                    }
                }
                Attribute::PerCorner(values)
            }
            Attribute::None => Attribute::None,
        };
        Mesh::new(points, &faces)?
            .with_normals(normals)?
            .with_texture(copied(self.texture(), &parts.sources))?
            .with_colours(copied(self.colours(), &parts.sources))
    }

    /// The vertices and corners of the mesh unwelded at `angle` degrees.
    /// The vertices and corners of the mesh unwelded at `angle` degrees or, given `apart`, with
    /// every face its own piece at those places and the other places left whole.
    pub(crate) fn unweld_parts(&self, angle: f64, apart: Option<&BTreeSet<u32>>) -> Unwelded {
        let place = self.places();
        let points = self.vertices();
        let face_normals: Vec<Point> = self
            .faces()
            .map(|f| {
                let ring: Vec<Point> = f.iter().map(|&v| points[v as usize]).collect();
                unit(newell_normal(&ring))
            })
            .collect();
        let (fans, faces_on) = corners_round(self, &place);
        let limit = angle.to_radians().cos() - 1e-12;
        let mut kept: BTreeSet<u32> = BTreeSet::new();
        let mut split: Vec<(&[Corner], Vec<Vec<usize>>)> = Vec::new();
        for (&v, fan) in &fans {
            let order = round(v, fan, &faces_on);
            let parts = pieces(&order, |a, b, link| {
                if let Some(apart) = apart {
                    return !apart.contains(&v);
                }
                let (a, b) = (fan[a], fan[b]);
                let alike = a.vertex == b.vertex
                    && dot(face_normals[a.face], face_normals[b.face]) >= limit;
                match link {
                    Link::Edge(n) => alike && faces_along(&faces_on, v, n).len() == 2,
                    Link::Jump => alike,
                    Link::Apart => false,
                }
            });
            if parts.len() < 2 {
                kept.extend(fan.iter().map(|c| c.vertex));
            } else {
                split.push((fan, parts));
            }
        }
        let mut renumbered = vec![u32::MAX; self.vertex_count()];
        for (k, &v) in kept.iter().enumerate() {
            renumbered[v as usize] = index(k);
        }
        let mut out = Unwelded {
            sources: kept.iter().copied().collect(),
            corners: self
                .corners()
                .iter()
                .map(|&v| renumbered[v as usize])
                .collect(),
            new_normals: vec![None; kept.len()],
            corner_normals: Vec::new(),
        };
        for (fan, parts) in split {
            for part in parts {
                let vertex = index(out.sources.len());
                out.sources.push(fan[part[0]].vertex);
                let mut sum = [0.0; 3];
                for &i in &part {
                    let n = face_normals[fan[i].face];
                    (0..3).for_each(|k| sum[k] += n[k]);
                }
                let normal = unit(sum);
                for &i in &part {
                    out.corners[fan[i].at] = vertex;
                    out.corner_normals.push((fan[i].at, normal));
                }
                out.new_normals.push(Some(normal));
            }
        }
        out
    }
}

/// `values` for the new vertices, each the value of the old vertex it copies; data per corner
/// stays with its corners.
fn copied<T: Clone>(values: &Attribute<T>, sources: &[u32]) -> Attribute<T> {
    match values {
        Attribute::PerVertex(v) => {
            Attribute::PerVertex(sources.iter().map(|&s| v[s as usize].clone()).collect())
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: f64 = 0.577_350_269_189_625_8;

    fn made(points: &[[f64; 3]], faces: &[&[u32]]) -> Mesh {
        Mesh::new(points.to_vec(), faces).unwrap()
    }

    fn faces(m: &Mesh) -> Vec<Vec<u32>> {
        m.faces().map(<[u32]>::to_vec).collect()
    }

    fn round4(p: [f64; 3]) -> [f64; 3] {
        p.map(|c| (c * 1e4).round() / 1e4 + 0.0)
    }

    fn normals(m: &Mesh) -> Vec<[f64; 3]> {
        let Attribute::PerVertex(values) = m.normals() else {
            panic!("normals per vertex")
        };
        values.iter().map(|&n| round4(n)).collect()
    }

    fn points(m: &Mesh) -> Vec<[f64; 3]> {
        m.vertices().iter().map(|&p| round4(p)).collect()
    }

    /// Each corner of `out` sits where the same corner of `mesh` did.
    fn corners_stay(mesh: &Mesh, out: &Mesh) {
        assert_eq!(mesh.corners().len(), out.corners().len());
        for (a, b) in mesh.corners().iter().zip(out.corners()) {
            assert_eq!(mesh.vertices()[*a as usize], out.vertices()[*b as usize]);
        }
    }

    const BOX: [[f64; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.0, 2.0, 0.0],
        [0.0, 2.0, 0.0],
        [0.0, 0.0, 2.0],
        [2.0, 0.0, 2.0],
        [2.0, 2.0, 2.0],
        [0.0, 2.0, 2.0],
    ];
    const SIDES: [[u32; 4]; 6] = [
        [0, 3, 2, 1],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
        [4, 5, 6, 7],
    ];

    /// A welded box of 2 with its sides in the `order` given, and Rhino's normals.
    fn welded_box(order: &[usize]) -> Mesh {
        let sides: Vec<[u32; 4]> = order.iter().map(|&k| SIDES[k]).collect();
        let normals = BOX
            .iter()
            .map(|p| p.map(|c| if c > 0.0 { S } else { -S }))
            .collect();
        Mesh::new(BOX.to_vec(), &sides)
            .unwrap()
            .with_normals(Attribute::PerVertex(normals))
            .unwrap()
    }

    #[test]
    fn a_welded_box_comes_apart_at_every_corner_as_in_rhino() {
        // UA: Unweld 10, ModifyNormals=No. Each corner's three sides each get a copy, numbered
        // corner by corner; copies keep the corner's normal.
        let mesh = welded_box(&[0, 1, 2, 3, 4, 5]);
        let out = mesh.unwelded_by_angle(10.0, false).unwrap();
        let expected: [&[u32]; 6] = [
            &[1, 10, 6, 3],
            &[2, 5, 16, 12],
            &[4, 8, 19, 17],
            &[7, 9, 22, 20],
            &[11, 0, 14, 23],
            &[13, 15, 18, 21],
        ];
        assert_eq!(faces(&out), expected);
        let corner = |k: usize| BOX[k / 3];
        assert_eq!(points(&out), (0..24).map(corner).collect::<Vec<_>>());
        let old = normals(&mesh);
        assert_eq!(
            normals(&out),
            (0..24).map(|k| old[k / 3]).collect::<Vec<_>>()
        );
        corners_stay(&mesh, &out);
    }

    #[test]
    fn the_order_of_the_faces_orders_the_copies() {
        // UB: the same box with its sides listed in another order.
        let mesh = welded_box(&[5, 2, 0, 4, 1, 3]);
        let out = mesh.unwelded_by_angle(10.0, false).unwrap();
        let expected: [&[u32]; 6] = [
            &[12, 16, 18, 22],
            &[4, 7, 19, 15],
            &[1, 10, 8, 3],
            &[11, 0, 13, 21],
            &[2, 5, 17, 14],
            &[6, 9, 23, 20],
        ];
        assert_eq!(faces(&out), expected);
        corners_stay(&mesh, &out);
    }

    #[test]
    fn copies_take_their_texture_and_with_modify_normals_their_sides_normal() {
        // UH: the welded box with texture coordinates, ModifyNormals=Yes.
        let uv = (0..8)
            .map(|k| [0.1 * f64::from(k), 0.05 * f64::from(k)])
            .collect();
        let mesh = welded_box(&[0, 1, 2, 3, 4, 5])
            .with_texture(Attribute::PerVertex(uv))
            .unwrap();
        let out = mesh.unwelded_by_angle(10.0, true).unwrap();
        let Attribute::PerVertex(uv) = out.texture() else {
            panic!("texture per vertex")
        };
        for (k, t) in uv.iter().enumerate() {
            let p = f64::from(index(k / 3));
            assert!((t[0] - 0.1 * p).abs() < 1e-12 && (t[1] - 0.05 * p).abs() < 1e-12);
        }
        let axes = "xzyzXyzYXYzxyZxZyXZXYZYx";
        assert_eq!(normals(&out), axes.chars().map(axis).collect::<Vec<_>>());
    }

    /// A unit normal along an axis, by letter: capital for the plus side.
    fn axis(c: char) -> [f64; 3] {
        let mut n = [0.0; 3];
        let k = "xyz".find(c.to_ascii_lowercase()).unwrap();
        n[k] = if c.is_ascii_uppercase() { 1.0 } else { -1.0 };
        n
    }

    #[test]
    fn an_angle_above_every_fold_changes_nothing() {
        // UE: Unweld 100 on the welded box.
        let mesh = welded_box(&[0, 1, 2, 3, 4, 5]);
        assert_eq!(mesh.unwelded_by_angle(100.0, true).unwrap(), mesh);
    }

    const STRIP: [[f64; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 1.0],
        [1.0, 2.0, 0.0],
        [0.0, 2.0, 0.0],
    ];
    const STRIP_FACES: [&[u32]; 3] = [&[0, 1, 2, 3], &[0, 3, 5, 4], &[3, 2, 6, 7]];
    const STRIP_AFTER: [[f64; 3]; 10] = [
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 1.0],
        [1.0, 2.0, 0.0],
        [0.0, 2.0, 0.0],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];

    /// Rhino's normals of the folded strip.
    fn strip_normals() -> Vec<[f64; 3]> {
        let (a, b) = (
            std::f64::consts::FRAC_1_SQRT_2,
            (0.447_213_595_5, 0.894_427_191),
        );
        vec![
            [a, 0.0, a],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
            [b.0, 0.0, b.1],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ]
    }

    #[test]
    fn a_folded_strip_comes_apart_along_the_fold_only() {
        // UC: two quads folded 90° along 0-3 and a third flat along 3-2, ModifyNormals=No.
        let mesh = made(&STRIP, &STRIP_FACES)
            .with_normals(Attribute::PerVertex(strip_normals()))
            .unwrap();
        let out = mesh.unwelded_by_angle(10.0, false).unwrap();
        let expected: [&[u32]; 3] = [&[6, 0, 1, 9], &[7, 8, 3, 2], &[9, 1, 4, 5]];
        assert_eq!(faces(&out), expected);
        assert_eq!(points(&out), STRIP_AFTER);
        let old = normals(&mesh);
        let from = [1, 2, 4, 5, 6, 7, 0, 0, 3, 3];
        assert_eq!(normals(&out), from.map(|k| old[k]));
    }

    #[test]
    fn a_point_no_face_uses_goes() {
        // UX: the strip with an unused point 1, ModifyNormals=Yes: UC's points, each copy with
        // its side's normal.
        let mut with_unused = STRIP.to_vec();
        with_unused.insert(1, [5.0, 5.0, 5.0]);
        let faces_after: Vec<Vec<u32>> = STRIP_FACES
            .iter()
            .map(|f| f.iter().map(|&v| if v > 0 { v + 1 } else { v }).collect())
            .collect();
        let mut old = strip_normals();
        old.insert(1, [0.0, 0.0, 1.0]);
        let mesh = Mesh::new(with_unused, &faces_after)
            .unwrap()
            .with_normals(Attribute::PerVertex(old))
            .unwrap();
        let out = mesh.unwelded_by_angle(10.0, true).unwrap();
        let expected: [&[u32]; 3] = [&[6, 0, 1, 9], &[7, 8, 3, 2], &[9, 1, 4, 5]];
        assert_eq!(faces(&out), expected);
        assert_eq!(points(&out), STRIP_AFTER);
        assert_eq!(
            normals(&out),
            "ZZXXZZZXXZ".chars().map(axis).collect::<Vec<_>>()
        );
    }

    #[test]
    fn modify_normals_sums_each_pieces_face_normals() {
        // UD: a roof: a flat quad, one twice as long turned 5° along 1-2 and one folded 90° down
        // along 0-1. The copy on the flat and turned quads has their normals' sum.
        let (c, s) = (2.0 * 5f64.to_radians().cos(), 2.0 * 5f64.to_radians().sin());
        let roof = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0 + c, 0.0, s],
            [1.0 + c, 1.0, s],
            [0.0, 0.0, -1.0],
            [1.0, 0.0, -1.0],
        ];
        let old = vec![
            [
                0.0,
                -std::f64::consts::FRAC_1_SQRT_2,
                std::f64::consts::FRAC_1_SQRT_2,
            ],
            [-0.039, -0.4476, 0.8934],
            [-0.0436, 0.0, 0.999],
            [0.0, 0.0, 1.0],
            [-0.0872, 0.0, 0.9962],
            [-0.0872, 0.0, 0.9962],
            [0.0, -1.0, 0.0],
            [0.0, -1.0, 0.0],
        ];
        let mesh = made(&roof, &[&[0, 1, 2, 3], &[1, 4, 5, 2], &[1, 0, 6, 7]])
            .with_normals(Attribute::PerVertex(old))
            .unwrap();
        let out = mesh.unwelded_by_angle(10.0, true).unwrap();
        let expected: [&[u32]; 3] = [&[7, 8, 0, 1], &[8, 2, 3, 0], &[9, 6, 4, 5]];
        assert_eq!(faces(&out), expected);
        corners_stay(&mesh, &out);
        let n = normals(&out);
        assert_eq!(n[..6], normals(&mesh)[2..]);
        assert_eq!(
            n[6..],
            [
                [0.0, -1.0, 0.0],
                [0.0, 0.0, 1.0],
                [-0.0436, 0.0, 0.999],
                [0.0, -1.0, 0.0]
            ]
        );
    }

    #[test]
    fn a_narrow_face_counts_as_much_as_a_wide_one() {
        // UW: at point 0 a triangle 20° wide turned 5° and a flat quad 110° wide stay together; a
        // wall folds down along 0-3. The copy's normal is the plain sum.
        let wall = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.5, 1.2, 0.0],
            [-0.34202, 0.93969, 0.0],
            [0.93969, -0.34202, 0.02992],
            [-0.34202, 0.93969, -1.0],
            [0.0, 0.0, -1.0],
        ];
        let mesh = made(&wall, &[&[0, 4, 1], &[0, 1, 2, 3], &[0, 3, 5, 6]]).with_rebuilt_normals();
        let out = mesh.unwelded_by_angle(10.0, true).unwrap();
        let expected: [&[u32]; 3] = [&[5, 2, 0], &[5, 0, 1, 8], &[6, 7, 3, 4]];
        assert_eq!(faces(&out), expected);
        corners_stay(&mesh, &out);
        let w = [-0.9397, -0.342, 0.0];
        assert_eq!(
            normals(&out)[5..],
            [[0.0, 0.0436, 0.999], w, w, [0.0, 0.0, 1.0]]
        );
    }

    const PAIR: [[f64; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];

    #[test]
    fn a_flat_pair_apart_stays_apart_renumbered() {
        // US and UT: two flat quads, each on its own points along x = 1, with texture
        // coordinates that differ along the seam.
        let uv = vec![
            [0.0, 0.0],
            [0.5, 0.0],
            [0.5, 1.0],
            [0.0, 1.0],
            [0.6, 0.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [0.6, 1.0],
        ];
        let mesh = made(&PAIR, &[&[0, 1, 2, 3], &[4, 5, 6, 7]])
            .with_texture(Attribute::PerVertex(uv))
            .unwrap();
        let out = mesh.unwelded_by_angle(10.0, true).unwrap();
        let expected: [&[u32]; 2] = [&[0, 5, 6, 1], &[4, 2, 3, 7]];
        assert_eq!(faces(&out), expected);
        corners_stay(&mesh, &out);
        let after = [
            [0.0, 0.0],
            [0.0, 1.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [0.6, 0.0],
            [0.5, 0.0],
            [0.5, 1.0],
            [0.6, 1.0],
        ];
        assert_eq!(out.texture(), &Attribute::PerVertex(after.to_vec()));
    }

    /// Rhino's `Mesh.CreateFromBox` of 2 × 2 × 2 faces on a box of 2: each side its own 3 × 3
    /// points, row by row, with texture coordinates in halves and the side's normal.
    fn unwelded_box() -> Mesh {
        let sides: [([f64; 3], [f64; 3], [f64; 3]); 6] = [
            ([0.0, 2.0, 0.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
            ([0.0, 0.0, 2.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ([2.0, 2.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 2.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        ];
        let (mut points, mut uv, mut normals, mut faces) = (vec![], vec![], vec![], vec![]);
        for (k, (o, u, w)) in sides.iter().enumerate() {
            let normal = unit(std::array::from_fn(|i| {
                u[(i + 1) % 3] * w[(i + 2) % 3] - u[(i + 2) % 3] * w[(i + 1) % 3]
            }));
            for j in 0..3 {
                for i in 0..3 {
                    let (fi, fj) = (f64::from(i), f64::from(j));
                    points.push(std::array::from_fn(|c| o[c] + fi * u[c] + fj * w[c]));
                    uv.push([fi / 2.0, fj / 2.0]);
                    normals.push(normal);
                }
            }
            let first = index(9 * k);
            for a in [0, 1, 3, 4] {
                faces.push([first + a, first + a + 1, first + a + 4, first + a + 3]);
            }
        }
        Mesh::new(points, &faces)
            .unwrap()
            .with_texture(Attribute::PerVertex(uv))
            .unwrap()
            .with_normals(Attribute::PerVertex(normals))
            .unwrap()
    }

    #[test]
    fn an_unwelded_box_keeps_its_sides_apart_renumbered() {
        // UG: Rhino's own box, each side apart already: the six middle points stay, every
        // other point gets a copy for each side, corners and edges in turn.
        let mesh = unwelded_box();
        let out = mesh.unwelded_by_angle(10.0, true).unwrap();
        let expected: [[u32; 4]; 24] = [
            [6, 9, 0, 14],
            [9, 12, 16, 0],
            [14, 0, 22, 18],
            [0, 16, 24, 22],
            [26, 29, 1, 34],
            [29, 32, 36, 1],
            [34, 1, 42, 38],
            [1, 36, 44, 42],
            [19, 21, 2, 46],
            [21, 23, 48, 2],
            [46, 2, 30, 28],
            [2, 48, 33, 30],
            [25, 17, 3, 49],
            [17, 11, 50, 3],
            [49, 3, 37, 31],
            [3, 50, 45, 37],
            [13, 10, 4, 51],
            [10, 8, 52, 4],
            [51, 4, 41, 43],
            [4, 52, 39, 41],
            [7, 15, 5, 53],
            [15, 20, 47, 5],
            [53, 5, 35, 40],
            [5, 47, 27, 35],
        ];
        assert_eq!(faces(&out), expected.map(|f| f.to_vec()));
        corners_stay(&mesh, &out);
        // Texture coordinates in halves, as Rhino gave them.
        let halves = "111111111111000020101020200001102110020020101220220000220210120220220112211202220212120222220121210121012101";
        let uv: Vec<[f64; 2]> = halves
            .as_bytes()
            .chunks(2)
            .map(|p| [f64::from(p[0] - b'0') / 2.0, f64::from(p[1] - b'0') / 2.0])
            .collect();
        assert_eq!(out.texture(), &Attribute::PerVertex(uv));
        let axes = "zZyXYxzxYzYXzYzxzXzyxyzyzXZxyZyXZyZxZXZYxYZYZXyxyXXYYx";
        assert_eq!(normals(&out), axes.chars().map(axis).collect::<Vec<_>>());
    }

    const FIN: [[f64; 3]; 10] = [
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, -1.0],
        [0.0, 0.0, -1.0],
    ];

    #[test]
    fn faces_on_an_edge_of_three_or_more_as_in_rhino() {
        // UN: a flat quad each side of the edge 0-1 and a wall up from it: the edge parts all
        // three, even the flat pair.
        let (left, right, up, down): (&[u32], &[u32], &[u32], &[u32]) =
            (&[0, 1, 2, 3], &[1, 0, 4, 5], &[0, 1, 6, 7], &[1, 0, 9, 8]);
        let out = made(&FIN[..8], &[left, right, up])
            .unwelded_by_angle(10.0, true)
            .unwrap();
        let expected: [&[u32]; 3] = [&[7, 9, 0, 1], &[10, 6, 2, 3], &[8, 11, 4, 5]];
        assert_eq!(faces(&out), expected);
        // UN2: the wall listed first. At point 0 Rhino's walk misses the right quad, which then
        // follows the left one, flat with it, and joins it.
        let out = made(&FIN[..8], &[up, left, right])
            .unwelded_by_angle(10.0, true)
            .unwrap();
        let expected: [&[u32]; 3] = [&[6, 9, 4, 5], &[7, 8, 0, 1], &[10, 7, 2, 3]];
        assert_eq!(faces(&out), expected);
        // UN4: walls up and down, both facing +x: missed by the walk, they join each other.
        let out = made(&FIN, &[left, right, up, down])
            .unwelded_by_angle(10.0, true)
            .unwrap();
        let expected: [&[u32]; 4] = [
            &[9, 11, 0, 1],
            &[12, 8, 2, 3],
            &[10, 13, 4, 5],
            &[13, 10, 7, 6],
        ];
        assert_eq!(faces(&out), expected);
    }

    #[test]
    fn per_corner_normals_are_set_on_the_new_corners_only() {
        // ModifyNormals on normals stored per corner: the corners of new vertices get their
        // piece's normal; the others keep theirs.
        let mesh = made(&STRIP, &STRIP_FACES);
        let old: Vec<[f64; 3]> = (0..12).map(|_| [0.0, 0.6, 0.8]).collect();
        let mesh = mesh.with_normals(Attribute::PerCorner(old)).unwrap();
        let out = mesh.unwelded_by_angle(10.0, true).unwrap();
        let Attribute::PerCorner(n) = out.normals() else {
            panic!("normals per corner")
        };
        // Face 0's corners: point 0 (new, flat side), 1 and 2 (kept), 3 (new, flat side).
        assert_eq!(
            n[..4],
            [
                [0.0, 0.0, 1.0],
                [0.0, 0.6, 0.8],
                [0.0, 0.6, 0.8],
                [0.0, 0.0, 1.0]
            ]
        );
        // Face 1, the fold: points 0 and 3 new, on the fold's side.
        assert_eq!([n[4], n[5]], [[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]]);
    }
}
