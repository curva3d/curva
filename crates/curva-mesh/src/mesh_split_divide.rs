//! One triangle of a mesh divided along the cuts on it, for `MeshSplit` (`mesh_split.rs`): the
//! constrained Delaunay triangles (spade) of its corners and of the cuts' points on its edges and
//! inside it, its edges and the cuts being the constraints, worked out in its own plane; and which
//! of them lie together between the cuts (its regions). Rhino 8's triangles were these in every
//! case measured (S2, D1, D2).

use crate::Point;
use crate::mesh_intersect::Tri;
use crate::mesh_intersect_join::Points;
use crate::mesh_split_cuts::sorted;
use curva_kernel::{cross, dot, gap, sub, unit};
use spade::handles::{FixedFaceHandle, FixedVertexHandle, InnerTag};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
use std::collections::{HashMap, HashSet};

type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

/// Triangles by their corners' places, each with its region.
type Faces = Vec<(usize, [usize; 3])>;

/// Sides by their ends' places, each with its region.
type Sides = Vec<(usize, [usize; 2])>;

/// How far points on an edge are moved towards the opposite corner in the triangle's plane, against
/// the distance between them, so that rounding never puts one outside the triangle. Only the choice
/// of triangles sees this; the points themselves stay on the edge.
const INWARD: f64 = 1e-9;

/// A point of a piece: one of the mesh's own vertices, or a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    /// The mesh's own vertex.
    Vertex(u32),
    /// A new point on the edge between two vertices (lesser first), by its number among the cuts'.
    Edge([u32; 2], u32),
    /// A new point inside a face: the face, and the point's number among the cuts'.
    Inside(u32, u32),
}

/// Where a point lies on a triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Place {
    /// At its corner.
    Corner(usize),
    /// On its edge from corner `k` to the next, this far along.
    Edge(usize, f64),
    /// Inside it.
    Inside,
}

/// Where `p`, within the tolerance of triangle `t`'s plane, lies on it: at a corner within the
/// tolerance, else on an edge within it and further than it from the edge's ends, else inside.
pub(crate) fn place(t: &Tri, p: Point, tolerance: f64) -> Place {
    let longest = (0..3)
        .map(|k| gap(t.corners[k], t.corners[(k + 1) % 3]))
        .fold(0.0, f64::max);
    // Points nearer an edge than the edge points are moved in count as on it, whatever the tolerance.
    let tolerance = tolerance.max(longest * INWARD * 10.0);
    if let Some(k) = (0..3).find(|&k| gap(t.corners[k], p) <= tolerance) {
        return Place::Corner(k);
    }
    for k in 0..3 {
        let (a, b) = (t.corners[k], t.corners[(k + 1) % 3]);
        let edge = sub(b, a);
        let length = dot(edge, edge).sqrt();
        let along = dot(sub(p, a), edge) / (length * length);
        let foot = [0, 1, 2].map(|i| a[i] + along * edge[i]);
        let clear = along * length > tolerance && (1.0 - along) * length > tolerance;
        if clear && gap(p, foot) <= tolerance {
            return Place::Edge(k, along);
        }
    }
    Place::Inside
}

/// One triangle of the mesh and what lies on it.
pub(crate) struct OnTriangle<'a> {
    /// Its shape.
    pub(crate) tri: &'a Tri,
    /// Its three vertices.
    pub(crate) vertices: [u32; 3],
    /// The face it is part of.
    pub(crate) face: u32,
    /// The cuts' points on each of its edges, each with how far along the edge it lies, in order.
    pub(crate) edges: [Vec<(u32, f64)>; 3],
    /// The pieces of cut on it.
    pub(crate) parts: &'a [[u32; 2]],
}

/// A triangle divided along its cuts.
pub(crate) struct Divided {
    /// Each point: its key and its weights on the triangle's three corners.
    pub(crate) points: Vec<(Key, [f64; 3])>,
    /// The triangles, by their corners' places in `points`, counter-clockwise, with their regions.
    pub(crate) faces: Faces,
    /// The sides along the triangle's edges, by their ends' places in `points`, running as the
    /// triangle does, with their regions.
    pub(crate) sides: Sides,
    /// How many regions the cuts make.
    pub(crate) regions: usize,
}

/// The triangle's plane, flat: its first corner at the origin, its first edge along x.
struct Frame {
    origin: Point,
    x: Point,
    y: Point,
    corners: [[f64; 2]; 3],
}

impl Frame {
    fn of(t: &Tri) -> Self {
        let [a, b, c] = t.corners;
        let x = unit(sub(b, a)).unwrap_or([1.0, 0.0, 0.0]);
        let y = cross(t.normal, x);
        let mut frame = Self {
            origin: a,
            x,
            y,
            corners: [[0.0; 2]; 3],
        };
        frame.corners = [a, b, c].map(|p| frame.flat(p));
        frame
    }

