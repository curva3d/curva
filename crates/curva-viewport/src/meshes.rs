//! Mesh objects (#267, spec `mesh-and-subd.md` §4, Stage A) as the triangles the viewport draws
//! bodies from, so Bevy shades them and picking and snapping find them as they do bodies.

use curva_kernel::BodyMesh;
use curva_kernel::Point;

/// A mesh's faces as triangles with a normal at each corner, in the form bodies are drawn from.
///
/// Normals the mesh carries are kept: per corner, so an unwelded edge shades as a hard crease;
/// per vertex, shared by the faces around it. A mesh without normals gets them from its faces,
/// averaged at each vertex, so welded edges shade smooth, as Rhino shades a mesh it reads without
/// normals. Each triangle is listed under the face it came from, for picking faces later (#333).
/// With it, the colour at each of its positions when the mesh has vertex colours, per vertex or
/// per corner as stored.
///
/// Each corner of each triangle gets a position of its own, as a SubD shown flat colours each
/// face's corners apart ([`crate::subds::face_colours`]); meshes share them
/// ([`shared_body_mesh`]).
#[must_use]
pub(crate) fn body_mesh(mesh: &curva_mesh::Mesh) -> (BodyMesh, Option<Vec<[f32; 3]>>) {
    drawn_mesh(mesh, false)
}

/// [`body_mesh`] with corners sharing a position wherever they carry the same normal and colour:
/// a welded mesh draws from its own vertices, about a third as many as its corners, each of which
/// had one of its own (on the *meshes* scene, 47 million for 15.7 million triangles). An unwelded
/// edge, or corners of one vertex carrying different normals or colours, keep one each. Corner `k`
/// of triangle `t` is drawn at position `triangles[t][k]`, as [`crate::turns::mesh_silhouette`]
/// reads them.
#[must_use]
pub(crate) fn shared_body_mesh(mesh: &curva_mesh::Mesh) -> (BodyMesh, Option<Vec<[f32; 3]>>) {
    drawn_mesh(mesh, true)
}

/// [`body_mesh`], or [`shared_body_mesh`] when `share`.
fn drawn_mesh(mesh: &curva_mesh::Mesh, share: bool) -> (BodyMesh, Option<Vec<[f32; 3]>>) {
    const NONE: u32 = u32::MAX;
    let split = mesh.triangles();
    let vertices = mesh.vertices();
    let given = !mesh.normals().is_none();
    let coloured = !mesh.colours().is_none();
    let mut colours = Vec::new();
    let most = if share {
        vertices.len()
    } else {
        split.triangles.len() * 3
    };
    let mut out = BodyMesh {
        positions: Vec::with_capacity(most),
        normals: Vec::with_capacity(most),
        triangles: Vec::with_capacity(split.triangles.len()),
        triangle_faces: split.faces.iter().map(|&f| f as usize).collect(),
        ..BodyMesh::default()
    };
    let smooth = if given {
        Vec::new()
    } else {
        vertex_normals(vertices, &split.triangles)
    };
    // When sharing: the position last made for each of the mesh's vertices, and for each position
    // the one made before it for the same vertex, if any.
    let mut newest = if share {
        vec![NONE; vertices.len()]
    } else {
        Vec::new()
    };
    let mut older: Vec<u32> = Vec::new();
    for (triangle, corners) in split.triangles.iter().zip(&split.corners) {
        let mut drawn = [NONE; 3];
        for (at, (&vertex, &corner)) in drawn.iter_mut().zip(triangle.iter().zip(corners)) {
            let v = vertex as usize;
            let normal = if given {
                mesh.normals()
                    .at(corner as usize, v)
                    .copied()
                    .unwrap_or_default()
            } else {
                smooth[v]
            };
            let colour = coloured.then(|| {
                mesh.colours()
                    .at(corner as usize, v)
                    .copied()
                    .unwrap_or([1.0; 3])
            });
            let mut same = if share { newest[v] } else { NONE };
            while same != NONE
                && (out.normals[same as usize] != normal
                    || colour.is_some_and(|c| colours[same as usize] != c))
            {
                same = older[same as usize];
            }
            if same == NONE {
                same = u32::try_from(out.positions.len()).unwrap_or(NONE);
                out.positions.push(vertices[v]);
                out.normals.push(normal);
                colours.extend(colour);
                if share {
                    older.push(newest[v]);
                    newest[v] = same;
                }
            }
            *at = same;
        }
        out.triangles.push(drawn);
    }
    (out, coloured.then_some(colours))
}

