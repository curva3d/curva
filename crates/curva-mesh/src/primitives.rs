//! Mesh primitives, as Rhino's MeshBox, MeshPlane, MeshSphere, MeshCylinder, MeshCone and
//! MeshTorus make them (spec `docs/specs/mesh-and-subd.md` §1): the same face counts and cap
//! styles, faces pointing outwards, and normals that shade them as Rhino does (flat on a box's
//! sides and a cylinder's caps, smooth around a sphere).
//!
//! Each is built in a [`Frame`]: a place and three directions, so a command can set one on any
//! construction plane, along a curve or between picked points. Counts below a shape's least are
//! raised to it, as Rhino's commands do.

use crate::{Attribute, Mesh, Point};
use std::collections::HashMap;
use std::f64::consts::TAU;

/// Where a primitive is built: its origin and three directions of unit length at right angles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The origin: a box's or plane's corner, a sphere's or torus's centre, a cylinder's or cone's
    /// base centre.
    pub origin: Point,
    /// The first direction.
    pub x: Point,
    /// The second direction.
    pub y: Point,
    /// The third direction, `x` × `y`; a cylinder or cone rises along it.
    pub z: Point,
}

impl Frame {
    /// The world's own frame at the origin.
    #[must_use]
    pub fn world() -> Self {
        Self {
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            z: [0.0, 0.0, 1.0],
        }
    }

    /// The point `a`, `b`, `c` along its directions from its origin.
    #[must_use]
    pub fn at(&self, a: f64, b: f64, c: f64) -> Point {
        std::array::from_fn(|i| self.origin[i] + a * self.x[i] + b * self.y[i] + c * self.z[i])
    }

    /// A direction given in the frame's terms, in the world's.
    pub(crate) fn direction(&self, a: f64, b: f64, c: f64) -> Point {
        std::array::from_fn(|i| a * self.x[i] + b * self.y[i] + c * self.z[i])
    }
}

/// How MeshSphere lays out its faces (Rhino's `UV`, `Quads` and `Triangles` styles).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SphereStyle {
    /// Rings of quads with a fan of triangles at each pole.
    Uv {
        /// Faces from pole to pole (at least 2).
        vertical: u32,
        /// Faces around (at least 3).
        around: u32,
    },
    /// A cube's six squares, each split in four `subdivisions` times (0 to 6, as Rhino), pushed
    /// out to the sphere.
    Quads {
        /// How many times each square splits.
        subdivisions: u32,
    },
    /// An icosahedron's twenty triangles, each split in four `subdivisions` times (0 to 5), pushed
    /// out to the sphere.
    Triangles {
        /// How many times each triangle splits.
        subdivisions: u32,
    },
}

/// Builds a mesh from points, faces and a normal for each corner, with texture coordinates when
/// the points are given some.
pub(crate) struct Builder {
    points: Vec<Point>,
    pub(crate) texture: Vec<[f64; 2]>,
    faces: Vec<Vec<u32>>,
    normals: Vec<Point>,
}

impl Builder {
    pub(crate) fn new() -> Self {
        Self {
            points: Vec::new(),
            texture: Vec::new(),
            faces: Vec::new(),
            normals: Vec::new(),
        }
    }

    pub(crate) fn point(&mut self, p: Point) -> u32 {
        self.points.push(p);
        u32::try_from(self.points.len() - 1).unwrap_or(u32::MAX)
    }

    /// A point with its texture coordinates.
    pub(crate) fn textured(&mut self, p: Point, t: [f64; 2]) -> u32 {
        self.texture.push(t);
        self.point(p)
    }

    /// A copy of a point, its texture coordinates too.
    pub(crate) fn copied(&mut self, v: u32) -> u32 {
        self.textured(self.points[v as usize], self.texture[v as usize])
    }

    pub(crate) fn face(&mut self, corners: &[u32], normals: &[Point]) {
        self.faces.push(corners.to_vec());
        self.normals.extend_from_slice(normals);
    }

    /// The mesh, with normals kept per point where every corner of a point agrees.
    pub(crate) fn mesh(self) -> Mesh {
        // The builders make faces of distinct, existing, finite points.
        let mesh = Mesh::new(self.points, &self.faces).unwrap_or_default();
        let texture = self.texture;
        let corners = Attribute::PerCorner(self.normals);
        let normals = match per_vertex(&mesh, &corners) {
            Some(per_point) => Attribute::PerVertex(per_point),
            None => corners,
        };
        let mesh = mesh.clone().with_normals(normals).unwrap_or(mesh);
        if texture.is_empty() {
            return mesh;
        }
        mesh.clone()
            .with_texture(Attribute::PerVertex(texture))
            .unwrap_or(mesh)
    }
}

/// Per-corner normals as one per point, when each point's corners agree.
fn per_vertex(mesh: &Mesh, corners: &Attribute<Point>) -> Option<Vec<Point>> {
    let Attribute::PerCorner(values) = corners else {
        return None;
    };
    let mut out: Vec<Option<Point>> = vec![None; mesh.vertex_count()];
    for (c, &v) in mesh.corners().iter().enumerate() {
        match out[v as usize] {
            None => out[v as usize] = Some(values[c]),
            Some(seen) if seen == values[c] => {}
            Some(_) => return None,
        }
    }
    Some(out.into_iter().map(Option::unwrap_or_default).collect())
}

pub(crate) fn unit(v: Point) -> Point {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0.0 { v.map(|c| c / l) } else { v }
}

pub(crate) fn neg(v: Point) -> Point {
    v.map(|c| -c)
}

