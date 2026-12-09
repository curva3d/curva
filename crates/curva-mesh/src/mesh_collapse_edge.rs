//! Rhino 8's CollapseMeshEdge, as measured on 5 December 2026 (#847): an edge shrinks to one of its
//! two points, which stays where it was.
//!
//! - **Which point stays:** an end is fixed when it lies on the mesh's border or has copies (other
//!   points at its place, as along an unwelded edge). The fixed end stays when only one end is
//!   fixed, even if it is the higher-numbered; otherwise the lower-numbered end stays. Its normal
//!   stays too, as do all the others.
//! - **The other point goes** into the staying point's copy in the first face along the edge,
//!   everywhere it is used. Another copy of it in a face along the edge goes into that face's copy
//!   of the staying point, as on an unwelded box. A copy in no face along the edge, such as a box
//!   corner's copy on the third side, stays but moves to where the staying point is, so the box
//!   stays closed. Every point no face uses then goes, even one that none used before, and the
//!   points after each one that goes are numbered down.
//! - **Faces** keep their order. A triangle on the edge goes; a quad on it becomes a triangle that
//!   starts after the joined corner, so that corner comes last. Where two different copies meet
//!   side by side in a face along the edge (the edge was welded at only one end), the face drops
//!   the second of them, or the last corner when they are its last and first, and keeps its
//!   order. Every other face keeps its first corner.
//! - **Refused:** an edge that would leave no face, with Rhino's "Cannot collapse last mesh face."
//!   Rhino says so for a mesh of one face, but leaves an empty, invalid mesh where two faces go.
//!
//! Rhino prints "Output mesh is invalid." when faces came out with no area and it dropped them,
//! as the triangles on the edge, though the mesh it keeps is valid; Curva says nothing.

use crate::Mesh;
use crate::check::{EdgeUse, Topology};
use crate::mesh::{NewCorner, index};
use std::collections::HashMap;

/// Why an edge cannot be collapsed (see [`Mesh::with_edge_collapsed`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollapseRefusal {
    /// No edge joins the two points.
    NotAnEdge,
    /// No face would be left: Rhino's "Cannot collapse last mesh face."
    LastFace,
    /// Curva's own: a face would come back to a point it already has.
    Pinched,
    /// No such face (CollapseMeshFace).
    NotAFace,
}

/// Each copy of the point that goes in a face along the edge, with the point it goes into and
/// that point's corner there.
type Into = HashMap<u32, (u32, usize)>;

impl Mesh {
    /// The edge between points `a` and `b` collapsed, as Rhino's CollapseMeshEdge (see the module
    /// notes), with each old point's new number: for a point that went into another, that one's;
    /// `None` for a point that no face uses after.
    ///
    /// # Errors
    /// When the edge cannot be collapsed, saying why.
    // CUSTOM MESH OPERATION: collapse-mesh-edge
    pub fn with_edge_collapsed(
        &self,
        a: u32,
        b: u32,
    ) -> Result<(Self, Vec<Option<u32>>), CollapseRefusal> {
        let topology = Topology::of(self);
        let place = &topology.place;
        let ends = place.get(a as usize).zip(place.get(b as usize));
        let (&pa, &pb) = ends.ok_or(CollapseRefusal::NotAnEdge)?;
        let fixed = |p: u32| {
            place.iter().filter(|&&q| q == p).count() > 1
                || topology
                    .edges
                    .iter()
                    .any(|(&(x, y), u)| (x == p || y == p) && u.len() == 1)
        };
        let (stays, goes) = match (fixed(pa), fixed(pb)) {
            (true, false) => (pa, pb),
            (false, true) => (pb, pa),
            _ => (pa.min(pb), pa.max(pb)),
        };
        self.collapsed_into(&topology, stays, goes)
    }

    /// The edge between points `stays` and `goes` collapsed with `stays` the point that stays, as
    /// [`Mesh::with_edge_collapsed`] collapses it when it picks either.
    ///
    /// # Errors
    /// When the points are not an edge.
    pub(crate) fn with_edge_collapsed_onto(
        &self,
        stays: u32,
        goes: u32,
    ) -> Result<(Self, Vec<Option<u32>>), CollapseRefusal> {
        let topology = Topology::of(self);
        let place = &topology.place;
        let ends = place.get(stays as usize).zip(place.get(goes as usize));
        let (&ps, &pg) = ends.ok_or(CollapseRefusal::NotAnEdge)?;
        self.collapsed_into(&topology, ps, pg)
    }