    fn flat(&self, p: Point) -> [f64; 2] {
        let d = sub(p, self.origin);
        [dot(d, self.x), dot(d, self.y)]
    }

    /// The point with these weights on the corners, flat.
    fn mixed(&self, w: [f64; 3]) -> [f64; 2] {
        [0, 1].map(|i| (0..3).map(|k| w[k] * self.corners[k][i]).sum())
    }

    /// A flat point's weights on the corners.
    fn weights(&self, q: [f64; 2]) -> [f64; 3] {
        let [a, b, c] = self.corners;
        let area = |p: [f64; 2], r: [f64; 2], s: [f64; 2]| {
            (r[0] - p[0]) * (s[1] - p[1]) - (r[1] - p[1]) * (s[0] - p[0])
        };
        let whole = area(a, b, c);
        if whole == 0.0 {
            return [1.0, 0.0, 0.0];
        }
        [
            area(q, b, c) / whole,
            area(a, q, c) / whole,
            area(a, b, q) / whole,
        ]
    }
}

/// The points of a division as it is made, in the order spade numbers its vertices.
struct Making<'a> {
    cdt: Cdt,
    frame: Frame,
    points: Vec<(Key, [f64; 3])>,
    handles: HashMap<u32, FixedVertexHandle>,
    corners: [Option<FixedVertexHandle>; 3],
    on: &'a OnTriangle<'a>,
}

impl Making<'_> {
    /// Adds a point; spade gives back the vertex already there when one is at the same place.
    fn add(&mut self, at: [f64; 2], key: Key, weights: [f64; 3]) -> Option<FixedVertexHandle> {
        let handle = self.cdt.insert(Point2::new(at[0], at[1])).ok()?;
        if handle.index() == self.points.len() {
            self.points.push((key, weights));
        }
        Some(handle)
    }

    /// Notes the points spade made where a cut crossed another, as new points inside the face.
    fn note_made(&mut self, points: &mut Points) {
        for index in self.points.len()..self.cdt.num_vertices() {
            let p = self
                .cdt
                .vertex(FixedVertexHandle::from_index(index))
                .position();
            let w = self.frame.weights([p.x, p.y]);
            let corners = self.on.tri.corners;
            let at = [0, 1, 2].map(|i| (0..3).map(|k| w[k] * corners[k][i]).sum());
            self.points
                .push((Key::Inside(self.on.face, points.id(at)), w));
        }
    }

    /// The triangle's corners and edge points, in order round it.
    fn ring(&mut self) -> Option<Vec<FixedVertexHandle>> {
        let on = self.on;
        let mut ring = Vec::new();
        for k in 0..3 {
            let mut w = [0.0; 3];
            w[k] = 1.0;
            let corner = self.add(self.frame.corners[k], Key::Vertex(on.vertices[k]), w)?;
            self.corners[k] = Some(corner);
            ring.push(corner);
            let edge = sorted([on.vertices[k], on.vertices[(k + 1) % 3]]);
            for &(id, along) in &on.edges[k] {
                let mut w = [0.0; 3];
                w[k] = 1.0 - along;
                w[(k + 1) % 3] = along;
                let q = self.frame.mixed(w);
                let opposite = self.frame.corners[(k + 2) % 3];
                let at = [0, 1].map(|i| q[i] + INWARD * (opposite[i] - q[i]));
                let handle = self.add(at, Key::Edge(edge, id), w)?;
                self.handles.insert(id, handle);
                ring.push(handle);
            }
        }
        Some(ring)
    }

    /// The vertex for a point of a cut: a corner, an edge point already added, or a new point
    /// inside.
    fn handle(&mut self, id: u32, points: &Points, tolerance: f64) -> Option<FixedVertexHandle> {
        if let Some(&handle) = self.handles.get(&id) {
            return Some(handle);
        }
        let p = points.at[id as usize];
        let handle = match place(self.on.tri, p, tolerance) {
            Place::Corner(k) => self.corners[k]?,
            Place::Edge(..) | Place::Inside => {
                let q = self.frame.flat(p);
                let w = self.frame.weights(q);
                self.add(q, Key::Inside(self.on.face, id), w)?
            }
        };
        self.handles.insert(id, handle);
        Some(handle)
    }
}