/// A grid of quads on one flat side, `nu` by `nv`, from `corner` along `u` and `v` (its outside
/// is `u` × `v`); points are shared within the side through `at`. `place`
/// gives a point's key, its place and its texture coordinates.
fn grid(
    b: &mut Builder,
    at: &mut HashMap<[i64; 3], u32>,
    place: impl Fn(u32, u32) -> ([i64; 3], Point, [f64; 2]),
    (nu, nv): (u32, u32),
    normal: Point,
) {
    let mut index = |i: u32, j: u32, b: &mut Builder| {
        let (key, p, t) = place(i, j);
        *at.entry(key).or_insert_with(|| b.textured(p, t))
    };
    for j in 0..nv {
        for i in 0..nu {
            let q = [
                index(i, j, b),
                index(i + 1, j, b),
                index(i + 1, j + 1, b),
                index(i, j + 1, b),
            ];
            b.face(&q, &[normal; 4]);
        }
    }
}

impl Mesh {
    /// A box from the frame's origin, `size` along its three directions, with `counts` faces
    /// along each (at least 1), as Rhino's MeshBox. Its twelve edges are unwelded, as Rhino 8
    /// makes them: each side has its own points, with its side's normal, so it shades flat.
    #[must_use]
    pub fn mesh_box(frame: &Frame, size: [f64; 3], counts: [u32; 3]) -> Self {
        let n = counts.map(|c| c.max(1));
        let mut b = Builder::new();
        let point = |g: [u32; 3]| {
            let f = |k: usize| size[k] * f64::from(g[k]) / f64::from(n[k]);
            (g.map(i64::from), frame.at(f(0), f(1), f(2)))
        };
        let [nx, ny, nz] = n;
        let (x, y, z) = (frame.x, frame.y, frame.z);
        // Each side as (fixed axis and value, the two running axes in outward order, normal).
        let sides: [(usize, u32, usize, usize, Point); 6] = [
            (2, 0, 1, 0, neg(z)),
            (2, nz, 0, 1, z),
            (1, 0, 0, 2, neg(y)),
            (1, ny, 2, 0, y),
            (0, 0, 2, 1, neg(x)),
            (0, nx, 1, 2, x),
        ];
        for (fixed, value, u, v, normal) in sides {
            // Points are keyed by their grid numbers within the side: sides share none.
            let mut at: HashMap<[i64; 3], u32> = HashMap::new();
            let place = |i: u32, j: u32| {
                let mut g = [0u32; 3];
                g[fixed] = value;
                g[u] = i;
                g[v] = j;
                let (key, p) = point(g);
                (key, p, box_texture(size, n, g, fixed))
            };
            grid(&mut b, &mut at, place, (n[u], n[v]), normal);
        }
        outward(b.mesh(), size[0] * size[1] * size[2])
    }

    /// A flat rectangle from the frame's origin, `size` along its first two directions, with
    /// `counts` faces along each (at least 1), facing the third direction, as Rhino's MeshPlane.
    #[must_use]
    pub fn mesh_plane(frame: &Frame, size: [f64; 2], counts: [u32; 2]) -> Self {
        let [nx, ny] = counts.map(|c| c.max(1));
        let mut b = Builder::new();
        let mut at = HashMap::new();
        let place = |i: u32, j: u32| {
            let (a, c) = (
                size[0] * f64::from(i) / f64::from(nx),
                size[1] * f64::from(j) / f64::from(ny),
            );
            // Rhino's: the point's place across the rectangle from its lowest corner, 0 to 1.
            let t = [from_lowest(size[0], i, nx), from_lowest(size[1], j, ny)];
            ([i64::from(i), i64::from(j), 0], frame.at(a, c, 0.0), t)
        };
        // Rhino numbers the points along the first direction, row by row.
        for (j, i) in (0..=ny).flat_map(|j| (0..=nx).map(move |i| (j, i))) {
            let (key, p, t) = place(i, j);
            at.insert(key, b.textured(p, t));
        }
        grid(&mut b, &mut at, place, (nx, ny), frame.z);
        outward(b.mesh(), size[0] * size[1])
    }

    /// A sphere about the frame's origin, as Rhino's MeshSphere in each of its styles, with a
    /// normal at each point pointing straight out.
    #[must_use]
    pub fn mesh_sphere(frame: &Frame, radius: f64, style: SphereStyle) -> Self {
        let directions_and_faces = match style {
            SphereStyle::Uv { vertical, around } => uv_sphere(vertical.max(2), around.max(3)),
            SphereStyle::Quads { subdivisions } => quad_sphere(subdivisions.min(6)),
            SphereStyle::Triangles { subdivisions } => ico_sphere(subdivisions.min(5)),
        };
        let (directions, faces) = directions_and_faces;
        let mut b = Builder::new();
        // Rhino gives the UV style texture coordinates and the other two none.
        if let SphereStyle::Uv { vertical, around } = style {
            b.texture = uv_texture(vertical.max(2), around.max(3));
        }
        for d in &directions {
            b.point(frame.at(radius * d[0], radius * d[1], radius * d[2]));
        }
        for f in &faces {
            let normals: Vec<Point> = f
                .iter()
                .map(|&v| {
                    let d = directions[v as usize];
                    frame.direction(d[0], d[1], d[2])
                })
                .collect();
            b.face(f, &normals);
        }
        outward(b.mesh(), radius)
    }

