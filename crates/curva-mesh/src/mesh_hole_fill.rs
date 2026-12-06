//! How Rhino 8 fills a mesh's hole, in FillMeshHole and FillMeshHoles alike, as measured on
//! 5 December 2026 (#847).
//!
//! - **The triangles** are MeshPolyline's: the hole's constrained Delaunay triangles in its own
//!   plane ([`crate::mesh_polyline::polygon_triangles`]). Rhino gave exactly MeshPolyline's on
//!   every hole measured, flat or not. Where corners tie on one circle, as a square hole's do,
//!   the points go in Rhino's order, laid the way a face across the hole runs (#946). On a square
//!   hole this gave Rhino's diagonal for three of the four edges picked; from the fourth, Rhino's
//!   changed with the corner its loop started at.
//! - **The points** of the filling are copies of the hole's, after the mesh's own, so the filling is
//!   joined to the mesh but not welded (#747). They run from one edge's lower-numbered point to its
//!   higher one and on round: the picked edge in FillMeshHole, the hole's first open edge (in face
//!   order) in FillMeshHoles.
//! - **JoinMesh off** gives the filling as a mesh of its own, its first point repeated at the end
//!   and used by no face, as Rhino makes it.

use crate::mesh::{NewCorner, index};
use crate::mesh_polyline::polygon_triangles;
use crate::repair::HoleCorner;
use crate::{Mesh, Point};

/// A hole's filling: its corners in the order Rhino numbers the copies, and its triangles as
/// positions in that order, facing the way a face across the hole must.
pub(crate) struct Filling {
    pub(crate) corners: Vec<HoleCorner>,
    triangles: Vec<[usize; 3]>,
}

impl Filling {
    /// The filling of `ring` (a hole's corners the way a face across it runs), numbered from the
    /// lower-numbered place of `edge` to its higher one. `None` when `edge` is not one of the
    /// ring's, or the ring has fewer than three corners.
    pub(crate) fn of(mesh: &Mesh, ring: &[HoleCorner], edge: (u32, u32)) -> Option<Self> {
        let n = ring.len();
        if n < 3 {
            return None;
        }
        let (low, high) = (edge.0.min(edge.1), edge.0.max(edge.1));
        let at = ring.iter().position(|c| c.place == low)?;
        let step = if ring[(at + 1) % n].place == high {
            1
        } else if ring[(at + n - 1) % n].place == high {
            n - 1
        } else {
            return None;
        };
        let order: Vec<usize> = (0..n).map(|k| (at + k * step) % n).collect();
        let mut position = vec![0; n];
        for (p, &k) in order.iter().enumerate() {
            position[k] = p;
        }
        // Laid out the way a face across the hole runs, so the triangles face that way too.
        let points: Vec<Point> = ring
            .iter()
            .map(|c| mesh.vertices()[c.vertex as usize])
            .collect();
        let triangles = polygon_triangles(&points)
            .into_iter()
            .map(|t| t.map(|k| position[k]))
            .collect();
        Some(Self {
            corners: order.iter().map(|&k| ring[k]).collect(),
            triangles,
        })
    }

    /// Its faces, its copies numbered from `first`.
    pub(crate) fn faces(&self, first: usize) -> impl Iterator<Item = Vec<NewCorner>> + '_ {
        self.triangles.iter().map(move |t| {
            t.iter()
                .map(|&k| NewCorner {
                    vertex: index(first + k),
                    from: self.corners[k].from,
                    flip: false,
                })
                .collect()
        })
    }
}

impl Mesh {
    /// The hole through the open edge between points `a` and `b` filled, as Rhino's FillMeshHole
    /// with JoinMesh on: its copies of the hole's points numbered from the lower-numbered of the
    /// two (see the module notes). `None` when that edge is not on a hole.
    // CUSTOM MESH OPERATION: fill-holes
    #[must_use]
    pub fn with_hole_filled(&self, a: u32, b: u32) -> Option<Self> {
        let filling = self.hole_filling(a, b)?;
        let mut faces = self.own_faces();
        let mut kept = self.all_vertices();
        faces.extend(filling.faces(kept.len()));
        kept.extend(filling.corners.iter().map(|c| c.vertex));
        Some(self.rebuilt(&kept, &faces))
    }