/// The triangle divided along its cuts, or nothing when spade cannot take its points.
pub(crate) fn divide(on: &OnTriangle, points: &mut Points, tolerance: f64) -> Option<Divided> {
    let mut making = Making {
        cdt: Cdt::new(),
        frame: Frame::of(on.tri),
        points: Vec::new(),
        handles: HashMap::new(),
        corners: [None; 3],
        on,
    };
    let ring = making.ring()?;
    let mut cuts = Vec::with_capacity(on.parts.len());
    for &[a, b] in on.parts {
        cuts.push([
            making.handle(a, points, tolerance)?,
            making.handle(b, points, tolerance)?,
        ]);
    }
    for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        if a != b {
            making.cdt.add_constraint_and_split(a, b, |p| p);
        }
    }
    making.note_made(points);
    for [a, b] in cuts {
        if a != b {
            making.cdt.add_constraint_and_split(a, b, |p| p);
            making.note_made(points);
        }
    }
    let (region, regions) = regions(&making.cdt, &ring);
    let (faces, sides) = pieces(&making.cdt, &region, &making.points);
    Some(Divided {
        points: making.points,
        faces,
        sides,
        regions,
    })
}

/// Each face's region (`None` outside the triangle's edges), and how many regions there are: faces
/// left of the ring and those reached from them without crossing it are inside, and faces reached
/// from each other without crossing a constraint share a region.
fn regions(cdt: &Cdt, ring: &[FixedVertexHandle]) -> (Vec<Option<usize>>, usize) {
    let pairs = ring.iter().zip(ring.iter().cycle().skip(1));
    let edge = |a: FixedVertexHandle, b: FixedVertexHandle| sorted([a, b].map(index32));
    let boundary: HashSet<[u32; 2]> = pairs.clone().map(|(&a, &b)| edge(a, b)).collect();
    let mut inside = vec![false; cdt.num_all_faces()];
    let mut stack: Vec<FixedFaceHandle<InnerTag>> = pairs
        .filter_map(|(&a, &b)| cdt.get_edge_from_neighbors(a, b))
        .filter_map(|e| e.face().as_inner().map(|f| f.fix()))
        .collect();
    while let Some(f) = stack.pop() {
        if std::mem::replace(&mut inside[f.index()], true) {
            continue;
        }
        for e in cdt.face(f).adjacent_edges() {
            if !boundary.contains(&edge(e.from().fix(), e.to().fix())) {
                stack.extend(e.rev().face().as_inner().map(|n| n.fix()));
            }
        }
    }
    let mut region = vec![None; cdt.num_all_faces()];
    let mut count = 0;
    for face in cdt.inner_faces() {
        let start = face.fix();
        if !inside[start.index()] || region[start.index()].is_some() {
            continue;
        }
        region[start.index()] = Some(count);
        let mut stack = vec![start];
        while let Some(f) = stack.pop() {
            for e in cdt.face(f).adjacent_edges() {
                let Some(next) = e.rev().face().as_inner().map(|n| n.fix()) else {
                    continue;
                };
                if !e.is_constraint_edge() && inside[next.index()] && region[next.index()].is_none()
                {
                    region[next.index()] = Some(count);
                    stack.push(next);
                }
            }
        }
        count += 1;
    }
    (region, count)
}

fn index32(h: FixedVertexHandle) -> u32 {
    u32::try_from(h.index()).unwrap_or(u32::MAX)
}

/// The faces inside the triangle with their regions, leaving out any with two corners at one point;
/// and the sides between a face inside and none, with their regions.
fn pieces(cdt: &Cdt, region: &[Option<usize>], points: &[(Key, [f64; 3])]) -> (Faces, Sides) {
    let mut faces = Vec::new();
    let mut sides = Vec::new();
    for face in cdt.inner_faces() {
        let Some(r) = region[face.fix().index()] else {
            continue;
        };
        let corners = face.vertices().map(|v| v.fix().index());
        let keys = corners.map(|c| points[c].0);
        if keys[0] != keys[1] && keys[1] != keys[2] && keys[2] != keys[0] {
            faces.push((r, corners));
        }
        for e in face.adjacent_edges() {
            let beyond = e
                .rev()
                .face()
                .as_inner()
                .and_then(|n| region[n.fix().index()]);
            if beyond.is_none() {
                sides.push((r, [e.from().fix().index(), e.to().fix().index()]));
            }
        }
    }
    (faces, sides)
}

/// The triangle as it is, in one region: for when spade cannot take its points.
pub(crate) fn whole(on: &OnTriangle) -> Divided {
    let points = (0..3)
        .map(|k| {
            let mut w = [0.0; 3];
            w[k] = 1.0;
            (Key::Vertex(on.vertices[k]), w)
        })
        .collect();
    Divided {
        points,
        faces: vec![(0, [0, 1, 2])],
        sides: vec![(0, [0, 1]), (0, [1, 2]), (0, [2, 0])],
        regions: 1,
    }
}