    /// A cylinder standing on the frame's origin along its third direction, as Rhino's
    /// MeshCylinder: `vertical` faces up its side (at least 1) and `around` it (at least 3),
    /// closed at both ends when `solid`, the ends filled with quads when `quad_caps` and `around`
    /// is even, with triangles otherwise. The side is smooth-shaded and the ends flat.
    #[must_use]
    pub fn mesh_cylinder(
        frame: &Frame,
        radius: f64,
        height: f64,
        (vertical, around): (u32, u32),
        solid: bool,
        quad_caps: bool,
    ) -> Self {
        let (nv, na) = (vertical.max(1), around.max(3));
        let mut b = Builder::new();
        // Texture coordinates: round the side and up it, 0 to 1 each, as Rhino's command.
        let ring = |b: &mut Builder, j: u32| -> Vec<u32> {
            let z = height * f64::from(j) / f64::from(nv);
            (0..na)
                .map(|k| {
                    let a = TAU * f64::from(k) / f64::from(na);
                    let t = [round(k, na, height < 0.0), f64::from(j) / f64::from(nv)];
                    b.textured(frame.at(radius * a.cos(), radius * a.sin(), z), t)
                })
                .collect()
        };
        let rings: Vec<Vec<u32>> = (0..=nv).map(|j| ring(&mut b, j)).collect();
        // Drawn down, the mesh is flipped below, its normals with it.
        let out = |a: f64| [height * a.cos(), height * a.sin(), 0.0];
        side(&mut b, frame, &rings, na, out);
        if solid {
            let quads = quad_caps && na % 2 == 0;
            let turn = height.signum();
            let bottom = b.textured(frame.origin, [0.5; 2]);
            cap(&mut b, bottom, &rings[0], neg(frame.z), (true, turn), quads);
            let top = b.textured(frame.at(0.0, 0.0, height), [0.5; 2]);
            let ring = &rings[nv as usize];
            cap(&mut b, top, ring, frame.z, (false, -turn), quads);
        }
        outward(b.mesh(), radius * height)
    }

    /// A cone standing on the frame's origin with its point `height` along the third direction,
    /// as Rhino's MeshCone: `vertical` faces from the base to the point (at least 1) and `around`
    /// it (at least 3), closed at the base when `solid`, with quads there when `quad_caps` and
    /// `around` is even. The side is smooth-shaded and the base flat.
    #[must_use]
    pub fn mesh_cone(
        frame: &Frame,
        radius: f64,
        height: f64,
        (vertical, around): (u32, u32),
        solid: bool,
        quad_caps: bool,
    ) -> Self {
        let (nv, na) = (vertical.max(1), around.max(3));
        let mut b = Builder::new();
        // Rings from the base up, shrinking to the point; the point is one vertex.
        let rings: Vec<Vec<u32>> = (0..nv)
            .map(|j| {
                let t = f64::from(j) / f64::from(nv);
                (0..na)
                    .map(|k| {
                        let a = TAU * f64::from(k) / f64::from(na);
                        let r = radius * (1.0 - t);
                        // Rhino's cone runs round the other way from its cylinder, and down.
                        let texture = [round(k, na, height > 0.0), 1.0 - t];
                        b.textured(frame.at(r * a.cos(), r * a.sin(), height * t), texture)
                    })
                    .collect()
            })
            .collect();
        // The side's normal leans up by the cone's half-angle.
        let lean = |a: f64| [height * a.cos(), height * a.sin(), radius];
        side(&mut b, frame, &rings, na, lean);
        let apex = b.textured(frame.at(0.0, 0.0, height), [0.0; 2]);
        let top = &rings[nv as usize - 1];
        for k in 0..na as usize {
            let next = (k + 1) % na as usize;
            let a = |k: usize| TAU * k as f64 / f64::from(na);
            let middle = TAU * (k as f64 + 0.5) / f64::from(na);
            let n = |a: f64| {
                let l = lean(a);
                unit(frame.direction(l[0], l[1], l[2]))
            };
            b.face(
                &[top[k], top[next], apex],
                &[n(a(k)), n(a(next)), n(middle)],
            );
        }
        if solid {
            let centre = b.textured(frame.origin, [0.5; 2]);
            cap(
                &mut b,
                centre,
                &rings[0],
                neg(frame.z),
                (true, height.signum()),
                quad_caps && na % 2 == 0,
            );
        }
        outward(b.mesh(), radius * height)
    }

    /// A torus about the frame's origin, its ring in the frame's first two directions: `major` is
    /// the ring's radius and `minor` the tube's, with `vertical` faces round the tube and `around`
    /// faces round the ring (each at least 3), as Rhino's MeshTorus.
    #[must_use]
    pub fn mesh_torus(
        frame: &Frame,
        major: f64,
        minor: f64,
        (vertical, around): (u32, u32),
    ) -> Self {
        let (nv, na) = (vertical.max(3), around.max(3));
        let mut b = Builder::new();
        let mut normal_at = Vec::new();
        for k in 0..na {
            let a = TAU * f64::from(k) / f64::from(na);
            for j in 0..nv {
                let t = TAU * f64::from(j) / f64::from(nv);
                let (r, z) = (major + minor * t.cos(), minor * t.sin());
                let texture = [round(k, na, false), round(j, nv, false)];
                b.textured(frame.at(r * a.cos(), r * a.sin(), z), texture);
                normal_at.push(frame.direction(t.cos() * a.cos(), t.cos() * a.sin(), t.sin()));
            }
        }
        let at = |k: u32, j: u32| (k % na) * nv + j % nv;
        for k in 0..na {
            for j in 0..nv {
                let q = [at(k, j), at(k + 1, j), at(k + 1, j + 1), at(k, j + 1)];
                let normals = q.map(|v| normal_at[v as usize]);
                b.face(&q, &normals);
            }
        }
        outward(b.mesh(), major * minor)
    }
}

