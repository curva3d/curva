//! The pieces a cut mesh falls into, for `MeshSplit` (`mesh_split.rs`).
//!
//! Faces not cut stay whole; each triangle of a cut face is divided into regions between the cuts
//! (`mesh_split_divide.rs`). Faces and regions sharing a side that no cut runs along belong to one
//! piece, sides being matched by where their ends are, so faces of an unwelded mesh join where they
//! meet, as Rhino 8 joined them (S1). A piece's points are the mesh's own, in their order, then the
//! new ones, in the order Rhino 8 numbered them; its faces are those not cut, in order, then the
//! parts of each cut face: one face for each part (Rhino's n-gon) with `CreateNgons`, where the
//! part's outline goes once round all its points, and otherwise its triangles. Normals, texture
//! coordinates and colours at new points are mixed from the corners of the triangle they lie on.

use crate::mesh::index;
use crate::mesh_split_cuts::sorted;
use crate::mesh_split_divide::{Divided, Key};
use crate::{Attribute, Mesh, Point, Triangles};
use curva_kernel::unit;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// Weights on at most three of the old mesh's vertices, or of its corners.
pub(crate) type Mix = [(usize, f64); 3];

/// A new point: where it is, and its weights on the old mesh's vertices.
pub(crate) struct NewPoint {
    /// Where it is.
    pub(crate) at: Point,
    /// Its weights on the old mesh's vertices.
    pub(crate) mix: Mix,
}

/// Everything the pieces are made from.
pub(crate) struct Job<'a> {
    /// The mesh cut.
    pub(crate) mesh: &'a Mesh,
    /// Its faces as triangles.
    pub(crate) triangles: &'a Triangles,
    /// Which faces are cut, or touched by a cut.
    pub(crate) changed: &'a [bool],
    /// Each triangle of a changed face, divided along its cuts.
    pub(crate) divided: &'a [Option<Divided>],
    /// The new points' numbers.
    pub(crate) numbered: &'a HashMap<Key, usize>,
    /// The new points, by number.
    pub(crate) new_points: &'a [NewPoint],
    /// Every piece of cut, by the numbers of where its ends are, lesser first.
    pub(crate) cuts: &'a HashSet<[u32; 2]>,
    /// The number of where each of the mesh's vertices is, in the same numbering.
    pub(crate) places: &'a [u32],
    /// Whether each part of a cut face becomes one face.
    pub(crate) ngons: bool,
}

impl Job<'_> {
    /// The number of where a point is.
    fn place(&self, key: Key) -> u32 {
        match key {
            Key::Vertex(v) => self.places[v as usize],
            Key::Edge(_, id) | Key::Inside(_, id) => id,
        }
    }

    fn position(&self, key: Key) -> Point {
        match key {
            Key::Vertex(v) => self.mesh.vertices()[v as usize],
            _ => self.new_points[self.numbered[&key]].at,
        }
    }

    fn vertex_mix(&self, key: Key) -> Mix {
        match key {
            Key::Vertex(v) => [(v as usize, 1.0), (v as usize, 0.0), (v as usize, 0.0)],
            _ => self.new_points[self.numbered[&key]].mix,
        }
    }

    /// Where a point comes among a piece's points: the mesh's own first, then the new ones.
    fn order(&self, key: Key) -> (usize, usize) {
        match key {
            Key::Vertex(v) => (0, v as usize),
            _ => (1, self.numbered[&key]),
        }
    }
}

/// Things joined into groups, each group known by one of them (union–find).
struct Groups(Vec<usize>);

impl Groups {
    fn new(count: usize) -> Self {
        Self((0..count).collect())
    }