    /// The edge between places `stays` and `goes` collapsed, the point at `goes` going into the one
    /// at `stays` (see the module notes), with each old point's new number.
    pub(crate) fn collapsed_into(
        &self,
        topology: &Topology,
        stays: u32,
        goes: u32,
    ) -> Result<(Self, Vec<Option<u32>>), CollapseRefusal> {
        let place = &topology.place;
        let uses = topology
            .edges
            .get(&(stays.min(goes), stays.max(goes)))
            .ok_or(CollapseRefusal::NotAnEdge)?;
        let into = self.copies_into(uses, place, goes);
        let mut went: HashMap<u32, u32> = into.iter().map(|(&g, &(s, _))| (g, s)).collect();
        let faces = self.collapsed_faces(uses, place, &into, &mut went)?;
        // Only the points some face still uses stay, as Rhino keeps them.
        let mut used = vec![false; self.vertex_count()];
        for c in faces.iter().flatten() {
            used[c.vertex as usize] = true;
        }
        let kept: Vec<u32> = (0..self.vertex_count())
            .map(index)
            .filter(|&v| used[v as usize])
            .collect();
        let mut new = vec![0; self.vertex_count()];
        for (k, &old) in kept.iter().enumerate() {
            new[old as usize] = index(k);
        }
        let number = (0..self.vertex_count())
            .map(|v| {
                if used[v] {
                    Some(new[v])
                } else {
                    went.get(&index(v)).map(|&into| new[into as usize])
                }
            })
            .collect();
        let faces: Vec<Vec<NewCorner>> = faces
            .into_iter()
            .map(|face| {
                face.into_iter()
                    .map(|c| NewCorner {
                        vertex: new[c.vertex as usize],
                        ..c
                    })
                    .collect()
            })
            .collect();
        let out = self.rebuilt(&kept, &faces);
        // The copies left behind move to where the point that stays is.
        let mut points = out.vertices().to_vec();
        for &v in kept.iter().filter(|&&v| place[v as usize] == goes) {
            points[new[v as usize] as usize] = self.vertices()[stays as usize];
        }
        Ok((out.with_vertices(points, out.normals().clone()), number))
    }

    /// Where each copy of place `goes` in a face along the edge goes: into the other end's copy in
    /// the first such face that has it.
    fn copies_into(&self, uses: &[EdgeUse], place: &[u32], goes: u32) -> Into {
        let mut into = Into::new();
        for u in uses {
            let range = self.face_range(u.face);
            let ends = [
                range.start + u.corner,
                range.start + (u.corner + 1) % range.len(),
            ];
            let [first, second] = ends.map(|c| self.corners()[c]);
            let (gone, stays) = if place[first as usize] == goes {
                (first, (second, ends[1]))
            } else {
                (second, (first, ends[0]))
            };
            into.entry(gone).or_insert(stays);
        }
        into
    }

    /// Every face with the points that go renamed, in the old numbering, its corners that met made
    /// one; a face left with fewer than three corners goes. Adds each point a face along the edge
    /// dropped beside another copy to `went`, with that copy.
    fn collapsed_faces(
        &self,
        uses: &[EdgeUse],
        place: &[u32],
        into: &Into,
        went: &mut HashMap<u32, u32>,
    ) -> Result<Vec<Vec<NewCorner>>, CollapseRefusal> {
        let mut faces = Vec::with_capacity(self.face_count());
        for f in 0..self.face_count() {
            let mut face = joined(
                self.face_range(f)
                    .map(|c| {
                        let v = self.corners()[c];
                        let (vertex, from) = into.get(&v).copied().unwrap_or((v, c));
                        NewCorner {
                            vertex,
                            from,
                            flip: false,
                        }
                    })
                    .collect(),
            );
            if uses.iter().any(|u| u.face == f)
                && let Some((dropped, kept)) = repaired(&mut face, place)
            {
                went.entry(dropped).or_insert(kept);
            }
            if face.len() < 3 {
                continue;
            }
            if (1..face.len()).any(|k| face[..k].iter().any(|c| c.vertex == face[k].vertex)) {
                return Err(CollapseRefusal::Pinched);
            }
            faces.push(face);
        }
        if faces.is_empty() {
            return Err(CollapseRefusal::LastFace);
        }
        Ok(faces)
    }
}