/// Quads between successive rings of a cylinder or cone, smooth-shaded with `normal(angle)` (in
/// the frame's terms).
pub(crate) fn side(
    b: &mut Builder,
    frame: &Frame,
    rings: &[Vec<u32>],
    na: u32,
    normal: impl Fn(f64) -> Point,
) {
    let n = |k: usize| {
        let d = normal(TAU * k as f64 / f64::from(na));
        unit(frame.direction(d[0], d[1], d[2]))
    };
    for pair in rings.windows(2) {
        let (low, high) = (&pair[0], &pair[1]);
        for k in 0..na as usize {
            let next = (k + 1) % na as usize;
            b.face(
                &[low[k], low[next], high[next], high[k]],
                &[n(k), n(next), n(next), n(k)],
            );
        }
    }
}

/// An end filled from its centre: a fan of triangles, or of quads taking two edges each. Its
/// rim is unwelded from the side, as Rhino 8 makes it: the end has its own copy of the ring. Its
/// texture is the disc in the middle of the unit square, mirrored when `turn` is -1.
pub(crate) fn cap(
    b: &mut Builder,
    centre: u32,
    ring: &[u32],
    normal: Point,
    (bottom, turn): (bool, f64),
    quads: bool,
) {
    let n = ring.len();
    let ring: Vec<u32> = ring
        .iter()
        .enumerate()
        .map(|(k, &v)| {
            let p = b.points[v as usize];
            let a = TAU * k as f64 / n as f64;
            b.textured(p, [0.5 + 0.5 * a.cos(), 0.5 + 0.5 * turn * a.sin()])
        })
        .collect();
    let step = if quads { 2 } else { 1 };
    for k in (0..n).step_by(step) {
        let mut face = vec![centre];
        face.extend((0..=step).map(|s| ring[(k + s) % n]));
        if bottom {
            face[1..].reverse();
        }
        let normals = vec![normal; face.len()];
        b.face(&face, &normals);
    }
}

/// How far `step` of `count` is from the lower end of a side of `size`, from 0 to 1.
fn from_lowest(size: f64, step: u32, count: u32) -> f64 {
    let step = if size < 0.0 { count - step } else { step };
    f64::from(step) / f64::from(count)
}

/// How far step `k` of `count` is round a circle, from 0 to 1, the other way when `back`.
pub(crate) fn round(k: u32, count: u32, back: bool) -> f64 {
    let k = if back { (count - k) % count } else { k };
    f64::from(k) / f64::from(count)
}

/// The texture coordinates of MeshBox's point `g` (grid numbers of `n`) on its side across axis
/// `fixed`, as Rhino 8 measured: each side has the whole unit square. They run from the box's
/// lowest corner; a box of negative height is turned half round its first direction, so its
/// second and third run the other way.
fn box_texture(size: [f64; 3], n: [u32; 3], g: [u32; 3], fixed: usize) -> [f64; 2] {
    let a = from_lowest(size[0], g[0], n[0]);
    let b = from_lowest(size[1] * size[2].signum(), g[1], n[1]);
    let c = from_lowest(1.0, g[2], n[2]);
    match (fixed, [a, b, c][fixed] > 0.5) {
        (2, false) => [a, 1.0 - b],
        (2, true) => [a, b],
        (1, false) => [a, c],
        (1, true) => [1.0 - a, c],
        (_, false) => [1.0 - b, c],
        (_, true) => [b, c],
    }
}

/// The mesh turned to face out when a size given was negative (a mirrored frame turns it too).
pub(crate) fn outward(mesh: Mesh, sign: f64) -> Mesh {
    if sign < 0.0 { mesh.flipped() } else { mesh }
}

/// A UV sphere's unit directions and faces: the south pole, rings from south to north each
/// starting on the first direction and running towards the second, then the north pole, as
/// Rhino orders them.
fn uv_sphere(vertical: u32, around: u32) -> (Vec<Point>, Vec<Vec<u32>>) {
    let mut d = vec![[0.0, 0.0, -1.0]];
    for r in 1..vertical {
        let phi =
            std::f64::consts::PI * f64::from(r) / f64::from(vertical) - std::f64::consts::FRAC_PI_2;
        for k in 0..around {
            let theta = TAU * f64::from(k) / f64::from(around);
            d.push([phi.cos() * theta.cos(), phi.cos() * theta.sin(), phi.sin()]);
        }
    }
    d.push([0.0, 0.0, 1.0]);
    (d, uv_faces(vertical, around, false))
}

/// A UV sphere's faces, in [`uv_sphere`]'s order: at each pole a fan of triangles, or with
/// `quad_caps` of quads taking two edges each (`around` even).
pub(crate) fn uv_faces(vertical: u32, around: u32, quad_caps: bool) -> Vec<Vec<u32>> {
    let north = 1 + (vertical - 1) * around;
    let step = if quad_caps { 2 } else { 1 };
    let at = |r: u32, k: u32| 1 + (r - 1) * around + k % around;
    let mut faces = Vec::new();
    for k in (0..around).step_by(step as usize) {
        let mut face = vec![0];
        face.extend((0..=step).rev().map(|s| at(1, k + s)));
        faces.push(face);
    }
    for r in 1..vertical - 1 {
        for k in 0..around {
            faces.push(vec![at(r, k), at(r, k + 1), at(r + 1, k + 1), at(r + 1, k)]);
        }
    }
    for k in (0..around).step_by(step as usize) {
        let mut face: Vec<u32> = (0..=step).map(|s| at(vertical - 1, k + s)).collect();
        face.push(north);
        faces.push(face);
    }
    faces
}