/// Each vertex's normal: the faces around it, each weighted by its area, added and made one long.
fn vertex_normals(vertices: &[Point], triangles: &[[u32; 3]]) -> Vec<Point> {
    let mut sums = vec![[0.0; 3]; vertices.len()];
    for &[a, b, c] in triangles {
        let (p, q, r) = (
            vertices[a as usize],
            vertices[b as usize],
            vertices[c as usize],
        );
        let (u, w) = (sub(q, p), sub(r, p));
        // Twice the triangle's area, pointing out of its counter-clockwise side.
        let n = [
            u[1] * w[2] - u[2] * w[1],
            u[2] * w[0] - u[0] * w[2],
            u[0] * w[1] - u[1] * w[0],
        ];
        for v in [a, b, c] {
            let s = &mut sums[v as usize];
            *s = std::array::from_fn(|k| s[k] + n[k]);
        }
    }
    sums.into_iter()
        .map(|s| {
            let length = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
            if length > 0.0 {
                s.map(|v| v / length)
            } else {
                s
            }
        })
        .collect()
}

fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|k| a[k] - b[k])
}

/// The edges of `mesh`, each once, as lines over the surface it was made from (#407): in the colour
/// of every preview and a pixel wide, as a mesh has many. A mesh's faces cut inside a curved
/// surface, by at most `strays`, so its corners are lifted out by that much, or by a thousandth of
/// its size if more, and the surface's own faces do not cover its edges. Measured from `origin`.
#[must_use]
pub fn mesh_preview_lines(
    mesh: &curva_mesh::Mesh,
    strays: f64,
    origin: curva_kernel::Point,
) -> Vec<crate::Vertex> {
    let points = mesh.vertices();
    let Some((low, high)) = crate::snap::box_around(points) else {
        return Vec::new();
    };
    // Corners in the same place are one, so the two sides of an unwelded edge lift together.
    let place = places(points);
    let mut out = vec![[0.0; 3]; points.len()];
    for triangle in mesh.triangles().triangles {
        let [a, b, c] = triangle.map(|v| v as usize);
        if a.max(b).max(c) >= points.len() {
            continue;
        }
        let turn = cross(sub(points[b], points[a]), sub(points[c], points[a]));
        for v in [a, b, c] {
            let sum: &mut curva_kernel::Point = &mut out[place[v]];
            *sum = std::array::from_fn(|k| sum[k] + turn[k]);
        }
    }
    let length = |v: curva_kernel::Point| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    let lift = strays.max(length(sub(high, low)) * 1e-3);
    let lifted = |v: usize| {
        let long = length(out[v]).max(f64::MIN_POSITIVE);
        std::array::from_fn(|k| points[v][k] + out[v][k] / long * lift)
    };
    let end = |v: usize| crate::Vertex {
        position: crate::narrow_from(lifted(v), origin),
        colour: crate::PREVIEW_COLOUR,
        width: -1.0,
        object: crate::NO_OBJECT,
        kind: crate::LineKind::Given,
        pattern: 0,
    };
    let mut seen = std::collections::HashSet::new();
    unique_edges(mesh, points.len())
        .into_iter()
        .map(|(a, b)| (place[a].min(place[b]), place[a].max(place[b])))
        .filter(|&(a, b)| a != b && seen.insert((a, b)))
        .flat_map(|(a, b)| [end(a), end(b)])
        .collect()
}

fn cross(a: curva_kernel::Point, b: curva_kernel::Point) -> curva_kernel::Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Most points a mesh's wire chain holds, so each chain's box stays small enough for picking
/// and drawing to pass over chains far from the cursor or the view.
const CHAIN_POINTS: usize = 256;