/// Whether a place is fixed: several points stand there, or an edge there ends on the border.
pub(crate) fn fixed(topology: &Topology, p: u32) -> bool {
    topology.place.iter().filter(|&&q| q == p).count() > 1
        || topology
            .edges
            .iter()
            .any(|(&(x, y), u)| (x == p || y == p) && u.len() == 1)
}

/// A face with one corner joined to the next: the second dropped, and the face starting after the
/// joined corner so that it comes last, as Rhino lays a quad that lost a corner.
fn joined(mut face: Vec<NewCorner>) -> Vec<NewCorner> {
    let n = face.len();
    let Some(k) = (0..n).find(|&k| face[k].vertex == face[(k + 1) % n].vertex) else {
        return face;
    };
    let second = (k + 1) % n;
    face.remove(second);
    let joint = if second == 0 { k - 1 } else { k };
    let len = face.len();
    face.rotate_left((joint + 1) % len);
    face
}

/// A face's two different copies of one place side by side made one, as Rhino repairs a face
/// after collapsing: the second dropped, or the last corner when they are the last and first, and
/// the face kept in order. Gives the point dropped and the copy it met.
fn repaired(face: &mut Vec<NewCorner>, place: &[u32]) -> Option<(u32, u32)> {
    let n = face.len();
    let at = |c: &NewCorner| place[c.vertex as usize];
    let k = (0..n).find(|&k| at(&face[k]) == at(&face[(k + 1) % n]))?;
    let (drop, keep) = if k + 1 < n { (k + 1, k) } else { (k, 0) };
    let met = (face[drop].vertex, face[keep].vertex);
    face.remove(drop);
    Some(met)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::CollapseRefusal;
    use crate::{Attribute, Mesh, Point};

    /// The 3 × 3 grid measured in Rhino 8, its points nudged off a square grid.
    #[allow(clippy::approx_constant)] // 3.14 is a measured point, not π
    pub(crate) const GRID: [Point; 16] = [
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

    fn mesh(points: Vec<Point>, faces: &[Vec<u32>]) -> Mesh {
        Mesh::new(points, faces).unwrap().with_rebuilt_normals()
    }

    /// An `n` × `n` grid on the first rows and columns of [`GRID`], of quads or of triangles split
    /// from each quad's first corner, as measured.
    pub(crate) fn grid(n: u32, triangles: bool) -> Mesh {
        let points = (0..=n)
            .flat_map(|j| (0..=n).map(move |i| GRID[(4 * j + i) as usize]))
            .collect();
        let mut faces = Vec::new();
        for j in 0..n {
            for i in 0..n {
                let a = j * (n + 1) + i;
                let [p, q, r, s] = [a, a + 1, a + n + 2, a + n + 1];
                if triangles {
                    faces.extend([vec![p, q, r], vec![p, r, s]]);
                } else {
                    faces.push(vec![p, q, r, s]);
                }
            }
        }
        mesh(points, &faces)
    }

    /// Rhino 8's `Mesh.CreateFromBox` of a 2 × 2 × 2 box, `n` faces along each side: six sides,
    /// every one with points of its own.
    pub(crate) fn rhino_box(n: u32) -> Mesh {
        let sides: [(Point, Point, Point); 6] = [
            ([0.0, 2.0, 0.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
            ([0.0, 0.0, 2.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ([2.0, 2.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 2.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        ];
        let step = 2.0 / f64::from(n);
        let mut points = Vec::new();
        let mut faces = Vec::new();
        for (s, (origin, u, v)) in (0..).zip(sides) {
            for j in 0..=n {
                for i in 0..=n {
                    points.push(std::array::from_fn(|k| {
                        origin[k] + step * (f64::from(i) * u[k] + f64::from(j) * v[k])
                    }));
                }
            }
            for j in 0..n {
                for i in 0..n {
                    let a = s * (n + 1) * (n + 1) + j * (n + 1) + i;
                    faces.push(vec![a, a + 1, a + n + 2, a + n + 1]);
                }
            }
        }
        mesh(points, &faces)
    }

    pub(crate) fn faces(m: &Mesh) -> Vec<Vec<u32>> {
        m.faces().map(<[u32]>::to_vec).collect()
    }

    /// The mesh with edge `a`-`b` collapsed. Checks that only the points `went` names went, each
    /// into the point named with it (numbered after), that the points `moved` names moved to the
    /// first of those, and that the others kept their places.
    fn collapsed(m: &Mesh, (a, b): (u32, u32), went: &[(u32, u32)], moved: &[u32]) -> Mesh {
        let (out, number) = m.with_edge_collapsed(a, b).unwrap();
        let stays = out.vertices()[went[0].1 as usize];
        let mut kept = Vec::new();
        for (v, &p) in (0..).zip(m.vertices()) {
            if went.iter().all(|&(gone, _)| gone != v) {
                kept.push(if moved.contains(&v) { stays } else { p });
            }
        }
        assert_eq!(out.vertices(), kept);
        for &(gone, into) in went {
            assert_eq!(
                number[gone as usize],
                Some(into),
                "point {gone} into {into}"
            );
        }
        out
    }

    #[test]
    fn edges_collapse_as_in_rhino() {
        // Measured in Rhino 8: the grid, whether of triangles, the edge picked, the point that
        // went and the point it went into (numbered after), and the faces after.
        type Case = (u32, bool, (u32, u32), (u32, u32), &'static [&'static [u32]]);
        let measured: [Case; 8] = [
            // A border end stays.
            (
                2,
                false,
                (1, 4),
                (4, 1),
                &[&[3, 0, 1], &[2, 4, 1], &[3, 1, 6, 5], &[1, 4, 7, 6]],
            ),
            (
                2,
                false,
                (3, 4),
                (4, 3),
                &[&[0, 1, 3], &[1, 2, 4, 3], &[6, 5, 3], &[3, 4, 7, 6]],
            ),
            (
                2,
                true,
                (0, 4),
                (4, 0),
                &[
                    &[1, 2, 4],
                    &[1, 4, 0],
                    &[3, 0, 6],
                    &[3, 6, 5],
                    &[0, 4, 7],
                    &[0, 7, 6],
                ],
            ),
            (
                3,
                false,
                (1, 5),
                (5, 1),
                &[
                    &[4, 0, 1],
                    &[2, 5, 1],
                    &[2, 3, 6, 5],
                    &[4, 1, 8, 7],
                    &[1, 5, 9, 8],
                    &[5, 6, 10, 9],
                    &[7, 8, 12, 11],
                    &[8, 9, 13, 12],
                    &[9, 10, 14, 13],
                ],
            ),
            // Both inside, or both on the border: the lower-numbered end stays.
            (
                3,
                false,
                (5, 6),
                (6, 5),
                &[
                    &[0, 1, 5, 4],
                    &[1, 2, 5],
                    &[2, 3, 6, 5],
                    &[4, 5, 8, 7],
                    &[9, 8, 5],
                    &[5, 6, 10, 9],
                    &[7, 8, 12, 11],
                    &[8, 9, 13, 12],
                    &[9, 10, 14, 13],
                ],
            ),
            (
                3,
                false,
                (5, 9),
                (9, 5),
                &[
                    &[0, 1, 5, 4],
                    &[1, 2, 6, 5],
                    &[2, 3, 7, 6],
                    &[8, 4, 5],
                    &[6, 9, 5],
                    &[6, 7, 10, 9],
                    &[8, 5, 12, 11],
                    &[5, 9, 13, 12],
                    &[9, 10, 14, 13],
                ],
            ),
            (
                3,
                true,
                (5, 10),
                (10, 5),
                &[
                    &[0, 1, 5],
                    &[0, 5, 4],
                    &[1, 2, 6],
                    &[1, 6, 5],
                    &[2, 3, 7],
                    &[2, 7, 6],
                    &[4, 5, 9],
                    &[4, 9, 8],
                    &[6, 7, 10],
                    &[6, 10, 5],
                    &[8, 9, 12],
                    &[8, 12, 11],
                    &[9, 5, 13],
                    &[9, 13, 12],
                    &[5, 10, 14],
                    &[5, 14, 13],
                ],
            ),
            (
                3,
                false,
                (1, 2),
                (2, 1),
                &[
                    &[0, 1, 4, 3],
                    &[5, 4, 1],
                    &[1, 2, 6, 5],
                    &[3, 4, 8, 7],
                    &[4, 5, 9, 8],
                    &[5, 6, 10, 9],
                    &[7, 8, 12, 11],
                    &[8, 9, 13, 12],
                    &[9, 10, 14, 13],
                ],
            ),
        ];
        for (n, triangles, (a, b), went, after) in measured {
            let m = grid(n, triangles);
            assert_eq!(
                faces(&collapsed(&m, (a, b), &[went], &[])),
                after,
                "{a}-{b}"
            );
            // Curva's own: the ends may be named either way round.
            assert_eq!(
                faces(&collapsed(&m, (b, a), &[went], &[])),
                after,
                "{b}-{a}"
            );
        }
    }

    #[test]
    fn a_border_end_stays_even_when_higher_numbered_as_in_rhino() {
        let points = grid(2, false).vertices().iter().rev().copied().collect();
        let before = [[8, 7, 4, 5], [7, 6, 3, 4], [5, 4, 1, 2], [4, 3, 0, 1]].map(Vec::from);
        let out = collapsed(&mesh(points, &before), (7, 4), &[(4, 6)], &[]);
        let after: [&[u32]; 4] = [&[4, 7, 6], &[5, 3, 6], &[4, 6, 1, 2], &[6, 3, 0, 1]];
        assert_eq!(faces(&out), after);
    }

    #[test]
    fn normals_stay_as_they_were_as_in_rhino() {
        let heights = [
            0.0, 0.0181, 0.0642, 0.0221, 0.33, 0.663, 0.0882, 0.642, 1.23,
        ];
        let flat = grid(2, false);
        let points = flat
            .vertices()
            .iter()
            .zip(heights)
            .map(|(p, z)| [p[0], p[1], z])
            .collect();
        let m = mesh(points, &faces(&flat));
        let out = collapsed(&m, (1, 4), &[(4, 1)], &[]);
        let (Attribute::PerVertex(before), Attribute::PerVertex(after)) =
            (m.normals(), out.normals())
        else {
            panic!("one normal per point")
        };
        let mut kept = before.clone();
        kept.remove(4);
        assert_eq!(after, &kept);
        // Rhino 8's normals after: the same as before, less the point that went.
        let rhino = [
            [-0.1411, -0.1646, 0.9762],
            [-0.1557, -0.2987, 0.9416],
            [-0.1674, -0.4270, 0.8886],
            [-0.2831, -0.1558, 0.9463],
            [-0.2700, -0.4177, 0.8675],
            [-0.4192, -0.1437, 0.8964],
            [-0.3981, -0.2763, 0.8747],
            [-0.3696, -0.4038, 0.8369],
        ];
        for (n, r) in after.iter().zip(rhino) {
            assert!((0..3).all(|i| (n[i] - r[i]).abs() < 1e-4), "{n:?}");
        }
    }

    #[test]
    fn texture_coordinates_stay_with_their_points_as_in_rhino() {
        // Measured in Rhino 8 on the 3 × 3 grid with a texture coordinate for each point: edge
        // 5-6 collapsed into 5, and every other point kept its own.
        let m = grid(3, false);
        let texture: Vec<[f64; 2]> = m
            .vertices()
            .iter()
            .map(|p| [p[0] / 4.0, p[1] / 4.0])
            .collect();
        let m = m
            .with_texture(Attribute::PerVertex(texture.clone()))
            .unwrap();
        let out = collapsed(&m, (5, 6), &[(6, 5)], &[]);
        let Attribute::PerVertex(after) = out.texture() else {
            panic!("texture coordinates for each point")
        };
        let mut kept = texture;
        kept.remove(6);
        assert_eq!(after, &kept);
    }

    #[test]
    fn an_unwelded_box_stays_closed_as_in_rhino() {
        let m = rhino_box(2);
        assert!(m.is_closed());
        // From the bottom's middle (4, no copies) to its front edge's middle (7, with 19 on the
        // front): the end on the seam stays, though higher-numbered.
        let out = collapsed(&m, (4, 7), &[(4, 6)], &[]);
        let bottom: [&[u32]; 4] = [&[0, 1, 6, 3], &[1, 2, 4, 6], &[5, 3, 6], &[4, 7, 6]];
        assert_eq!(faces(&out)[..4], bottom);
        // The other sides as they were, numbered one down.
        for (after, before) in faces(&out)[4..].iter().zip(&faces(&m)[4..]) {
            assert!(after.iter().zip(before).all(|(a, b)| a + 1 == *b));
        }
        assert!(out.is_closed());
        // Along the box's edge, from a corner (6, copies 18 and 47) to the edge's middle (7, copy
        // 19): both are on seams, so the lower-numbered stays, and each side's copy of the middle
        // goes into that side's copy of the corner.
        let out = collapsed(&m, (6, 7), &[(7, 6), (19, 17)], &[]);
        let measured: [&[u32]; 24] = [
            &[0, 1, 4, 3],
            &[1, 2, 5, 4],
            &[3, 4, 6],
            &[4, 5, 7, 6],
            &[8, 9, 12, 11],
            &[9, 10, 13, 12],
            &[11, 12, 15, 14],
            &[12, 13, 16, 15],
            &[20, 19, 17],
            &[17, 18, 21, 20],
            &[19, 20, 23, 22],
            &[20, 21, 24, 23],
            &[25, 26, 29, 28],
            &[26, 27, 30, 29],
            &[28, 29, 32, 31],
            &[29, 30, 33, 32],
            &[34, 35, 38, 37],
            &[35, 36, 39, 38],
            &[37, 38, 41, 40],
            &[38, 39, 42, 41],
            &[43, 44, 47, 46],
            &[44, 45, 48, 47],
            &[46, 47, 50, 49],
            &[47, 48, 51, 50],
        ];
        assert_eq!(faces(&out), measured);
        assert!(out.is_closed());
    }

    #[test]
    fn a_copy_off_the_edge_moves_to_the_point_that_stays_as_in_rhino() {
        // From the box edge's middle (7, copy 19) to its corner (8, copies 20 and 27): the
        // middle stays, being lower-numbered. The corner's copies on the bottom and the front go
        // into the middle's; its copy on the right side (27) stays, moved to the middle.
        let m = rhino_box(2);
        let out = collapsed(&m, (7, 8), &[(8, 7), (20, 18)], &[27]);
        let measured: [&[u32]; 24] = [
            &[0, 1, 4, 3],
            &[1, 2, 5, 4],
            &[3, 4, 7, 6],
            &[4, 5, 7],
            &[8, 9, 12, 11],
            &[9, 10, 13, 12],
            &[11, 12, 15, 14],
            &[12, 13, 16, 15],
            &[17, 18, 20, 19],
            &[21, 20, 18],
            &[19, 20, 23, 22],
            &[20, 21, 24, 23],
            &[25, 26, 29, 28],
            &[26, 27, 30, 29],
            &[28, 29, 32, 31],
            &[29, 30, 33, 32],
            &[34, 35, 38, 37],
            &[35, 36, 39, 38],
            &[37, 38, 41, 40],
            &[38, 39, 42, 41],
            &[43, 44, 47, 46],
            &[44, 45, 48, 47],
            &[46, 47, 50, 49],
            &[47, 48, 51, 50],
        ];
        assert_eq!(faces(&out), measured);
        assert_eq!(out.vertices()[25], [1.0, 0.0, 0.0]);
        assert!(out.is_closed());
        // One face a side, corner (2, copies 8 and 21) to corner (3, copies 9 and 12).
        let m = rhino_box(1);
        let out = collapsed(&m, (2, 3), &[(3, 2), (9, 7)], &[12]);
        let measured: [&[u32]; 6] = [
            &[0, 1, 2],
            &[3, 4, 6, 5],
            &[9, 8, 7],
            &[10, 11, 13, 12],
            &[14, 15, 17, 16],
            &[18, 19, 21, 20],
        ];
        assert_eq!(faces(&out), measured);
        assert!(out.is_closed());
    }

    #[test]
    fn an_edge_welded_at_one_end_collapses_as_in_rhino() {
        // A 2 × 2 grid unwelded along x = 1 below the middle only: point 1 has a copy (9), the
        // middle (4) has none, so each face along edge 1-4 has its own copy of 1.
        let points: Vec<Point> = (0..9)
            .map(|k| [f64::from(k % 3), f64::from(k / 3), 0.0])
            .chain([[1.0, 0.0, 0.0]])
            .collect();
        // Measured in Rhino 8: the two lower faces, the points that went with the points they
        // went into (numbered after), and the faces after.
        type Case = ([[u32; 4]; 2], &'static [(u32, u32)], [&'static [u32]; 4]);
        let measured: [Case; 4] = [
            (
                [[0, 1, 4, 3], [9, 2, 5, 4]],
                &[(4, 1)],
                [&[3, 0, 1], &[8, 2, 4], &[3, 1, 6, 5], &[1, 4, 7, 6]],
            ),
            // The first face's copy is the one the middle goes into, though higher-numbered.
            (
                [[0, 9, 4, 3], [1, 2, 5, 4]],
                &[(4, 8)],
                [&[3, 0, 8], &[1, 2, 4], &[3, 8, 6, 5], &[8, 4, 7, 6]],
            ),
            // The second face drops the second of the two copies, which no face uses then.
            (
                [[0, 1, 4, 3], [4, 9, 2, 5]],
                &[(4, 1), (9, 1)],
                [&[3, 0, 1], &[1, 2, 4], &[3, 1, 6, 5], &[1, 4, 7, 6]],
            ),
            (
                [[0, 1, 4, 3], [5, 4, 9, 2]],
                &[(4, 1), (9, 1)],
                [&[3, 0, 1], &[4, 1, 2], &[3, 1, 6, 5], &[1, 4, 7, 6]],
            ),
        ];
        for (lower, went, after) in measured {
            let mut before = lower.map(Vec::from).to_vec();
            before.extend([vec![3, 4, 7, 6], vec![4, 5, 8, 7]]);
            let out = collapsed(&mesh(points.clone(), &before), (1, 4), went, &[]);
            assert_eq!(faces(&out), after, "{lower:?}");
        }
    }

    #[test]
    fn points_no_face_uses_after_go_as_in_rhino() {
        // A quad with a triangle on its lower edge, whose far point (4) only that triangle uses.
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.5, -1.0, 0.0],
        ];
        let m = mesh(points, &[vec![0, 1, 2, 3], vec![1, 0, 4]]);
        let (out, number) = m.with_edge_collapsed(0, 1).unwrap();
        assert_eq!(faces(&out), [[1, 2, 0]]);
        assert_eq!(
            out.vertices(),
            [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]
        );
        assert_eq!(number, [Some(0), Some(0), Some(1), Some(2), None]);
        // A point that no face used before goes too.
        let grid = grid(2, false);
        let mut points = grid.vertices().to_vec();
        points.push([5.0, 5.0, 0.0]);
        let (out, number) = mesh(points, &faces(&grid))
            .with_edge_collapsed(1, 4)
            .unwrap();
        assert_eq!(out.vertex_count(), 8);
        assert_eq!(faces(&out)[0], [3, 0, 1]);
        assert_eq!(number[9], None);
    }

    #[test]
    fn what_cannot_be_collapsed_is_refused() {
        // Rhino 8 refuses the last face, saying "Cannot collapse last mesh face."
        let one = mesh(GRID[..3].to_vec(), &[vec![0, 1, 2]]);
        let refused = one.with_edge_collapsed(0, 1);
        assert!(matches!(refused, Err(CollapseRefusal::LastFace)));
        // Rhino left an empty, invalid mesh when both faces of two triangles went; Curva refuses.
        let two = mesh(
            grid(1, false).vertices().to_vec(),
            &[vec![0, 1, 3], vec![0, 3, 2]],
        );
        let refused = two.with_edge_collapsed(0, 3);
        assert!(matches!(refused, Err(CollapseRefusal::LastFace)));
        // Curva's own: two points that no edge joins.
        let refused = grid(2, false).with_edge_collapsed(0, 4);
        assert!(matches!(refused, Err(CollapseRefusal::NotAnEdge)));
    }
}