/// A UV sphere's texture coordinates, in [`uv_sphere`]'s order: round it and up it, 0 to 1 each,
/// with both poles at 0 round.
pub(crate) fn uv_texture(vertical: u32, around: u32) -> Vec<[f64; 2]> {
    let mut t = vec![[0.0, 0.0]];
    for r in 1..vertical {
        let up = f64::from(r) / f64::from(vertical);
        t.extend((0..around).map(|k| [round(k, around, false), up]));
    }
    t.push([0.0, 1.0]);
    t
}

/// Splits each face in four `times` times, pushing new points out to the unit sphere: a
/// triangle by its edges' midpoints, a quad by those and its centre.
fn subdivide(
    mut d: Vec<Point>,
    mut faces: Vec<Vec<u32>>,
    times: u32,
) -> (Vec<Point>, Vec<Vec<u32>>) {
    for _ in 0..times {
        let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
        let mut middle = |a: u32, b: u32, d: &mut Vec<Point>| {
            *middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (p, q) = (d[a as usize], d[b as usize]);
                d.push(unit(std::array::from_fn(|i| p[i] + q[i])));
                u32::try_from(d.len() - 1).unwrap_or(u32::MAX)
            })
        };
        let mut next = Vec::with_capacity(faces.len() * 4);
        for f in &faces {
            let m: Vec<u32> = (0..f.len())
                .map(|k| middle(f[k], f[(k + 1) % f.len()], &mut d))
                .collect();
            if f.len() == 3 {
                next.push(vec![f[0], m[0], m[2]]);
                next.push(vec![m[0], f[1], m[1]]);
                next.push(vec![m[2], m[1], f[2]]);
                next.push(vec![m[0], m[1], m[2]]);
            } else {
                let sum = f.iter().fold([0.0; 3], |s, &v| {
                    let p = d[v as usize];
                    [s[0] + p[0], s[1] + p[1], s[2] + p[2]]
                });
                d.push(unit(sum));
                let c = u32::try_from(d.len() - 1).unwrap_or(u32::MAX);
                for k in 0..4 {
                    next.push(vec![f[k], m[k], c, m[(k + 3) % 4]]);
                }
            }
        }
        faces = next;
    }
    (d, faces)
}

/// A cube on the unit sphere, its six squares split into 2^`times` by 2^`times`.
fn quad_sphere(times: u32) -> (Vec<Point>, Vec<Vec<u32>>) {
    // Each square becomes a grid of 2^times by 2^times at equal angles seen from the centre, then
    // pushed out to the sphere, the most even of the usual layouts. Rhino's own layout is none of
    // the usual ones (its points sit between an even grid's and this one's); sizes agree to 0.3%.
    let n: i64 = 1 << times;
    let corner = |i: u32| -> [i64; 3] { [1, 2, 4].map(|bit| if i & bit == 0 { -n } else { n }) };
    let faces = vec![
        vec![0, 2, 3, 1],
        vec![4, 5, 7, 6],
        vec![0, 1, 5, 4],
        vec![2, 6, 7, 3],
        vec![0, 4, 6, 2],
        vec![1, 3, 7, 5],
    ];
    let mut d: Vec<Point> = Vec::new();
    let mut at: HashMap<[i64; 3], u32> = HashMap::new();
    let mut out = Vec::new();
    for f in &faces {
        let [a, b, _, e] = [f[0], f[1], f[2], f[3]].map(corner);
        let mut point = |i: i64, j: i64| -> u32 {
            // Grid steps of 2 between corners 2n apart, so every point is a whole number.
            let key: [i64; 3] =
                std::array::from_fn(|k| a[k] + (b[k] - a[k]) / n * i + (e[k] - a[k]) / n * j);
            *at.entry(key).or_insert_with(|| {
                #[allow(clippy::cast_precision_loss)]
                let angle = |c: i64| (std::f64::consts::FRAC_PI_4 * c as f64 / n as f64).tan();
                d.push(unit(key.map(angle)));
                u32::try_from(d.len() - 1).unwrap_or(u32::MAX)
            })
        };
        for j in 0..n {
            for i in 0..n {
                out.push(vec![
                    point(i, j),
                    point(i + 1, j),
                    point(i + 1, j + 1),
                    point(i, j + 1),
                ]);
            }
        }
    }
    (d, out)
}