    /// The filling of the hole through the open edge between points `a` and `b` as a mesh of its
    /// own, as Rhino's FillMeshHole with JoinMesh off: the hole's points from the lower-numbered of
    /// the two, then the first again, which no face uses. Its normals are its own faces'. `None`
    /// when that edge is not on a hole.
    // CUSTOM MESH OPERATION: fill-holes
    #[must_use]
    pub fn hole_filling_mesh(&self, a: u32, b: u32) -> Option<Self> {
        let filling = self.hole_filling(a, b)?;
        let mut kept: Vec<u32> = filling.corners.iter().map(|c| c.vertex).collect();
        kept.push(kept[0]);
        let faces: Vec<Vec<NewCorner>> = filling.faces(0).collect();
        Some(self.rebuilt(&kept, &faces).with_rebuilt_normals())
    }

    fn hole_filling(&self, a: u32, b: u32) -> Option<Filling> {
        let place = self.places();
        let edge = (*place.get(a as usize)?, *place.get(b as usize)?);
        self.hole_corner_loops()
            .iter()
            .find_map(|ring| Filling::of(self, ring, edge))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    /// An `nx` × `ny` grid of unit quads from `x` along, without the faces in `skip`, its points
    /// row by row as Rhino's test meshes were made; `nudge` moves them off the grid as those were.
    fn grid(nx: u32, ny: u32, skip: &[(u32, u32)], nudge: bool) -> Mesh {
        let mut points: Vec<Point> = Vec::new();
        for j in 0..=ny {
            for i in 0..=nx {
                let (fi, fj) = (f64::from(i), f64::from(j));
                let (dx, dy) = if nudge {
                    (
                        0.13 * (7.0 * fi + 3.0 * fj).sin(),
                        0.11 * (5.0 * fi + 2.0 * fj).cos(),
                    )
                } else {
                    (0.0, 0.0)
                };
                points.push([fi + dx, fj + dy, 0.0]);
            }
        }
        let mut faces = Vec::new();
        for j in 0..ny {
            for i in 0..nx {
                if !skip.contains(&(i, j)) {
                    let a = j * (nx + 1) + i;
                    faces.push(vec![a, a + 1, a + nx + 2, a + nx + 1]);
                }
            }
        }
        Mesh::new(points, &faces).unwrap()
    }

    /// The grid point at `p`, as (i, j).
    fn at(p: Point) -> (i64, i64) {
        #[allow(clippy::cast_possible_truncation)]
        (p[0].round() as i64, p[1].round() as i64)
    }

    /// The faces from face `first` on, each as its grid points sorted, the faces sorted.
    fn triangles(m: &Mesh, first: usize) -> Vec<Vec<(i64, i64)>> {
        let mut out: Vec<Vec<(i64, i64)>> = m
            .faces()
            .skip(first)
            .map(|f| {
                let mut t: Vec<(i64, i64)> =
                    f.iter().map(|&v| at(m.vertices()[v as usize])).collect();
                t.sort_unstable();
                t
            })
            .collect();
        out.sort();
        out
    }

    fn up(m: &Mesh, face: usize) -> f64 {
        let p: Vec<Point> = m
            .face(face)
            .iter()
            .map(|&v| m.vertices()[v as usize])
            .collect();
        crate::triangulate::newell_normal(&p)[2]
    }

    #[test]
    fn the_copies_run_from_the_picked_edges_lower_point_as_rhinos() {
        // Rhino 8 on a 3 × 3 grid without its middle face: 20 points, 10 faces, the copies after
        // the mesh's own 16 in this order for each edge picked.
        let holed = grid(3, 3, &[(1, 1)], false);
        for ((a, b), rhino) in [
            ((5, 6), [(1, 1), (2, 1), (2, 2), (1, 2)]),
            ((10, 9), [(1, 2), (2, 2), (2, 1), (1, 1)]),
            ((6, 10), [(2, 1), (2, 2), (1, 2), (1, 1)]),
        ] {
            let m = holed.with_hole_filled(a, b).unwrap();
            assert_eq!((m.vertex_count(), m.face_count()), (20, 10));
            let copies: Vec<(i64, i64)> = m.vertices()[16..].iter().map(|&p| at(p)).collect();
            assert_eq!(copies, rhino, "edge {a}-{b}");
            assert!(
                up(&m, 8) > 0.0 && up(&m, 9) > 0.0,
                "facing as the mesh does"
            );
            assert_eq!(m.naked_edges().len(), 12, "the outer border stays open");
        }
        assert!(holed.with_hole_filled(1, 5).is_none(), "an edge inside");
    }

    #[test]
    fn the_outer_border_fills_facing_out() {
        // Rhino 8: picked at 14-15, the copies run 14, 15, 11, 7, 3 … and the mesh closes.
        let m = grid(3, 3, &[], false).with_hole_filled(14, 15).unwrap();
        assert_eq!((m.vertex_count(), m.face_count()), (28, 19));
        assert!(m.is_closed());
        let copies: Vec<(i64, i64)> = m.vertices()[16..21].iter().map(|&p| at(p)).collect();
        assert_eq!(copies, [(2, 3), (3, 3), (3, 2), (3, 1), (3, 0)]);
        assert!(
            (9..19).all(|f| up(&m, f) < 0.0),
            "the filling faces down, out"
        );
    }

    #[test]
    fn only_the_picked_hole_fills() {
        let m = grid(5, 3, &[(1, 1), (3, 1)], false)
            .with_hole_filled(7, 8)
            .unwrap();
        assert_eq!((m.vertex_count(), m.face_count()), (28, 15));
        let copies: Vec<(i64, i64)> = m.vertices()[24..].iter().map(|&p| at(p)).collect();
        assert_eq!(copies, [(1, 1), (2, 1), (2, 2), (1, 2)]);
    }

    #[test]
    fn the_triangles_are_rhinos_where_nothing_ties() {
        // Rhino 8's FillMeshHole on grids nudged off true (so no four corners lie on a circle):
        // the triangles it made, by grid point, for an L-shaped hole, a U-shaped one and the outer
        // border.
        let l = grid(4, 4, &[(1, 1), (2, 1), (1, 2)], true)
            .with_hole_filled(6, 7)
            .unwrap();
        let rhino_l = [
            [(1, 1), (1, 2), (2, 1)],
            [(1, 2), (1, 3), (2, 3)],
            [(1, 2), (2, 1), (2, 2)],
            [(1, 2), (2, 2), (2, 3)],
            [(2, 1), (2, 2), (3, 1)],
            [(2, 2), (3, 1), (3, 2)],
        ];
        assert_eq!(triangles(&l, 13), rhino_l.map(|t| t.to_vec()).to_vec());
        let outer = grid(3, 3, &[], true).with_hole_filled(0, 1).unwrap();
        assert_eq!(
            triangles(&outer, 9),
            RHINO_OUTER.map(|t| t.to_vec()).to_vec()
        );
        let u = grid(5, 4, &[(1, 1), (2, 1), (3, 1), (1, 2), (3, 2)], true)
            .with_hole_filled(7, 8)
            .unwrap();
        assert_eq!(triangles(&u, 15), RHINO_U.map(|t| t.to_vec()).to_vec());
    }

    const RHINO_OUTER: [[(i64, i64); 3]; 10] = [
        [(0, 0), (0, 1), (1, 0)],
        [(0, 1), (0, 2), (2, 3)],
        [(0, 1), (1, 0), (2, 3)],
        [(0, 2), (0, 3), (1, 3)],
        [(0, 2), (1, 3), (2, 3)],
        [(1, 0), (2, 0), (3, 1)],
        [(1, 0), (2, 3), (3, 1)],
        [(2, 0), (3, 0), (3, 1)],
        [(2, 3), (3, 1), (3, 2)],
        [(2, 3), (3, 2), (3, 3)],
    ];
    const RHINO_U: [[(i64, i64); 3]; 10] = [
        [(1, 1), (1, 2), (2, 1)],
        [(1, 2), (1, 3), (2, 3)],
        [(1, 2), (2, 1), (2, 2)],
        [(1, 2), (2, 2), (2, 3)],
        [(2, 1), (2, 2), (3, 1)],
        [(2, 2), (3, 1), (3, 2)],
        [(3, 1), (3, 2), (4, 1)],
        [(3, 2), (3, 3), (4, 3)],
        [(3, 2), (4, 1), (4, 2)],
        [(3, 2), (4, 2), (4, 3)],
    ];

    #[test]
    fn the_triangles_are_rhinos_where_corners_tie() {
        // Rhino 8's FillMeshHole on true grids, where a square's four corners lie on one circle
        // (#946): a square hole picked at three of its edges, and a 2 × 2 hole picked at five,
        // gave these triangles. Picked at 6-10, Rhino's square took the other diagonal.
        let square = grid(3, 3, &[(1, 1)], false);
        for (a, b) in [(5, 6), (10, 9), (9, 5)] {
            let m = square.with_hole_filled(a, b).unwrap();
            let rhino = [vec![(1, 1), (1, 2), (2, 1)], vec![(1, 2), (2, 1), (2, 2)]];
            assert_eq!(triangles(&m, 8), rhino, "edge {a}-{b}");
        }
        let big = grid(4, 4, &[(1, 1), (2, 1), (1, 2), (2, 2)], false);
        for (a, b) in [(6, 7), (8, 13), (18, 17), (16, 11), (7, 8)] {
            let m = big.with_hole_filled(a, b).unwrap();
            let rhino = RHINO_2X2.map(|t| t.to_vec()).to_vec();
            assert_eq!(triangles(&m, 12), rhino, "edge {a}-{b}");
        }
    }

    const RHINO_2X2: [[(i64, i64); 3]; 6] = [
        [(1, 1), (1, 2), (2, 1)],
        [(1, 2), (1, 3), (2, 3)],
        [(1, 2), (2, 1), (3, 2)],
        [(1, 2), (2, 3), (3, 2)],
        [(2, 1), (3, 1), (3, 2)],
        [(2, 3), (3, 2), (3, 3)],
    ];

    #[test]
    fn fill_mesh_holes_lays_rhinos_triangles_where_corners_tie() {
        // The testing stream's case (#946): Rhino 8's FillMeshHoles on a 10 × 10 grid without
        // the face at (5, 5) and the four at (2..4, 2..4), each hole's triangles by grid point.
        let skip = [(5, 5), (2, 2), (3, 2), (2, 3), (3, 3)];
        let (m, holes) = grid(10, 10, &skip, false).with_holes_filled();
        assert_eq!(holes, 3, "the outer border too");
        let all = triangles(&m, 95);
        let within = |lo: i64, hi: i64| -> Vec<Vec<(i64, i64)>> {
            let inside = |&(i, j): &(i64, i64)| (lo..=hi).contains(&i) && (lo..=hi).contains(&j);
            all.iter()
                .filter(|t| t.iter().all(inside))
                .cloned()
                .collect()
        };
        let square = [vec![(5, 5), (5, 6), (6, 5)], vec![(5, 6), (6, 5), (6, 6)]];
        assert_eq!(within(5, 6), square);
        let big = RHINO_2X2.map(|t| t.map(|(i, j)| (i + 1, j + 1)).to_vec());
        assert_eq!(within(2, 4), big);
    }

    #[test]
    fn a_hexagons_triangles_are_rhinos_from_each_edge() {
        // Rhino 8 on a ring of six quads round a regular hexagon at x = 1120, its points stored in
        // single precision as Rhino stores them (#946): the same four triangles from each edge
        // picked, by the hexagon's corners.
        #[allow(clippy::cast_possible_truncation)]
        let point = |r: f64, k: u32| {
            let t = f64::from(k) * std::f64::consts::FRAC_PI_3;
            let single = |v: f64| f64::from(v as f32);
            [single(1120.0 + r * t.cos()), single(r * t.sin()), 0.0]
        };
        let points: Vec<Point> = (0..12)
            .map(|k| point(1.0 + f64::from(k / 6), k % 6))
            .collect();
        let faces: Vec<Vec<u32>> = (0..6)
            .map(|k| vec![k, 6 + k, 6 + (k + 1) % 6, (k + 1) % 6])
            .collect();
        let ring = Mesh::new(points.clone(), &faces).unwrap();
        for k in 0..3 {
            let m = ring.with_hole_filled(k, k + 1).unwrap();
            let corner = |v: &u32| points.iter().position(|&p| p == m.vertices()[*v as usize]);
            let mut got: Vec<Vec<usize>> = m
                .faces()
                .skip(6)
                .map(|f| {
                    let mut t: Vec<usize> = f.iter().filter_map(corner).collect();
                    t.sort_unstable();
                    t
                })
                .collect();
            got.sort();
            assert_eq!(
                got,
                [[0, 1, 5], [1, 2, 5], [2, 3, 4], [2, 4, 5]],
                "edge {k}"
            );
        }
    }

    #[test]
    fn fill_mesh_holes_numbers_each_filling_from_its_first_open_edge() {
        // Rhino 8's FillMeshHoles on a 4 × 4 grid with an L-shaped hole: the outer border's copies
        // first, from 0 towards 1, then the hole's from 6 towards 7.
        let (m, holes) = grid(4, 4, &[(1, 1), (2, 1), (1, 2)], false).with_holes_filled();
        assert_eq!((holes, m.vertex_count(), m.face_count()), (2, 49, 33));
        let copies: Vec<(i64, i64)> = m.vertices()[25..].iter().map(|&p| at(p)).collect();
        let outer = [
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 0),
            (4, 0),
            (4, 1),
            (4, 2),
            (4, 3),
            (4, 4),
            (3, 4),
            (2, 4),
            (1, 4),
            (0, 4),
            (0, 3),
            (0, 2),
            (0, 1),
        ];
        let hole = [
            (1, 1),
            (2, 1),
            (3, 1),
            (3, 2),
            (2, 2),
            (2, 3),
            (1, 3),
            (1, 2),
        ];
        assert_eq!(copies, [&outer[..], &hole[..]].concat());
        assert!(m.is_closed());
    }

    #[test]
    fn join_mesh_off_gives_the_filling_alone_with_rhinos_extra_point() {
        // Rhino 8: 5 points, the last a repeat of the first that no face uses, and 2 faces.
        let holed = grid(3, 3, &[(1, 1)], false);
        let alone = holed.hole_filling_mesh(5, 6).unwrap();
        assert_eq!((alone.vertex_count(), alone.face_count()), (5, 2));
        let points: Vec<(i64, i64)> = alone.vertices().iter().map(|&p| at(p)).collect();
        assert_eq!(points, [(1, 1), (2, 1), (2, 2), (1, 2), (1, 1)]);
        assert!(alone.faces().all(|f| !f.contains(&4)));
        assert!(up(&alone, 0) > 0.0 && up(&alone, 1) > 0.0);
        assert!(holed.hole_filling_mesh(1, 5).is_none());
    }
}