/// A mesh's edges, each once, joined end to end into chains of up to [`CHAIN_POINTS`] points:
/// a scan's millions of edges become thousands of drawn lines rather than millions.
pub(crate) fn wires(mesh: &curva_mesh::Mesh) -> Vec<curva_kernel::Curve> {
    chains(mesh.vertices(), unique_edges(mesh, mesh.vertices().len()))
}

/// A mesh's outline edges, as Rhino 8 draws them round it with its silhouette: `borders`, its
/// open borders and unwelded seams by vertex number ([`crate::turns::mesh_silhouette`]),
/// each seam once though both its sides are listed, joined into chains as its wires are (#663).
pub(crate) fn outline(mesh: &curva_mesh::Mesh, borders: &[[u32; 2]]) -> Vec<curva_kernel::Curve> {
    let points = mesh.vertices();
    let place = places(points);
    let mut seen = std::collections::HashSet::new();
    let edges = borders
        .iter()
        .map(|&[a, b]| (a as usize, b as usize))
        .filter(|&(a, b)| a < points.len() && b < points.len())
        .map(|(a, b)| (place[a], place[b]))
        .filter(|&(a, b)| a != b && seen.insert((a.min(b), a.max(b))))
        .collect();
    chains(points, edges)
}

/// For each of `points`, the first of them in the same place, so points of an unwelded seam
/// count as one.
fn places(points: &[curva_kernel::Point]) -> Vec<usize> {
    let mut first = std::collections::HashMap::with_capacity(points.len());
    (0..points.len())
        .map(|v| {
            *first
                .entry(points[v].map(|c| (c + 0.0).to_bits()))
                .or_insert(v)
        })
        .collect()
}

/// `edges` between `points`, joined end to end into chains of up to [`CHAIN_POINTS`] points.
fn chains(points: &[curva_kernel::Point], edges: Vec<(usize, usize)>) -> Vec<curva_kernel::Curve> {
    let mut graph = Graph::of(edges, points.len());
    // Chains start where an odd number of edges meet first, so fewer end part way.
    let odd = (0..points.len()).filter(|&v| graph.degree(v) % 2 == 1);
    let starts: Vec<usize> = odd.chain(0..points.len()).collect();
    let mut chains = Vec::new();
    for first in starts {
        while let Some(chain) = graph.walk(first) {
            let chain = chain.into_iter().map(|v| points[v]).collect();
            chains.extend(curva_kernel::Curve::polyline(chain, false));
        }
    }
    chains
}

/// A mesh's edges and, for each vertex, the edges that meet it, with those already in a chain
/// marked used.
struct Graph {
    edges: Vec<(usize, usize)>,
    /// The edges meeting vertex `v` are `around[start[v]..start[v + 1]]`.
    start: Vec<usize>,
    around: Vec<usize>,
    /// For each vertex, where in `around` its unused edges may begin.
    next: Vec<usize>,
    used: Vec<bool>,
}

impl Graph {
    fn of(edges: Vec<(usize, usize)>, count: usize) -> Self {
        let mut start = vec![0usize; count + 1];
        for &(a, b) in &edges {
            start[a + 1] += 1;
            start[b + 1] += 1;
        }
        for v in 0..count {
            start[v + 1] += start[v];
        }
        let mut filled = start.clone();
        let mut around = vec![0usize; edges.len() * 2];
        for (e, &(a, b)) in edges.iter().enumerate() {
            for v in [a, b] {
                around[filled[v]] = e;
                filled[v] += 1;
            }
        }
        Self {
            used: vec![false; edges.len()],
            next: start.clone(),
            edges,
            start,
            around,
        }
    }

    fn degree(&self, v: usize) -> usize {
        self.start[v + 1] - self.start[v]
    }

    /// An unused edge at `v`, if one is left.
    fn unused_at(&mut self, v: usize) -> Option<usize> {
        while self.next[v] < self.start[v + 1] && self.used[self.around[self.next[v]]] {
            self.next[v] += 1;
        }
        (self.next[v] < self.start[v + 1]).then(|| self.around[self.next[v]])
    }