/// An icosahedron on the unit sphere, its twenty triangles split `times` times.
fn ico_sphere(times: u32) -> (Vec<Point>, Vec<Vec<u32>>) {
    let g = f64::midpoint(1.0, 5.0_f64.sqrt());
    let raw = [
        [-1.0, g, 0.0],
        [1.0, g, 0.0],
        [-1.0, -g, 0.0],
        [1.0, -g, 0.0],
        [0.0, -1.0, g],
        [0.0, 1.0, g],
        [0.0, -1.0, -g],
        [0.0, 1.0, -g],
        [g, 0.0, -1.0],
        [g, 0.0, 1.0],
        [-g, 0.0, -1.0],
        [-g, 0.0, 1.0],
    ];
    let d: Vec<Point> = raw.iter().map(|&p| unit(p)).collect();
    let faces: Vec<Vec<u32>> = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ]
    .iter()
    .map(|f| f.to_vec())
    .collect();
    subdivide(d, faces, times)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Rhino 8's numbers for the same shapes (RhinoCommon's `Mesh.CreateFrom…`, 17 November
    // 2026, its vertex counts again 25 November 2026, #690). As Rhino, hard edges (a box's edges,
    // the rims of cylinder and cone ends) are separate points at one place, and the faces still
    // join there, so the meshes are closed.

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 5e-7
    }

    fn quads(m: &Mesh) -> usize {
        m.faces().filter(|f| f.len() == 4).count()
    }

    fn assert_good(m: &Mesh) {
        let report = m.check(1e-9);
        assert!(report.is_good(), "{report:?}");
        assert!(m.is_closed());
    }

    #[test]
    fn a_box_matches_rhinos() {
        let m = Mesh::mesh_box(&Frame::world(), [2.0, 3.0, 4.0], [2, 3, 4]);
        assert_eq!((m.vertex_count(), m.face_count(), quads(&m)), (94, 52, 52));
        assert_eq!(m.volume(), Some(24.0));
        assert!(close(m.area(), 52.0));
        assert_good(&m);
        let Attribute::PerVertex(n) = m.normals() else {
            panic!("flat sides: each side's points carry its normal")
        };
        assert_eq!(n[0], [0.0, 0.0, -1.0]);
        assert_eq!(m.naked_edges(), Vec::<[u32; 2]>::new());
        let ten = Mesh::mesh_box(&Frame::world(), [10.0; 3], [10, 10, 10]);
        assert_eq!((ten.vertex_count(), ten.face_count()), (726, 600));
        assert_eq!(ten.volume(), Some(1000.0));
        // Its outline, as Rhino draws it: both sides of each of its twelve edges, 10 segments each.
        assert_eq!(ten.outline_edges().len(), 2 * 12 * 10);
        assert!(ten.naked_edges().is_empty());
        let one = Mesh::mesh_box(&Frame::world(), [2.0, 3.0, 4.0], [0, 1, 1]);
        assert_eq!(
            (one.vertex_count(), one.face_count()),
            (24, 6),
            "counts raised to 1"
        );
    }

    #[test]
    fn a_plane_matches_rhinos() {
        let m = Mesh::mesh_plane(&Frame::world(), [4.0, 3.0], [4, 3]);
        assert_eq!((m.vertex_count(), m.face_count()), (20, 12));
        assert!(close(m.area(), 12.0));
        assert_eq!(
            m.normals(),
            &Attribute::PerVertex(vec![[0.0, 0.0, 1.0]; 20])
        );
        assert!(m.faces().all(|f| {
            let p: Vec<Point> = f.iter().map(|&v| m.vertices()[v as usize]).collect();
            crate::triangulate::newell_normal(&p)[2] > 0.0
        }));
    }

    #[test]
    fn the_three_sphere_styles_match_rhinos() {
        let uv = Mesh::mesh_sphere(
            &Frame::world(),
            1.0,
            SphereStyle::Uv {
                vertical: 10,
                around: 12,
            },
        );
        assert_eq!(
            (uv.vertex_count(), uv.face_count(), quads(&uv)),
            (110, 120, 96)
        );
        assert!(close(uv.volume().unwrap(), 3.902113), "{:?}", uv.volume());
        assert!(close(uv.area(), 12.130779));
        assert_good(&uv);
        let q = Mesh::mesh_sphere(&Frame::world(), 1.0, SphereStyle::Quads { subdivisions: 2 });
        assert_eq!((q.vertex_count(), q.face_count(), quads(&q)), (98, 96, 96));
        // Rhino places its points its own way: within 0.3% of its 3.923928 and 12.154314.
        assert!(
            (q.volume().unwrap() / 3.923928 - 1.0).abs() < 0.003,
            "{:?}",
            q.volume()
        );
        assert!((q.area() / 12.154314 - 1.0).abs() < 0.003, "{}", q.area());
        assert_good(&q);
        let t = Mesh::mesh_sphere(
            &Frame::world(),
            1.0,
            SphereStyle::Triangles { subdivisions: 1 },
        );
        assert_eq!((t.vertex_count(), t.face_count()), (42, 80));
        assert!(close(t.volume().unwrap(), 3.658712), "{:?}", t.volume());
        assert!(close(t.area(), 11.665931));
        assert_good(&t);
        assert!(
            matches!(uv.normals(), Attribute::PerVertex(_)),
            "smooth: one normal per point"
        );
    }

    #[test]
    fn cylinders_match_rhinos_with_each_cap_style() {
        let tri = Mesh::mesh_cylinder(&Frame::world(), 1.0, 2.0, (3, 8), true, false);
        assert_eq!(
            (tri.vertex_count(), tri.face_count(), quads(&tri)),
            (50, 40, 24)
        );
        assert!(close(tri.area(), 17.902724));
        // The octagonal prism holds 2√2 × 2. Rhino's own reports 3.771236: one of its caps faces
        // in (Rhino calls it not oriented); Curva's face out.
        assert!(close(tri.volume().unwrap(), 4.0 * 2f64.sqrt()));
        assert_good(&tri);
        let quad = Mesh::mesh_cylinder(&Frame::world(), 1.0, 2.0, (3, 8), true, true);
        assert_eq!(
            (quad.vertex_count(), quad.face_count(), quads(&quad)),
            (50, 32, 32)
        );
        let ten = Mesh::mesh_cylinder(&Frame::world(), 3.0, 10.0, (10, 10), true, false);
        assert_eq!((ten.vertex_count(), ten.face_count()), (132, 120));
        assert_good(&quad);
        let odd = Mesh::mesh_cylinder(&Frame::world(), 1.0, 2.0, (3, 7), true, true);
        assert_eq!(
            odd.face_count(),
            35,
            "an odd count always gets triangles, as Rhino"
        );
        let open = Mesh::mesh_cylinder(&Frame::world(), 1.0, 2.0, (3, 8), false, false);
        assert_eq!((open.vertex_count(), open.face_count()), (32, 24));
        assert!(close(open.area(), 12.24587));
        assert!(!open.is_closed());
    }

    #[test]
    fn cones_match_rhinos() {
        let tri = Mesh::mesh_cone(&Frame::world(), 1.0, 2.0, (3, 8), true, false);
        assert_eq!(
            (tri.vertex_count(), tri.face_count(), quads(&tri)),
            (34, 32, 16)
        );
        assert!(close(tri.volume().unwrap(), 1.885618));
        assert!(close(tri.area(), 9.573079));
        assert_good(&tri);
        let quad = Mesh::mesh_cone(&Frame::world(), 1.0, 2.0, (3, 8), true, true);
        assert_eq!(
            (quad.vertex_count(), quad.face_count(), quads(&quad)),
            (34, 28, 20)
        );
        assert_good(&quad);
        let ten = Mesh::mesh_cone(&Frame::world(), 3.0, 10.0, (10, 10), true, false);
        assert_eq!(
            (ten.vertex_count(), ten.face_count()),
            (112, 110),
            "Rhino's defaults"
        );
        let open = Mesh::mesh_cone(&Frame::world(), 1.0, 2.0, (3, 8), false, false);
        assert_eq!((open.vertex_count(), open.face_count()), (25, 24));
        assert!(close(open.area(), 6.744652));
    }

    #[test]
    fn a_torus_matches_rhinos() {
        let m = Mesh::mesh_torus(&Frame::world(), 3.0, 1.0, (6, 8));
        assert_eq!((m.vertex_count(), m.face_count(), quads(&m)), (48, 48, 48));
        assert!(close(m.volume().unwrap(), 44.090815));
        assert!(close(m.area(), 106.058778));
        assert_good(&m);
    }

    #[test]
    fn shapes_on_a_tilted_frame_far_away_keep_their_sizes() {
        let s = 0.5_f64.sqrt();
        let frame = Frame {
            origin: [1.0e6, -2.0e6, 300.0],
            x: [s, s, 0.0],
            y: [-s, s, 0.0],
            z: [0.0, 0.0, 1.0],
        };
        let b = Mesh::mesh_box(&frame, [2.0, 3.0, 4.0], [2, 3, 4]);
        assert!((b.volume().unwrap() - 24.0).abs() < 1e-6);
        let t = Mesh::mesh_torus(&frame, 3.0, 1.0, (6, 8));
        assert!((t.volume().unwrap() - 44.090815).abs() < 1e-5);
        assert_good(&t);
    }

    #[test]
    fn a_cylinder_drawn_down_shades_outwards() {
        for height in [4.0, -4.0] {
            let m = Mesh::mesh_cylinder(&Frame::world(), 2.0, height, (2, 8), true, false);
            let Attribute::PerVertex(normals) = m.normals() else {
                panic!("one normal per point")
            };
            assert!(
                (normals[0][0] - 1.0).abs() < 1e-12,
                "{height}: {:?}",
                normals[0]
            );
        }
    }

    #[test]
    fn negative_sizes_still_face_out() {
        let b = Mesh::mesh_box(&Frame::world(), [-2.0, 3.0, 4.0], [1, 1, 1]);
        assert_eq!(b.volume(), Some(24.0));
    }

    /// Each (point, texture) is one of Rhino 8's, from its commands at 10 × 10 faces on
    /// 2 December 2026; the mesh must have that point with those texture coordinates.
    fn assert_texture(m: &Mesh, rhino: &[(Point, [f64; 2])]) {
        let Attribute::PerVertex(texture) = m.texture() else {
            panic!("texture coordinates for each point")
        };
        for (p, t) in rhino {
            let found = m.vertices().iter().zip(texture).any(|(q, u)| {
                (0..3).all(|i| (p[i] - q[i]).abs() < 1e-4)
                    && (0..2).all(|i| (t[i] - u[i]).abs() < 1e-5)
            });
            assert!(found, "Rhino has {t:?} at {p:?}");
        }
    }

    /// The four texture corners of each side of a box, as Rhino lists them, with the mesh's points
    /// taken side by side in Curva's order (bottom, top, front, back, left, right).
    fn assert_box_texture(m: &Mesh, rhino: [[Point; 4]; 6]) {
        let Attribute::PerVertex(texture) = m.texture() else {
            panic!("texture coordinates for each point")
        };
        let each = m.vertex_count() / 6;
        for (side, corners) in rhino.iter().enumerate() {
            let range = side * each..(side + 1) * each;
            for (p, t) in corners
                .iter()
                .zip([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]])
            {
                let at = range.clone().find(|&v| m.vertices()[v] == *p);
                assert_eq!(at.map(|v| texture[v]), Some(t), "side {side} at {p:?}");
            }
        }
    }

    #[test]
    fn planes_have_rhinos_texture_coordinates() {
        let w = Frame::world();
        let corners = |x: [f64; 2], y: [f64; 2]| {
            [
                ([x[0], y[0], 0.0], [0.0, 0.0]),
                ([x[1], y[0], 0.0], [1.0, 0.0]),
                ([x[0], y[1], 0.0], [0.0, 1.0]),
                ([x[1], y[1], 0.0], [1.0, 1.0]),
            ]
        };
        let plane = |size: [f64; 2]| Mesh::mesh_plane(&w, size, [10, 10]);
        assert_texture(&plane([2.0, 3.0]), &corners([0.0, 2.0], [0.0, 3.0]));
        assert_texture(&plane([-2.0, 3.0]), &corners([-2.0, 0.0], [0.0, 3.0]));
        assert_texture(&plane([-2.0, -3.0]), &corners([-2.0, 0.0], [-3.0, 0.0]));
    }

    #[test]
    fn a_planes_points_run_along_x_first_as_rhinos() {
        let m = Mesh::mesh_plane(&Frame::world(), [2.0, 2.0], [2, 2]);
        let rhino: Vec<Point> = (0..9)
            .map(|k| [f64::from(k % 3), f64::from(k / 3), 0.0])
            .collect();
        assert_eq!(m.vertices(), rhino);
    }

    #[test]
    fn boxes_have_rhinos_texture_coordinates() {
        // `y0` is the front: the far side of y for a box drawn downwards.
        let rhino = |[x0, x1]: [f64; 2], [y0, y1]: [f64; 2], z: f64| {
            [
                [[x0, y1, 0.0], [x1, y1, 0.0], [x0, y0, 0.0], [x1, y0, 0.0]],
                [[x0, y0, z], [x1, y0, z], [x0, y1, z], [x1, y1, z]],
                [[x0, y0, 0.0], [x1, y0, 0.0], [x0, y0, z], [x1, y0, z]],
                [[x1, y1, 0.0], [x0, y1, 0.0], [x1, y1, z], [x0, y1, z]],
                [[x0, y1, 0.0], [x0, y0, 0.0], [x0, y1, z], [x0, y0, z]],
                [[x1, y0, 0.0], [x1, y1, 0.0], [x1, y0, z], [x1, y1, z]],
            ]
        };
        let boxed = |size: [f64; 3]| Mesh::mesh_box(&Frame::world(), size, [10; 3]);
        let up = boxed([2.0, 3.0, 4.0]);
        assert_box_texture(&up, rhino([0.0, 2.0], [0.0, 3.0], 4.0));
        // Curva's sides go by its own directions, so a box drawn the other way has its front and
        // back, or left and right, in the other order.
        let mut left = rhino([-2.0, 0.0], [0.0, 3.0], 4.0);
        left.swap(4, 5);
        assert_box_texture(&boxed([-2.0, 3.0, 4.0]), left);
        let mut down = rhino([0.0, 2.0], [3.0, 0.0], -4.0);
        down.swap(2, 3);
        assert_box_texture(&boxed([2.0, 3.0, -4.0]), down);
    }

    #[test]
    fn spheres_and_toruses_have_rhinos_texture_coordinates() {
        let w = Frame::world();
        let uv = SphereStyle::Uv {
            vertical: 10,
            around: 10,
        };
        assert_texture(
            &Mesh::mesh_sphere(&w, 1.0, uv),
            &[
                ([0.0, 0.0, -1.0], [0.0, 0.0]),
                ([0.25, 0.181636, -0.951057], [0.1, 0.1]),
                ([0.25, -0.181636, 0.951057], [0.9, 0.9]),
                ([0.0, 0.0, 1.0], [0.0, 1.0]),
            ],
        );
        for style in [
            SphereStyle::Quads { subdivisions: 1 },
            SphereStyle::Triangles { subdivisions: 1 },
        ] {
            let m = Mesh::mesh_sphere(&w, 1.0, style);
            assert_eq!(m.texture(), &Attribute::None, "Rhino gives these none");
        }
        assert_texture(
            &Mesh::mesh_torus(&w, 3.0, 1.0, (10, 10)),
            &[
                ([4.0, 0.0, 0.0], [0.0, 0.0]),
                ([3.236068, 2.351141, 0.0], [0.1, 0.0]),
                ([3.809017, 0.0, 0.587785], [0.0, 0.1]),
                ([3.809017, 0.0, -0.587785], [0.0, 0.9]),
            ],
        );
    }

    #[test]
    fn cylinders_and_cones_have_rhinos_texture_coordinates() {
        let w = Frame::world();
        let c = 0.809017;
        // Upwards and downwards: Rhino's downwards ones are turned half round the first direction.
        for (h, s) in [(2.0, 0.587785), (-2.0, -0.587785)] {
            assert_texture(
                &Mesh::mesh_cylinder(&w, 1.0, h, (10, 10), true, false),
                &[
                    ([1.0, 0.0, 0.0], [0.0, 0.0]),
                    ([c, s, 0.0], [0.1, 0.0]),
                    ([c, s, h / 10.0], [0.1, 0.1]),
                    ([c, s, h], [0.1, 1.0]),
                    ([0.0, 0.0, 0.0], [0.5, 0.5]),
                    ([c, s, 0.0], [0.904508, 0.793893]),
                    ([0.0, 0.0, h], [0.5, 0.5]),
                    ([c, s, h], [0.904508, 0.206107]),
                ],
            );
            assert_texture(
                &Mesh::mesh_cone(&w, 1.0, h, (10, 10), true, false),
                &[
                    ([0.0, 0.0, h], [0.0, 0.0]),
                    ([c / 10.0, -s / 10.0, 0.9 * h], [0.1, 0.1]),
                    ([1.0, 0.0, 0.0], [0.0, 1.0]),
                    ([c, -s, 0.0], [0.1, 1.0]),
                    ([0.0, 0.0, 0.0], [0.5, 0.5]),
                    ([c, -s, 0.0], [0.904508, 0.206107]),
                ],
            );
        }
    }
}