    fn root(&mut self, mut a: usize) -> usize {
        while self.0[a] != a {
            self.0[a] = self.0[self.0[a]];
            a = self.0[a];
        }
        a
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// What can fall into different pieces: each face not cut, and each region of each triangle of a
/// cut face.
struct Nodes {
    /// The node of each face not cut.
    face_node: Vec<Option<usize>>,
    /// For each divided triangle, the node of its first region.
    base: Vec<Option<usize>>,
    /// For each node, its face.
    face_of: Vec<usize>,
    /// For each node of a region, its triangle and region.
    region_of: Vec<Option<(usize, usize)>>,
    /// Each face's triangles.
    ranges: Vec<Range<usize>>,
}

impl Nodes {
    fn new(job: &Job) -> Self {
        let faces = job.mesh.face_count();
        let mut nodes = Self {
            face_node: vec![None; faces],
            base: vec![None; job.divided.len()],
            face_of: Vec::new(),
            region_of: Vec::new(),
            ranges: vec![0..0; faces],
        };
        for f in (0..faces).filter(|&f| !job.changed[f]) {
            nodes.face_node[f] = Some(nodes.face_of.len());
            nodes.face_of.push(f);
            nodes.region_of.push(None);
        }
        for (i, divided) in job.divided.iter().enumerate() {
            let f = job.triangles.faces[i] as usize;
            let start = if nodes.ranges[f].is_empty() {
                i
            } else {
                nodes.ranges[f].start
            };
            nodes.ranges[f] = start..i + 1;
            if let Some(d) = divided {
                nodes.base[i] = Some(nodes.face_of.len());
                for r in 0..d.regions {
                    nodes.face_of.push(f);
                    nodes.region_of.push(Some((i, r)));
                }
            }
        }
        nodes
    }

    /// A face's nodes, in order.
    fn of_face(&self, job: &Job, f: usize) -> Vec<usize> {
        if let Some(n) = self.face_node[f] {
            return vec![n];
        }
        let mut list = Vec::new();
        for i in self.ranges[f].clone() {
            if let (Some(base), Some(d)) = (self.base[i], &job.divided[i]) {
                list.extend(base..base + d.regions);
            }
        }
        list
    }
}

/// The nodes on each side, by the numbers of where its ends are, lesser first.
fn sides(job: &Job, nodes: &Nodes) -> HashMap<[u32; 2], Vec<usize>> {
    let mut map: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
    for f in 0..job.mesh.face_count() {
        let Some(n) = nodes.face_node[f] else {
            continue;
        };
        let ring = job.mesh.face(f);
        for (k, &a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            let side = sorted([job.places[a as usize], job.places[b as usize]]);
            map.entry(side).or_default().push(n);
        }
    }
    for (i, divided) in job.divided.iter().enumerate() {
        let (Some(d), Some(base)) = (divided, nodes.base[i]) else {
            continue;
        };
        for &(r, [a, b]) in &d.sides {
            let side = sorted([job.place(d.points[a].0), job.place(d.points[b].0)]);
            map.entry(side).or_default().push(base + r);
        }
    }
    map
}

/// The nodes joined into pieces, and into parts of faces, across the sides no cut runs along.
fn grouped(job: &Job, nodes: &Nodes) -> (Groups, Groups) {
    let mut pieces = Groups::new(nodes.face_of.len());
    let mut cells = Groups::new(nodes.face_of.len());
    for (side, list) in sides(job, nodes) {
        if side[0] == side[1] || job.cuts.contains(&side) {
            continue;
        }
        for &n in &list {
            pieces.join(list[0], n);
            if let Some(&m) = list.iter().find(|&&m| nodes.face_of[m] == nodes.face_of[n]) {
                cells.join(m, n);
            }
        }
    }
    (pieces, cells)
}

/// How many pieces the mesh was in before it was cut, its faces joined the same way.
fn pieces_before(job: &Job) -> usize {
    let faces = job.mesh.face_count();
    let mut groups = Groups::new(faces);
    let mut first: HashMap<[u32; 2], usize> = HashMap::new();
    for f in 0..faces {
        let ring = job.mesh.face(f);
        for (k, &a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            let side = sorted([job.places[a as usize], job.places[b as usize]]);
            if side[0] != side[1] {
                let g = *first.entry(side).or_insert(f);
                groups.join(g, f);
            }
        }
    }
    (0..faces).filter(|&f| groups.root(f) == f).count()
}

/// A face of a piece: each corner's point, and its weights on the old mesh's corners.
type Made = Vec<(Key, Mix)>;

/// The pieces, in the order of the first face of each, and how many pieces the mesh was in before.
pub(crate) fn assemble(job: &Job) -> (Vec<Mesh>, usize) {
    let nodes = Nodes::new(job);
    let (mut pieces, mut cells) = grouped(job, &nodes);
    let faces = job.mesh.face_count();
    let mut piece_of: HashMap<usize, usize> = HashMap::new();
    for f in 0..faces {
        for n in nodes.of_face(job, f) {
            let next = piece_of.len();
            piece_of.entry(pieces.root(n)).or_insert(next);
        }
    }
    let mut made: Vec<Vec<Made>> = vec![Vec::new(); piece_of.len()];
    for f in 0..faces {
        if let Some(n) = nodes.face_node[f] {
            let corners = job.mesh.face_range(f).map(|c| {
                let v = job.mesh.corners()[c];
                (Key::Vertex(v), [(c, 1.0), (c, 0.0), (c, 0.0)])
            });
            made[piece_of[&pieces.root(n)]].push(corners.collect());
        }
    }
    for f in (0..faces).filter(|&f| job.changed[f]) {
        let mut parts: Vec<(usize, Vec<usize>)> = Vec::new();
        for n in nodes.of_face(job, f) {
            let root = cells.root(n);
            match parts.iter_mut().find(|(r, _)| *r == root) {
                Some((_, list)) => list.push(n),
                None => parts.push((root, vec![n])),
            }
        }
        for (root, part) in parts {
            made[piece_of[&pieces.root(root)]].extend(part_faces(job, &nodes, f, &part));
        }
    }
    let meshes = made
        .iter()
        .filter(|faces| !faces.is_empty())
        .filter_map(|faces| built(job, faces))
        .collect();
    (meshes, pieces_before(job))
}

/// The faces one part of a cut face becomes: one face when its outline goes once round all its
/// points and faces of more corners are asked for, otherwise its triangles.
fn part_faces(job: &Job, nodes: &Nodes, f: usize, part: &[usize]) -> Vec<Made> {
    let mut triangles: Vec<[(Key, Mix); 3]> = Vec::new();
    for &n in part {
        let Some((i, r)) = nodes.region_of[n] else {
            continue;
        };
        let Some(d) = &job.divided[i] else {
            continue;
        };
        let old = job.triangles.corners[i].map(|c| c as usize);
        for &(region, corners) in &d.faces {
            if region == r {
                triangles.push(corners.map(|c| {
                    let (key, w) = d.points[c];
                    (key, [(old[0], w[0]), (old[1], w[1]), (old[2], w[2])])
                }));
            }
        }
    }
    if job.ngons
        && let Some(ring) = outline(&triangles, job.mesh.face(f), job.numbered)
    {
        return vec![ring];
    }
    triangles.into_iter().map(|t| t.to_vec()).collect()
}

/// The outline of some triangles as one face, when it goes once round every point they use;
/// starting at the face's first corner on it, or else at the new point numbered first.
fn outline(
    triangles: &[[(Key, Mix); 3]],
    face: &[u32],
    numbered: &HashMap<Key, usize>,
) -> Option<Made> {
    let mut mixes: HashMap<Key, Mix> = HashMap::new();
    let mut edges: HashSet<(Key, Key)> = HashSet::new();
    for t in triangles {
        for k in 0..3 {
            mixes.entry(t[k].0).or_insert(t[k].1);
            edges.insert((t[k].0, t[(k + 1) % 3].0));
        }
    }
    let mut next: HashMap<Key, Key> = HashMap::new();
    for &(a, b) in &edges {
        if !edges.contains(&(b, a)) && next.insert(a, b).is_some() {
            return None;
        }
    }
    if next.len() != mixes.len() || next.len() < 3 {
        return None;
    }
    let start = face
        .iter()
        .map(|&v| Key::Vertex(v))
        .find(|k| next.contains_key(k))
        .or_else(|| {
            next.keys()
                .copied()
                .min_by_key(|k| numbered.get(k).copied())
        })?;
    let mut ring = vec![start];
    let mut at = next[&start];
    while at != start {
        if ring.len() == next.len() {
            return None;
        }
        ring.push(at);
        at = *next.get(&at)?;
    }
    (ring.len() == next.len()).then(|| ring.into_iter().map(|k| (k, mixes[&k])).collect())
}

/// One piece as a mesh.
fn built(job: &Job, faces: &[Made]) -> Option<Mesh> {
    let mut keys: Vec<Key> = faces.iter().flatten().map(|&(k, _)| k).collect();
    keys.sort_by_key(|&k| job.order(k));
    keys.dedup();
    let number: HashMap<Key, u32> = keys
        .iter()
        .enumerate()
        .map(|(i, &k)| (k, index(i)))
        .collect();
    let points: Vec<Point> = keys.iter().map(|&k| job.position(k)).collect();
    let rings: Vec<Vec<u32>> = faces
        .iter()
        .map(|f| f.iter().map(|(k, _)| number[k]).collect())
        .collect();
    let vertex_mixes: Vec<Mix> = keys.iter().map(|&k| job.vertex_mix(k)).collect();
    let corner_mixes: Vec<Mix> = faces.iter().flatten().map(|&(_, m)| m).collect();
    let old = job.mesh;
    let normals = carried(old.normals(), &vertex_mixes, &corner_mixes, |items| {
        let n = blend(items);
        unit(n).unwrap_or(n)
    });
    let texture = carried(old.texture(), &vertex_mixes, &corner_mixes, blend);
    let colours = carried(old.colours(), &vertex_mixes, &corner_mixes, |items| {
        let wide = items.map(|(c, w)| (c.map(f64::from), w));
        #[allow(clippy::cast_possible_truncation)] // colours are stored as f32
        blend(wide).map(|c| c as f32)
    });
    Mesh::new(points.clone(), &rings)
        .and_then(|m| m.with_normals(normals))
        .and_then(|m| m.with_texture(texture))
        .and_then(|m| m.with_colours(colours))
        .ok()
        .or_else(|| Mesh::new(points, &rings).ok())
}

/// One kind of the old mesh's data, for the new points or corners.
fn carried<T: Copy>(
    data: &Attribute<T>,
    vertices: &[Mix],
    corners: &[Mix],
    mix: impl Fn([(T, f64); 3]) -> T,
) -> Attribute<T> {
    let of = |values: &[T], m: &Mix| mix(m.map(|(i, w)| (values[i], w)));
    match data {
        Attribute::None => Attribute::None,
        Attribute::PerVertex(values) => {
            Attribute::PerVertex(vertices.iter().map(|m| of(values, m)).collect())
        }
        Attribute::PerCorner(values) => {
            Attribute::PerCorner(corners.iter().map(|m| of(values, m)).collect())
        }
    }
}

/// The weighted sum of some values.
fn blend<const N: usize>(items: [([f64; N], f64); 3]) -> [f64; N] {
    std::array::from_fn(|i| items.iter().map(|(v, w)| v[i] * w).sum())
}