    /// The vertices of a chain of unused edges from `first`, marking them used, until it reaches
    /// a vertex with none left or holds [`CHAIN_POINTS`]; none when `first` has none left.
    fn walk(&mut self, first: usize) -> Option<Vec<usize>> {
        self.unused_at(first)?;
        let mut chain = vec![first];
        let mut at = first;
        while chain.len() < CHAIN_POINTS {
            let Some(e) = self.unused_at(at) else {
                break;
            };
            self.used[e] = true;
            let (a, b) = self.edges[e];
            at = if a == at { b } else { a };
            chain.push(at);
        }
        Some(chain)
    }
}

/// Each edge of `mesh` once, as its two vertex numbers, an edge where the mesh is unwelded
/// counted once by where its points are, as Rhino 8 draws it: the edges of
/// [`curva_mesh::Mesh::wire_edges`] (#493), kept in the faces' order so they join into long
/// chains, and leaving out edges to vertices the mesh does not have.
pub(crate) fn unique_edges(mesh: &curva_mesh::Mesh, count: usize) -> Vec<(usize, usize)> {
    let place = places(mesh.vertices());
    let mut seen = std::collections::HashSet::new();
    let mut edges = Vec::new();
    for face in mesh.faces() {
        for (k, &a) in face.iter().enumerate() {
            let (a, b) = (a as usize, face[(k + 1) % face.len()] as usize);
            if a >= count || b >= count {
                continue;
            }
            let (a, b) = (place[a], place[b]);
            if a != b && seen.insert((a.min(b), a.max(b))) {
                edges.push((a, b));
            }
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_mesh::{Attribute, Mesh};

    fn close(a: Point, b: Point) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9)
    }

    #[test]
    fn a_quad_becomes_two_triangles_facing_up() {
        let quad = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            &[[0, 1, 2, 3]],
        )
        .unwrap();
        let (drawn, colours) = body_mesh(&quad);
        assert!(colours.is_none());
        assert_eq!(drawn.triangles.len(), 2);
        assert_eq!(drawn.triangle_faces, vec![0, 0]);
        assert!(drawn.normals.iter().all(|&n| close(n, [0.0, 0.0, 1.0])));
    }

    #[test]
    fn a_welded_fold_shades_smooth_and_given_corner_normals_stay_hard() {
        // Two triangles meeting at a right angle along the edge from vertex 0 to vertex 1.
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let faces = [[0, 1, 2], [1, 0, 3]];
        let (welded, _) = body_mesh(&Mesh::new(points.clone(), &faces).unwrap());
        // On the shared edge both faces' corners carry the same, averaged normal.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let on_edge: Vec<Point> = welded
            .positions
            .iter()
            .zip(&welded.normals)
            .filter(|(p, _)| p[1] == 0.0 && p[2] == 0.0)
            .map(|(_, &n)| n)
            .collect();
        assert_eq!(on_edge.len(), 4);
        assert!(on_edge.iter().all(|&n| close(n, [0.0, half, half])));

        let up = [0.0, 0.0, 1.0];
        let side = [0.0, 1.0, 0.0];
        let hard = Mesh::new(points.clone(), &faces)
            .unwrap()
            .with_normals(Attribute::PerCorner(vec![up, up, up, side, side, side]))
            .unwrap();
        let (drawn, _) = body_mesh(&hard);
        assert!(drawn.normals[..3].iter().all(|&n| close(n, up)));
        assert!(drawn.normals[3..].iter().all(|&n| close(n, side)));
        // Shared, the welded fold draws from its 4 vertices; with hard corners, each of the 6
        // corners differs from the other corners of its vertex, so each keeps its own.
        let (welded, _) = shared_body_mesh(&Mesh::new(points, &faces).unwrap());
        assert_eq!(welded.positions.len(), 4);
        assert_eq!(shared_body_mesh(&hard).0.positions.len(), 6);
    }

    /// Shared, a welded mesh draws from its own vertices, each corner where it was and with the
    /// same normal as with a position for each corner.
    #[test]
    fn a_welded_mesh_draws_from_its_own_vertices() {
        let frame = curva_mesh::Frame::world();
        let ring = Mesh::mesh_torus(&frame, 10.0, 3.0, (20, 40));
        let (apart, _) = body_mesh(&ring);
        let (shared, _) = shared_body_mesh(&ring);
        assert_eq!(apart.positions.len(), 3 * apart.triangles.len());
        assert_eq!(shared.positions.len(), ring.vertices().len());
        assert_eq!(shared.triangle_faces, apart.triangle_faces);
        assert_eq!(shared.triangles.len(), apart.triangles.len());
        for (one, other) in shared.triangles.iter().zip(&apart.triangles) {
            for k in 0..3 {
                let (s, a) = (one[k] as usize, other[k] as usize);
                assert_eq!(shared.positions[s], apart.positions[a]);
                assert_eq!(shared.normals[s], apart.normals[a]);
            }
        }
    }

    /// Corners of one vertex coloured differently keep a position each, and corners coloured
    /// alike share one.
    #[test]
    fn corners_coloured_differently_keep_their_own_positions() {
        let (red, blue) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ];
        // Vertex 1 is red in the first triangle and blue in the second; vertex 2 red in both.
        let mesh = Mesh::new(points, &[[0, 1, 2], [2, 1, 3]])
            .unwrap()
            .with_colours(Attribute::PerCorner(vec![red, red, red, red, blue, red]))
            .unwrap();
        let (shared, colours) = shared_body_mesh(&mesh);
        let colours = colours.expect("the corners' colours");
        assert_eq!(shared.positions.len(), 5);
        assert_eq!(colours.len(), 5);
        let at = |t: usize, k: usize| colours[shared.triangles[t][k] as usize];
        assert_eq!((at(0, 1), at(1, 1)), (red, blue));
        assert_eq!(
            shared.triangles[0][2], shared.triangles[1][0],
            "vertex 2 shared"
        );
    }

    /// A mesh with vertex colours shows them instead of its layer's colour, in pictures and in
    /// the window's shared shape alike, and the selection colour when selected (#267).
    #[test]
    fn a_mesh_shows_its_vertex_colours() {
        use crate::{Outlines, SceneParts, face_vertices};
        let (red, blue) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let mesh = Mesh::new(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            &[[0, 1, 2]],
        )
        .unwrap()
        .with_colours(Attribute::PerVertex(vec![red, blue, red]))
        .unwrap();
        let mut doc = curva_document::Document::default();
        let id = doc.add_shape(curva_document::Shape::Mesh(mesh));
        let outlines = Outlines::of(doc.state());
        let shown: Vec<[f32; 3]> = face_vertices(&outlines, &[])
            .iter()
            .map(|corner| corner.colour)
            .collect();
        assert_eq!(shown, vec![red, blue, red]);
        let shared = SceneParts::shared(&outlines);
        assert_eq!(shared.shapes[0].colour, [1.0; 3]);
        assert_eq!(
            shared.shapes[0].colours.as_deref(),
            Some(&vec![red, blue, red])
        );
        let chosen = face_vertices(&outlines, &[id]);
        assert!(
            chosen
                .iter()
                .all(|corner| corner.colour == crate::SELECTED_COLOUR)
        );
    }

    /// A closed mesh in the model shades, is picked by a click inside it as a solid, and draws
    /// its wires only in wireframe (#267).
    #[test]
    fn a_mesh_in_the_model_shades_picks_and_draws_wires_in_wireframe() {
        use crate::{Outlines, SceneParts, StandardView, object_lines, shaded_object_lines};
        const SIZE: [f64; 2] = [800.0, 600.0];
        let box_mesh = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [400.0, 0.0, 0.0],
                [400.0, 400.0, 0.0],
                [0.0, 400.0, 0.0],
                [0.0, 0.0, 40.0],
                [400.0, 0.0, 40.0],
                [400.0, 400.0, 40.0],
                [0.0, 400.0, 40.0],
            ],
            &[
                [0, 3, 2, 1],
                [4, 5, 6, 7],
                [0, 1, 5, 4],
                [1, 2, 6, 5],
                [2, 3, 7, 6],
                [3, 0, 4, 7],
            ],
        )
        .unwrap();
        let mut doc = curva_document::Document::default();
        let id = doc.add_shape(curva_document::Shape::Mesh(box_mesh));
        let outlines = Outlines::of(doc.state());
        let camera = StandardView::Top.camera();
        let at = camera.project([200.0, 200.0, 0.0], SIZE).unwrap();
        assert_eq!(outlines.pick(&camera, at, SIZE, 6.0), Some(id));
        // Its twelve wires join into a few chains, each picked as part of the solid.
        assert!(
            (1..12).contains(&outlines.kinds.len())
                && outlines
                    .kinds
                    .iter()
                    .all(|kind| *kind == crate::PickKind::Solid)
        );
        // Twelve wires in every view, as Rhino 8 draws a mesh's wires in Wireframe, Shaded and
        // Ghosted, and in the mesh's own colour where faces show, not dark as a body's edges
        // are (#472).
        let (shaded, wireframe) = (
            shaded_object_lines(&outlines, &[]),
            object_lines(&outlines, &[]),
        );
        assert_eq!((shaded.len(), wireframe.len()), (24, 24));
        assert!(shaded.iter().all(|v| v.colour == wireframe[0].colour));
        // Twelve triangles: for pictures written out, and for the window one shared shape.
        assert_eq!(SceneParts::of(&outlines).faces.len(), 36);
        assert_eq!(SceneParts::shared(&outlines).shapes.len(), 1);
    }

    /// A grid's edges join into chains that hold every edge once, none longer than the cap,
    /// and far fewer chains than edges.
    #[test]
    fn a_meshs_edges_join_into_chains_holding_each_once() {
        const SIDE: usize = 40;
        let mut points = Vec::new();
        for j in 0..=SIDE {
            for i in 0..=SIDE {
                points.push([i as f64, j as f64, 0.0]);
            }
        }
        let mut faces = Vec::new();
        let row = (SIDE + 1) as u32;
        for j in 0..SIDE {
            for i in 0..SIDE {
                let a = j as u32 * row + i as u32;
                faces.push([a, a + 1, a + row + 1]);
                faces.push([a, a + row + 1, a + row]);
            }
        }
        let mesh = Mesh::new(points, &faces).unwrap();
        let chains = wires(&mesh);
        let key = |p: Point, q: Point| {
            let (p, q) = ([p[0] as i64, p[1] as i64], [q[0] as i64, q[1] as i64]);
            if p < q { (p, q) } else { (q, p) }
        };
        let mut drawn = Vec::new();
        for chain in &chains {
            let curva_kernel::Curve::Polyline { points, closed } = chain else {
                panic!("a chain is a polyline");
            };
            assert!(!closed && points.len() >= 2 && points.len() <= CHAIN_POINTS);
            drawn.extend(points.windows(2).map(|pair| key(pair[0], pair[1])));
        }
        let mut expected: Vec<_> = unique_edges(&mesh, mesh.vertices().len())
            .into_iter()
            .map(|(a, b)| key(mesh.vertices()[a], mesh.vertices()[b]))
            .collect();
        // Each edge of the grid: across, up and diagonal.
        assert_eq!(expected.len(), 3 * SIDE * SIDE + 2 * SIDE);
        drawn.sort_unstable();
        expected.sort_unstable();
        assert_eq!(drawn, expected);
        assert!(chains.len() * 20 < expected.len());
    }

    /// A box whose six sides each keep their own four points draws twelve wires, each edge once,
    /// as Rhino 8 draws an unwelded box (#472).
    #[test]
    fn an_unwelded_box_draws_each_edge_once() {
        let corner = |i: usize| [(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64];
        let sides = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let mut points = Vec::new();
        let mut faces = Vec::new();
        for side in sides {
            let first = points.len() as u32;
            points.extend(side.iter().map(|&i| corner(i)));
            faces.push([first, first + 1, first + 2, first + 3]);
        }
        let mesh = Mesh::new(points, &faces).unwrap();
        let drawn: usize = wires(&mesh)
            .iter()
            .map(|chain| match chain {
                curva_kernel::Curve::Polyline { points, .. } => points.len() - 1,
                _ => panic!("a chain is a polyline"),
            })
            .sum();
        assert_eq!(drawn, 12);
        // The same edges the mesh stream's `wire_edges` gives, only in the faces' order.
        let mut edges: Vec<[u32; 2]> = unique_edges(&mesh, mesh.vertices().len())
            .into_iter()
            .map(|(a, b)| [a.min(b) as u32, a.max(b) as u32])
            .collect();
        edges.sort_unstable();
        assert_eq!(edges, mesh.wire_edges());
    }

    /// A mesh's outline from its borders as worked out for drawing, which are the mesh stream's
    /// own outline edges.
    fn outline_of(mesh: &Mesh) -> Vec<curva_kernel::Curve> {
        let mut borders = crate::turns::mesh_turns_and_borders(mesh).1;
        borders.sort_unstable();
        assert_eq!(borders, mesh.outline_edges());
        outline(mesh, &borders)
    }

    /// How many edges `chains` hold.
    fn segments(chains: &[curva_kernel::Curve]) -> usize {
        chains
            .iter()
            .map(|chain| match chain {
                curva_kernel::Curve::Polyline { points, .. } => points.len() - 1,
                _ => panic!("a chain is a polyline"),
            })
            .sum()
    }

    /// Rhino 8's outline of a mesh: a MeshBox's twelve unwelded edges, each once though both
    /// its sides list it; a welded box none; an open quad its four sides (#663).
    #[test]
    fn a_mesh_outline_is_its_open_borders_and_unwelded_edges() {
        let frame = curva_mesh::Frame::world();
        let unwelded = Mesh::mesh_box(&frame, [10.0; 3], [4; 3]);
        assert_eq!(segments(&outline_of(&unwelded)), 12 * 4);
        let corner = |i: usize| [(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64];
        let welded = Mesh::new(
            (0..8).map(corner).collect(),
            &[
                [0, 2, 3, 1],
                [4, 5, 7, 6],
                [0, 1, 5, 4],
                [2, 6, 7, 3],
                [0, 4, 6, 2],
                [1, 3, 7, 5],
            ],
        )
        .unwrap();
        assert!(outline_of(&welded).is_empty());
        let quad = Mesh::new((0..4).map(corner).collect(), &[[0, 1, 3, 2]]).unwrap();
        assert_eq!(segments(&outline_of(&quad)), 4);
    }

    /// #407: a preview draws each edge of the mesh once, and on a sphere every edge lies outside it,
    /// even at its middle, where the mesh itself cuts inside.
    #[test]
    fn a_previews_edges_lie_outside_the_surface_they_came_from() {
        let sphere = curva_kernel::Body::sphere([0.0; 3], 10.0).unwrap();
        let settings = curva_mesh::MeshSettings::default();
        let mesh = Mesh::from_body_with(&sphere, &settings).unwrap();
        let strays = settings.tolerances(20.0 * 3f64.sqrt()).0;
        let away = |p: [f64; 3]| p.iter().map(|c| c * c).sum::<f64>().sqrt();
        let middle = |a: [f64; 3], b: [f64; 3]| away([0, 1, 2].map(|k| (a[k] + b[k]) / 2.0));
        let points = mesh.vertices();
        let inside = unique_edges(&mesh, points.len());
        assert!(
            inside
                .iter()
                .any(|&(a, b)| middle(points[a], points[b]) < 9.999)
        );
        let lines = mesh_preview_lines(&mesh, strays, [0.0; 3]);
        assert!(lines.len() > 100);
        for [a, b] in lines.as_chunks::<2>().0 {
            let (a, b) = (a.position.map(f64::from), b.position.map(f64::from));
            assert!(middle(a, b) > 9.999, "{}", middle(a, b));
        }
        // A box has twelve edges and a diagonal on none of its quads.
        let frame = curva_mesh::Frame::world();
        let cube = Mesh::mesh_box(&frame, [10.0; 3], [1; 3]);
        assert_eq!(mesh_preview_lines(&cube, 0.0, [0.0; 3]).len(), 24);
    }
}
