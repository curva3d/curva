//! Rhino 8's SplitMeshEdge, as measured on 5 December 2026 (#847): points picked on a mesh edge
//! split it, and the faces along it become triangles.
//!
//! - **Points:** each new point lies on the edge where it was picked. They are sorted along the
//!   edge from its first end (the lower-numbered place) and numbered after the mesh's points in
//!   that order. Each takes its place, normal (made unit length again), texture coordinate and
//!   colour from the two ends in proportion, from each end's first point where it has copies.
//! - **Faces** not on the edge keep their order; those on it go, and their triangles come after
//!   them, face by face. A quad's far triangle joins its two other corners to the point nearest
//!   the middle of the edge (the first of two as near). Then each piece of the edge, from the
//!   first end, makes a triangle: with the corner beside the first end up to that point, and with
//!   the corner beside the second end after it. A triangle's pieces all go to its third corner.
//!   Every new triangle keeps its face's turning.
//! - **Copies:** a face with a corner that has copies (another point at its place, as on an
//!   unwelded mesh) gives each of its triangles points of its own: copies of the face's corners
//!   and of the new points, made after the new points. Points no face uses then go and the rest
//!   close up, so a split can renumber an unwelded mesh's points.
//!
//! Where Curva differs: Rhino snaps picks near an end to the end. An end point alone gives faces
//! with no area there, and with other points nothing changes. Curva leaves points at an end, or
//! beyond it, out. On Rhino's unwelded box, whose faces on the edge both have copies, Rhino kept
//! only one of two points; Curva keeps every point. Rhino keeps colours as bytes and drops the
//! fraction of the mix; Curva keeps it. A face of more than four corners, which Rhino's meshes do
//! not have, takes the points as corners of its own.

use crate::check::{EdgeUse, Topology};
use crate::mesh::index;
use crate::{Attribute, Mesh, Point};

/// Why an edge cannot be split (see [`Mesh::with_edge_split`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitRefusal {
    /// No edge joins the two points.
    NotAnEdge,
    /// No point lies inside the edge.
    NoPoint,
}

/// How close to an end, as a share of the edge, a point counts as at it; points closer together
/// than this count once.
const AT_END: f64 = 1e-9;

/// Where a point or corner of the new mesh takes its data from.
#[derive(Clone, Copy, Debug)]
enum Source<T> {
    /// An old point's, or corner's.
    Old(T),
    /// Two old points' or corners' in proportion, `t` of the way from the first.
    Mix(T, T, f64),
}

/// A corner of a new triangle: an old corner of its face, or one of the new points.
#[derive(Clone, Copy, Debug)]
enum Corner {
    Old(usize),
    New(usize),
}

/// A face along the edge: its corners at the edge's first and second ends and beside them (the
/// same corner for a triangle), whether it runs from the first end to the second, and its
/// corners in order.
struct Along {
    first: usize,
    second: usize,
    beside_first: usize,
    beside_second: usize,
    forward: bool,
    corners: std::ops::Range<usize>,
    start: usize,
}

/// The new mesh as it is put together: its points with where their data comes from, and its
/// faces with where each corner's data comes from.
#[derive(Default)]
struct Parts {
    points: Vec<Point>,
    point_data: Vec<Source<u32>>,
    faces: Vec<Vec<u32>>,
    corner_data: Vec<Source<usize>>,
}

impl Mesh {
    /// The edge between points `a` and `b` split at each of `at`, given as shares of the way from
    /// `a` to `b`, as Rhino's SplitMeshEdge splits it (see the module notes), with each old
    /// point's new number, `None` for a point no face uses after.
    ///
    /// # Errors
    /// When `a` and `b` are not the ends of an edge, or no point lies inside it.
    // CUSTOM MESH OPERATION: split-mesh-edge
    pub fn with_edge_split(
        &self,
        a: u32,
        b: u32,
        at: &[f64],
    ) -> Result<(Self, Vec<Option<u32>>), SplitRefusal> {
        let topology = Topology::of(self);
        let place = &topology.place;
        let (Some(&pa), Some(&pb)) = (place.get(a as usize), place.get(b as usize)) else {
            return Err(SplitRefusal::NotAnEdge);
        };
        let (first, second) = (pa.min(pb), pa.max(pb));
        let uses = topology
            .edges
            .get(&(first, second))
            .filter(|_| pa != pb)
            .ok_or(SplitRefusal::NotAnEdge)?;
        let mut shares: Vec<f64> = at
            .iter()
            .map(|&t| if pa == first { t } else { 1.0 - t })
            .filter(|t| *t > AT_END && *t < 1.0 - AT_END)
            .collect();
        shares.sort_by(f64::total_cmp);
        shares.dedup_by(|later, earlier| *later - *earlier < AT_END);
        let middle = (0..shares.len())
            .min_by(|&x, &y| (shares[x] - 0.5).abs().total_cmp(&(shares[y] - 0.5).abs()))
            .ok_or(SplitRefusal::NoPoint)?;
        let mut copies = vec![0_u32; place.len()];
        for &p in place {
            copies[p as usize] += 1;
        }
        let mut parts = self.parts_kept(uses, first, second, &shares);
        let mut done: Vec<usize> = Vec::with_capacity(uses.len());
        for u in uses {
            if done.contains(&u.face) {
                continue;
            }
            done.push(u.face);
            let face = self.along(u);
            let copied = self
                .face(u.face)
                .iter()
                .any(|&v| copies[place[v as usize] as usize] > 1);
            if face.corners.len() > 4 {
                self.push_widened(&mut parts, &face, &shares);
            } else {
                self.push_triangles(&mut parts, &face, (&shares, middle), copied);
            }
        }
        Ok(parts.assembled(self))
    }

    /// The parts of the split mesh before the faces along the edge are added: every old point,
    /// then the new points, and every face not on the edge.
    fn parts_kept(&self, uses: &[EdgeUse], first: u32, second: u32, shares: &[f64]) -> Parts {
        let mut parts = Parts {
            points: self.vertices().to_vec(),
            point_data: (0..self.vertex_count())
                .map(|v| Source::Old(index(v)))
                .collect(),
            ..Parts::default()
        };
        let (from, to) = (
            self.vertices()[first as usize],
            self.vertices()[second as usize],
        );
        for &t in shares {
            parts
                .points
                .push(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t));
            parts.point_data.push(Source::Mix(first, second, t));
        }
        for f in 0..self.face_count() {
            if uses.iter().any(|u| u.face == f) {
                continue;
            }
            let corners = self.face_range(f);
            parts.faces.push(self.corners()[corners.clone()].to_vec());
            parts.corner_data.extend(corners.map(Source::Old));
        }
        parts
    }

    /// The face that uses the edge as `u` says, seen from the edge.
    fn along(&self, u: &EdgeUse) -> Along {
        let corners = self.face_range(u.face);
        let n = corners.len();
        let c = |k: usize| corners.start + (u.corner + k) % n;
        // The edge runs from c(0) to c(1); c(2) is beside c(1) and the last corner beside c(0).
        let (first, second) = if u.forward {
            (c(0), c(1))
        } else {
            (c(1), c(0))
        };
        let (beside_first, beside_second) = if u.forward {
            (c(n - 1), c(2))
        } else {
            (c(2), c(n - 1))
        };
        Along {
            first,
            second,
            beside_first,
            beside_second,
            forward: u.forward,
            corners,
            start: u.corner,
        }
    }

    /// Adds the triangles a triangle or quad along the edge becomes, with points of their own
    /// when the face has a corner with copies.
    fn push_triangles(
        &self,
        parts: &mut Parts,
        face: &Along,
        (shares, middle): (&[f64], usize),
        copied: bool,
    ) {
        let points = self.vertex_count();
        for made in triangles(face, shares.len(), middle) {
            // Made as (apex, start, end); a face running the other way turns each round.
            let order = if face.forward { [0, 1, 2] } else { [0, 2, 1] };
            let own: Vec<u32> = if copied {
                // Points of its own, made in the order (apex, start, end), as Rhino makes them.
                made.iter()
                    .map(|&corner| {
                        let (point, data) = match corner {
                            Corner::Old(c) => {
                                let v = self.corners()[c];
                                (self.vertices()[v as usize], Source::Old(v))
                            }
                            Corner::New(q) => {
                                (parts.points[points + q], parts.point_data[points + q])
                            }
                        };
                        parts.points.push(point);
                        parts.point_data.push(data);
                        index(parts.points.len() - 1)
                    })
                    .collect()
            } else {
                made.iter()
                    .map(|&corner| match corner {
                        Corner::Old(c) => self.corners()[c],
                        Corner::New(q) => index(points + q),
                    })
                    .collect()
            };
            parts.faces.push(order.iter().map(|&k| own[k]).collect());
            parts
                .corner_data
                .extend(order.iter().map(|&k| match made[k] {
                    Corner::Old(c) => Source::Old(c),
                    Corner::New(q) => Source::Mix(face.first, face.second, shares[q]),
                }));
        }
    }

    /// Adds a face of more than four corners along the edge with the new points as corners of
    /// its own, between the edge's ends (Curva's own: Rhino's meshes have no such faces).
    fn push_widened(&self, parts: &mut Parts, face: &Along, shares: &[f64]) {
        let points = self.vertex_count();
        let count = shares.len();
        let n = face.corners.len();
        let mut corners = Vec::with_capacity(n + count);
        let mut data = Vec::with_capacity(n + count);
        for k in 0..n {
            let c = face.corners.start + k;
            corners.push(self.corners()[c]);
            data.push(Source::Old(c));
            if k == face.start {
                // The edge runs from this corner to the next.
                let between: Vec<usize> = if face.forward {
                    (0..count).collect()
                } else {
                    (0..count).rev().collect()
                };
                for q in between {
                    corners.push(index(points + q));
                    data.push(Source::Mix(face.first, face.second, shares[q]));
                }
            }
        }
        parts.faces.push(corners);
        parts.corner_data.extend(data);
    }
}

/// The triangles a face along the edge becomes, each as (apex, start, end) from the edge's first
/// end towards its second, a quad's far triangle first, as (beside first, middle point, beside
/// second).
fn triangles(face: &Along, count: usize, middle: usize) -> Vec<[Corner; 3]> {
    let on_edge = |p: usize| match p {
        0 => Corner::Old(face.first),
        p if p == count + 1 => Corner::Old(face.second),
        p => Corner::New(p - 1),
    };
    let quad = face.beside_first != face.beside_second;
    let mut made = Vec::with_capacity(count + 2);
    if quad {
        made.push([
            Corner::Old(face.beside_first),
            Corner::New(middle),
            Corner::Old(face.beside_second),
        ]);
    }
    for p in 0..=count {
        let apex = if p <= middle || !quad {
            face.beside_first
        } else {
            face.beside_second
        };
        made.push([Corner::Old(apex), on_edge(p), on_edge(p + 1)]);
    }
    made
}

impl Parts {
    /// The mesh these parts make, with the points no face uses left out, and each of `old`'s
    /// points' new number.
    fn assembled(self, old: &Mesh) -> (Mesh, Vec<Option<u32>>) {
        let mut number = vec![None; self.points.len()];
        let mut kept = Vec::with_capacity(self.points.len());
        for face in &self.faces {
            for &v in face {
                number[v as usize] = Some(0);
            }
        }
        for (v, n) in number.iter_mut().enumerate() {
            if n.is_some() {
                *n = Some(index(kept.len()));
                kept.push(v);
            }
        }
        let faces: Vec<Vec<u32>> = self
            .faces
            .iter()
            .map(|face| face.iter().filter_map(|&v| number[v as usize]).collect())
            .collect();
        let point_data: Vec<Source<u32>> = kept.iter().map(|&v| self.point_data[v]).collect();
        let normals = carried(old.normals(), &point_data, &self.corner_data, |a, b, t| {
            let n: Point = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
            curva_kernel::unit(n).unwrap_or(n)
        });
        let texture = carried(old.texture(), &point_data, &self.corner_data, |a, b, t| {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
        });
        let colours = carried(old.colours(), &point_data, &self.corner_data, |a, b, t| {
            #[allow(clippy::cast_possible_truncation)] // colours are stored as f32
            let t = t as f32;
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
        });
        let points = kept.iter().map(|&v| self.points[v]).collect();
        // Every face has three or more different points, all of them kept, and the data one
        // value for each point or corner, so nothing here can be refused.
        let mesh = Mesh::new(points, &faces)
            .and_then(|m| m.with_normals(normals))
            .and_then(|m| m.with_texture(texture))
            .and_then(|m| m.with_colours(colours))
            .unwrap_or_default();
        number.truncate(old.vertex_count());
        (mesh, number)
    }
}

/// One kind of the old mesh's data for the new mesh's points or corners.
fn carried<T: Copy>(
    data: &Attribute<T>,
    points: &[Source<u32>],
    corners: &[Source<usize>],
    mix: impl Fn(T, T, f64) -> T,
) -> Attribute<T> {
    match data {
        Attribute::None => Attribute::None,
        Attribute::PerVertex(values) => Attribute::PerVertex(
            points
                .iter()
                .map(|s| match *s {
                    Source::Old(v) => values[v as usize],
                    Source::Mix(a, b, t) => mix(values[a as usize], values[b as usize], t),
                })
                .collect(),
        ),
        Attribute::PerCorner(values) => Attribute::PerCorner(
            corners
                .iter()
                .map(|s| match *s {
                    Source::Old(c) => values[c],
                    Source::Mix(a, b, t) => mix(values[a], values[b], t),
                })
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::SplitRefusal;
    use crate::{Attribute, Mesh, Point};

    /// The 3 × 3 grid measured in Rhino 8, its points nudged off a square grid.
    #[allow(clippy::approx_constant)] // 3.14 is a measured point, not π
    const GRID: [Point; 16] = [
        [0.0, 0.0, 0.0],
        [1.21, 0.05, 0.0],
        [2.14, 0.1, 0.0],
        [3.07, 0.0, 0.0],
        [0.07, 1.05, 0.0],
        [1.0, 1.1, 0.0],
        [2.21, 1.0, 0.0],
        [3.14, 1.05, 0.0],
        [0.14, 2.1, 0.0],
        [1.07, 2.0, 0.0],
        [2.0, 2.05, 0.0],
        [3.21, 2.1, 0.0],
        [0.21, 3.0, 0.0],
        [1.14, 3.05, 0.0],
        [2.07, 3.1, 0.0],
        [3.0, 3.0, 0.0],
    ];

    /// The grid's nine quads.
    fn quads() -> Vec<Vec<u32>> {
        [0, 1, 2, 4, 5, 6, 8, 9, 10]
            .iter()
            .map(|&a| vec![a, a + 1, a + 5, a + 4])
            .collect()
    }

    fn faces(mesh: &Mesh) -> Vec<Vec<u32>> {
        mesh.faces().map(<[u32]>::to_vec).collect()
    }

    fn near(a: Point, b: Point, within: f64) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < within)
    }

    /// The new points after the mesh's first `count`, as Rhino printed them (to four places).
    fn assert_new_points(mesh: &Mesh, count: usize, measured: &[[f64; 2]]) {
        let made = &mesh.vertices()[count..];
        assert_eq!(made.len(), measured.len());
        for (p, m) in made.iter().zip(measured) {
            assert!(near(*p, [m[0], m[1], p[2]], 1e-4), "{p:?} is not {m:?}");
        }
    }

    #[test]
    fn points_split_an_inner_edge_as_in_rhino() {
        // Measured in Rhino 8 on edge 5-6: where the points are from 5, the new points, and the
        // triangles after the seven faces off the edge, which keep their order.
        let kept: [&[u32]; 7] = [
            &[0, 1, 5, 4],
            &[2, 3, 7, 6],
            &[4, 5, 9, 8],
            &[6, 7, 11, 10],
            &[8, 9, 13, 12],
            &[9, 10, 14, 13],
            &[10, 11, 15, 14],
        ];
        type Case = (&'static [f64], &'static [[f64; 2]], &'static [[u32; 3]]);
        let measured: [Case; 6] = [
            // One point is Rhino's SplitEdge: each quad becomes three triangles.
            (
                &[0.251_488],
                &[[1.3043, 1.0749]],
                &[
                    [1, 2, 16],
                    [1, 16, 5],
                    [2, 6, 16],
                    [9, 16, 10],
                    [9, 5, 16],
                    [10, 16, 6],
                ],
            ),
            // The far triangles go to the point nearer the middle, the rest to the corners
            // beside the ends.
            (
                &[0.251_488, 0.749_917],
                &[[1.3043, 1.0749], [1.9074, 1.0250]],
                &[
                    [1, 2, 16],
                    [1, 16, 5],
                    [2, 17, 16],
                    [2, 6, 17],
                    [9, 16, 10],
                    [9, 5, 16],
                    [10, 16, 17],
                    [10, 17, 6],
                ],
            ),
            (
                &[0.251_488, 0.498_264, 0.749_917],
                &[[1.3043, 1.0749], [1.6029, 1.0502], [1.9074, 1.0250]],
                &[
                    [1, 2, 17],
                    [1, 16, 5],
                    [1, 17, 16],
                    [2, 18, 17],
                    [2, 6, 18],
                    [9, 17, 10],
                    [9, 5, 16],
                    [9, 16, 17],
                    [10, 17, 18],
                    [10, 18, 6],
                ],
            ),
            (
                &[0.202_066, 0.399_752, 0.602_066, 0.799_421],
                &[
                    [1.2445, 1.0798],
                    [1.4837, 1.0600],
                    [1.7285, 1.0398],
                    [1.9673, 1.0201],
                ],
                &[
                    [1, 2, 17],
                    [1, 16, 5],
                    [1, 17, 16],
                    [2, 18, 17],
                    [2, 19, 18],
                    [2, 6, 19],
                    [9, 17, 10],
                    [9, 5, 16],
                    [9, 16, 17],
                    [10, 17, 18],
                    [10, 18, 19],
                    [10, 19, 6],
                ],
            ),
            // All three on the first half: the far triangles go to the last of them.
            (
                &[0.098_678, 0.202_066, 0.300_909],
                &[[1.1194, 1.0901], [1.2445, 1.0798], [1.3641, 1.0699]],
                &[
                    [1, 2, 18],
                    [1, 16, 5],
                    [1, 17, 16],
                    [1, 18, 17],
                    [2, 6, 18],
                    [9, 18, 10],
                    [9, 5, 16],
                    [9, 16, 17],
                    [9, 17, 18],
                    [10, 18, 6],
                ],
            ),
            // 55% is nearer the middle than 40%, though after it.
            (
                &[0.399_752, 0.547_686],
                &[[1.4837, 1.0600], [1.6627, 1.0452]],
                &[
                    [1, 2, 17],
                    [1, 16, 5],
                    [1, 17, 16],
                    [2, 6, 17],
                    [9, 17, 10],
                    [9, 5, 16],
                    [9, 16, 17],
                    [10, 17, 6],
                ],
            ),
        ];
        let grid = Mesh::new(GRID.to_vec(), &quads()).unwrap();
        for (shares, points, triangles) in measured {
            let mut after: Vec<Vec<u32>> = kept.iter().map(|f| f.to_vec()).collect();
            after.extend(triangles.iter().map(|t| t.to_vec()));
            let (split, number) = grid.with_edge_split(5, 6, shares).unwrap();
            assert_eq!(faces(&split), after, "{shares:?}");
            assert_new_points(&split, 16, points);
            assert_eq!(number, (0..16).map(Some).collect::<Vec<_>>());
            // Curva's own check: the points in another order, or from the other end, change
            // nothing, as Rhino sorts them.
            let back: Vec<f64> = shares.iter().rev().map(|t| 1.0 - t).collect();
            let (again, _) = grid.with_edge_split(6, 5, &back).unwrap();
            assert_eq!(faces(&again), after, "{shares:?} from 6");
        }
    }

    #[test]
    fn a_triangles_pieces_all_go_to_its_third_corner_as_in_rhino() {
        let triangles: Vec<Vec<u32>> = quads()
            .iter()
            .flat_map(|q| [vec![q[0], q[1], q[2]], vec![q[0], q[2], q[3]]])
            .collect();
        let grid = Mesh::new(GRID.to_vec(), &triangles).unwrap();
        let (split, _) = grid
            .with_edge_split(5, 6, &[0.251_488, 0.498_264, 0.749_917])
            .unwrap();
        // As Rhino 8 splits it: the two triangles on the edge go, and their pieces come last.
        let mut after: Vec<Vec<u32>> = triangles
            .iter()
            .filter(|t| *t != &[1, 6, 5] && *t != &[5, 6, 10])
            .cloned()
            .collect();
        after.extend(
            [
                [1, 16, 5],
                [1, 17, 16],
                [1, 18, 17],
                [1, 6, 18],
                [10, 5, 16],
                [10, 16, 17],
                [10, 17, 18],
                [10, 18, 6],
            ]
            .map(|t| t.to_vec()),
        );
        assert_eq!(faces(&split), after);
    }

    #[test]
    fn a_border_edge_and_an_upright_one_split_as_in_rhino() {
        let grid = Mesh::new(GRID.to_vec(), &quads()).unwrap();
        // Edge 1-2 on the border: 75% is the nearer the middle, by a hair, so it takes the far
        // triangle.
        let (split, _) = grid.with_edge_split(1, 2, &[0.248_925, 0.750_215]).unwrap();
        let after: [&[u32]; 12] = [
            &[0, 1, 5, 4],
            &[2, 3, 7, 6],
            &[4, 5, 9, 8],
            &[5, 6, 10, 9],
            &[6, 7, 11, 10],
            &[8, 9, 13, 12],
            &[9, 10, 14, 13],
            &[10, 11, 15, 14],
            &[5, 17, 6],
            &[5, 1, 16],
            &[5, 16, 17],
            &[6, 17, 2],
        ];
        assert_eq!(faces(&split), after);
        assert_new_points(&split, 16, &[[1.4415, 0.0624], [1.9077, 0.0875]]);
        // Edge 5-9, picked from 9: the points still count from 5, the lower-numbered end.
        let (split, _) = grid.with_edge_split(9, 5, &[0.251, 0.748_889]).unwrap();
        let after: [&[u32]; 15] = [
            &[0, 1, 5, 4],
            &[1, 2, 6, 5],
            &[2, 3, 7, 6],
            &[6, 7, 11, 10],
            &[8, 9, 13, 12],
            &[9, 10, 14, 13],
            &[10, 11, 15, 14],
            &[4, 16, 8],
            &[4, 5, 16],
            &[8, 16, 17],
            &[8, 17, 9],
            &[6, 10, 16],
            &[6, 16, 5],
            &[10, 17, 16],
            &[10, 9, 17],
        ];
        assert_eq!(faces(&split), after);
        assert_new_points(&split, 16, &[[1.0176, 1.3260], [1.0524, 1.7741]]);
    }

    #[test]
    fn new_points_take_the_ends_normals_in_proportion_as_in_rhino() {
        let points: Vec<Point> = GRID
            .iter()
            .map(|p| [p[0], p[1], 0.3 * p[0] * p[1] - 0.2 * p[0] * p[0]])
            .collect();
        // Rhino 8's normals for this mesh, as it printed them.
        let normals: Vec<Point> = vec![
            [0.0847, -0.1925, 0.9776],
            [0.2426, -0.2904, 0.9256],
            [0.4872, -0.4507, 0.7480],
            [0.5718, -0.5135, 0.6398],
            [-0.0737, -0.1755, 0.9817],
            [0.1063, -0.3042, 0.9467],
            [0.3914, -0.4823, 0.7837],
            [0.4933, -0.5363, 0.6848],
            [-0.3397, -0.1671, 0.9256],
            [-0.1640, -0.3121, 0.9358],
            [0.1706, -0.5206, 0.8366],
            [0.3141, -0.5828, 0.7495],
            [-0.4446, -0.1779, 0.8779],
            [-0.2898, -0.3067, 0.9066],
            [0.0465, -0.5247, 0.8500],
            [0.2141, -0.6048, 0.7671],
        ];
        let curved = Mesh::new(points, &quads())
            .unwrap()
            .with_normals(Attribute::PerVertex(normals.clone()))
            .unwrap();
        let (split, _) = curved
            .with_edge_split(5, 6, &[0.251_488, 0.749_917])
            .unwrap();
        let Attribute::PerVertex(after) = split.normals() else {
            panic!("normals for each point")
        };
        assert_eq!(after[..16], normals[..]);
        assert!(
            near(after[16], [0.1804, -0.3537, 0.9178], 3e-4),
            "{:?}",
            after[16]
        );
        assert!(
            near(after[17], [0.3244, -0.4436, 0.8354], 3e-4),
            "{:?}",
            after[17]
        );
        assert!(near(split.vertices()[16], [1.3043, 1.0749, 0.0184], 1e-4));
        assert!(near(split.vertices()[17], [1.9074, 1.0250, -0.2028], 1e-4));
    }

    #[test]
    fn new_points_take_the_ends_colours_in_proportion_as_in_rhino() {
        // Measured in Rhino 8: with point 5 red and point 6 blue, points at 25% and 75% came out
        // (190, 0, 64) and (63, 0, 191). Rhino keeps colours as bytes and drops the fraction;
        // Curva keeps it.
        let mut colours = vec![[128.0 / 255.0; 3]; 16];
        colours[5] = [1.0, 0.0, 0.0];
        colours[6] = [0.0, 0.0, 1.0];
        colours[9] = [0.0, 1.0, 0.0];
        colours[10] = [1.0, 1.0, 0.0];
        let grid = Mesh::new(GRID.to_vec(), &quads())
            .unwrap()
            .with_colours(Attribute::PerVertex(colours))
            .unwrap();
        let (split, _) = grid.with_edge_split(5, 6, &[0.251_488, 0.749_917]).unwrap();
        let Attribute::PerVertex(after) = split.colours() else {
            panic!("colours for each point")
        };
        let rhino = [[190.0, 0.0, 64.0], [63.0, 0.0, 191.0]];
        for (made, bytes) in after[16..].iter().zip(rhino) {
            for (&c, byte) in made.iter().zip(bytes) {
                let ours = f64::from(c) * 255.0;
                assert!(
                    ours >= byte && ours < byte + 1.0,
                    "{made:?} is not {bytes:?}"
                );
            }
        }
    }

    /// Rhino's unit box mesh: each side with points of its own, normals and texture coordinates.
    fn rhino_box() -> Mesh {
        let points = vec![
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 1.0],
            [0.0, 0.0, 1.0],
        ];
        let faces: Vec<[u32; 4]> = (0..6)
            .map(|f| [4 * f, 4 * f + 1, 4 * f + 3, 4 * f + 2])
            .collect();
        let sides = [
            [0.0, 0.0, -1.0],
            [0.0, 0.0, 1.0],
            [0.0, -1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0],
        ];
        let normals = sides.iter().flat_map(|&n| [n; 4]).collect();
        let texture = (0..6)
            .flat_map(|_| [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]])
            .collect();
        Mesh::new(points, &faces)
            .unwrap()
            .with_normals(Attribute::PerVertex(normals))
            .unwrap()
            .with_texture(Attribute::PerVertex(texture))
            .unwrap()
    }

    #[test]
    fn faces_with_copies_get_points_of_their_own_as_in_rhino() {
        // Measured in Rhino 8: the box's bottom and back meet at points 0-1; a point at 25%.
        let (split, number) = rhino_box().with_edge_split(0, 1, &[0.2509]).unwrap();
        let after: [&[u32]; 10] = [
            &[0, 1, 3, 2],
            &[4, 5, 7, 6],
            &[8, 9, 11, 10],
            &[12, 13, 15, 14],
            &[16, 17, 18],
            &[19, 20, 21],
            &[22, 23, 24],
            &[25, 27, 26],
            &[28, 30, 29],
            &[31, 33, 32],
        ];
        assert_eq!(faces(&split), after);
        let n = [0.2509, 1.0, 0.0];
        let made = [
            [0.0, 0.0, 0.0],
            n,
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            n,
            [1.0, 0.0, 0.0],
            n,
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
            n,
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
            n,
            [1.0, 1.0, 1.0],
            n,
            [1.0, 1.0, 0.0],
        ];
        assert_eq!(split.vertices()[16..], made);
        // Copies of the new point carry the bottom's normal even on the back, as in Rhino.
        let (down, back) = ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
        let mut normals = vec![down; 9];
        normals.extend([back, down, back, back, back, down, back, down, back]);
        let Attribute::PerVertex(after) = split.normals() else {
            panic!("normals for each point")
        };
        assert_eq!(after[16..], normals);
        let u = [0.2509, 0.0];
        let texture = [
            [0.0, 1.0],
            u,
            [1.0, 1.0],
            [0.0, 1.0],
            [0.0, 0.0],
            u,
            [1.0, 1.0],
            u,
            [1.0, 0.0],
            [1.0, 1.0],
            u,
            [0.0, 1.0],
            [1.0, 1.0],
            [1.0, 0.0],
            u,
            [0.0, 1.0],
            u,
            [0.0, 0.0],
        ];
        let Attribute::PerVertex(uv) = split.texture() else {
            panic!("texture coordinates for each point")
        };
        assert!(
            uv[16..]
                .iter()
                .zip(texture)
                .all(|(a, b)| (a[0] - b[0]).abs() < 1e-12 && a[1] == b[1])
        );
        // The bottom's and back's own points go, and the rest close up.
        let mut expected = vec![None; 24];
        for (k, v) in (4..16).chain(20..24).enumerate() {
            expected[v] = Some(u32::try_from(k).unwrap());
        }
        assert_eq!(number, expected);
    }

    #[test]
    fn a_face_without_copies_keeps_the_points_it_shares_as_in_rhino() {
        // Unwelded along y = 1: the bottom row has copies 16 to 19 of points 4 to 7. On edge
        // 9-10, face 4 has copies and face 7 none; measured in Rhino 8 with two points.
        let mut points = GRID.to_vec();
        points.extend([GRID[4], GRID[5], GRID[6], GRID[7]]);
        let mut faces_before = quads();
        faces_before[0] = vec![0, 1, 17, 16];
        faces_before[1] = vec![1, 2, 18, 17];
        faces_before[2] = vec![2, 3, 19, 18];
        let mesh = Mesh::new(points, &faces_before).unwrap();
        let (split, number) = mesh
            .with_edge_split(9, 10, &[0.251_935, 0.752_903])
            .unwrap();
        let after: [&[u32]; 15] = [
            &[0, 1, 17, 16],
            &[1, 2, 18, 17],
            &[2, 3, 19, 18],
            &[4, 5, 9, 8],
            &[6, 7, 11, 10],
            &[8, 9, 13, 12],
            &[10, 11, 15, 14],
            &[22, 24, 23],
            &[25, 27, 26],
            &[28, 30, 29],
            &[31, 33, 32],
            &[13, 20, 14],
            &[13, 9, 20],
            &[14, 20, 21],
            &[14, 21, 10],
        ];
        assert_eq!(faces(&split), after);
        let (a, b) = ([1.3043, 2.0126], [1.7702, 2.0376]);
        assert_new_points(
            &split,
            20,
            &[
                a,
                b,
                [1.0, 1.1],
                a,
                [2.21, 1.0],
                [1.0, 1.1],
                [1.07, 2.0],
                a,
                [2.21, 1.0],
                a,
                b,
                [2.21, 1.0],
                b,
                [2.0, 2.05],
            ],
        );
        assert_eq!(number, (0..20).map(Some).collect::<Vec<_>>());
    }

    #[test]
    fn a_split_renumbers_an_unwelded_mesh_as_rhinos_split_edge_does() {
        // Unwelded along x = 1: the left column has copies 16 to 19 of points 1, 5, 9 and 13.
        // Rhino 8's SplitEdge, which the command matches for one point, on edge 5-6 at 25%:
        // both faces have copies, and points 1 and 5, used by no other face, go.
        let mut points = GRID.to_vec();
        points.extend([GRID[1], GRID[5], GRID[9], GRID[13]]);
        let mut faces_before = quads();
        faces_before[0] = vec![0, 16, 17, 4];
        faces_before[3] = vec![4, 17, 18, 8];
        faces_before[6] = vec![8, 18, 19, 12];
        let mesh = Mesh::new(points, &faces_before).unwrap();
        let (split, number) = mesh.with_edge_split(5, 6, &[0.25]).unwrap();
        let after: [&[u32]; 13] = [
            &[0, 14, 15, 3],
            &[1, 2, 5, 4],
            &[3, 15, 16, 6],
            &[4, 5, 9, 8],
            &[6, 16, 17, 10],
            &[7, 8, 12, 11],
            &[8, 9, 13, 12],
            &[18, 20, 19],
            &[21, 23, 22],
            &[24, 26, 25],
            &[27, 28, 29],
            &[30, 31, 32],
            &[33, 34, 35],
        ];
        assert_eq!(faces(&split), after);
        assert_eq!((number[1], number[5], number[6]), (None, None, Some(4)));
    }

    #[test]
    fn data_kept_for_each_corner_mixes_within_each_face() {
        // Curva's own: Rhino keeps data for each point. Two quads with a normal each, split on
        // the edge between them: each face's corners at the new point take that face's normal.
        let points = (0..6)
            .map(|k| [f64::from(k % 3), f64::from(k / 3), 0.0])
            .collect();
        let up = [0.0, 0.0, 1.0];
        let side = [1.0, 0.0, 0.0];
        let mesh = Mesh::new(points, &[[0, 1, 4, 3], [1, 2, 5, 4]])
            .unwrap()
            .with_normals(Attribute::PerCorner(vec![
                up, up, up, up, side, side, side, side,
            ]))
            .unwrap();
        let (split, _) = mesh.with_edge_split(1, 4, &[0.5]).unwrap();
        let Attribute::PerCorner(normals) = split.normals() else {
            panic!("normals for each corner")
        };
        let mut corner = 0;
        for (f, face) in split.faces().enumerate() {
            for _ in face {
                assert_eq!(normals[corner], if f < 3 { up } else { side });
                corner += 1;
            }
        }
        assert_eq!(split.vertices()[6], [1.0, 0.5, 0.0]);
    }

    #[test]
    fn a_face_of_more_corners_takes_the_points_as_its_own() {
        // Curva's own: Rhino's meshes have no faces of more than four corners.
        let points = vec![
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [3.0, 1.0, 0.0],
            [1.0, 2.0, 0.0],
            [-1.0, 1.0, 0.0],
        ];
        let mesh = Mesh::new(points, &[[0, 1, 2, 3, 4]]).unwrap();
        let (split, _) = mesh.with_edge_split(2, 1, &[0.75, 0.5]).unwrap();
        assert_eq!(faces(&split), [vec![0, 1, 5, 6, 2, 3, 4]]);
        assert_eq!(split.vertices()[5], [2.25, 0.25, 0.0]);
    }

    #[test]
    fn what_cannot_be_split_is_refused() {
        let grid = Mesh::new(GRID.to_vec(), &quads()).unwrap();
        assert_eq!(
            grid.with_edge_split(0, 5, &[0.5]).unwrap_err(),
            SplitRefusal::NotAnEdge
        );
        assert_eq!(
            grid.with_edge_split(5, 5, &[0.5]).unwrap_err(),
            SplitRefusal::NotAnEdge
        );
        assert_eq!(
            grid.with_edge_split(5, 99, &[0.5]).unwrap_err(),
            SplitRefusal::NotAnEdge
        );
        // Points at an end or beyond are left out: Rhino snaps them to the end and makes faces
        // with no area. Two at one place count once.
        assert_eq!(
            grid.with_edge_split(5, 6, &[0.0, 1.0, 1.2, -0.5, f64::NAN])
                .unwrap_err(),
            SplitRefusal::NoPoint
        );
        let (split, _) = grid.with_edge_split(5, 6, &[0.5, 0.5, 1.0]).unwrap();
        assert_eq!(split.vertex_count(), 17);
    }
}
