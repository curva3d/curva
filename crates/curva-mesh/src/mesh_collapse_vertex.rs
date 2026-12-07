//! Rhino 8's CollapseMeshVertex, as measured on 5 December 2026 (#847): a point goes into one of
//! its neighbours, which stays where it was, and the faces change as CollapseMeshEdge changes them
//! with that neighbour staying.
//!
//! - **Which neighbour:** Rhino starts at the edge to the point's lowest-numbered neighbour (its
//!   lowest-numbered neighbour on the border, when the point is on the border) and goes round the
//!   point from that edge's first face. Where that face runs from the neighbour to the point, that
//!   neighbour is the one. Where it runs from the point to the neighbour, the one is the last
//!   neighbour reached going round that way: inside the mesh, the one just before coming back; on
//!   the border, the one on the other border edge.
//! - **The point always goes**, into a higher-numbered neighbour too and along the border, where
//!   CollapseMeshEdge keeps the lower-numbered end.
//! - **Refused** as CollapseMeshEdge refuses: a lone face, with Rhino's "Cannot collapse last mesh
//!   face."
//!
//! Curva numbers places by their first points, which orders them as Rhino numbers its topology
//! vertices, so the rule carries over to unwelded meshes; it was measured on welded ones. Edges
//! with more than two faces were not measured.

use crate::Mesh;
use crate::check::Topology;
use crate::mesh_collapse_edge::CollapseRefusal;

impl Mesh {
    /// Point `v` gone into the neighbour Rhino's CollapseMeshVertex picks (see the module notes),
    /// with each old point's new number, as [`Mesh::with_edge_collapsed`] gives them.
    ///
    /// # Errors
    /// When the point is on no edge, or the collapse cannot be done, saying why.
    // CUSTOM MESH OPERATION: collapse-mesh-vertex
    pub fn with_vertex_collapsed(
        &self,
        v: u32,
    ) -> Result<(Self, Vec<Option<u32>>), CollapseRefusal> {
        let topology = Topology::of(self);
        let &p = topology
            .place
            .get(v as usize)
            .ok_or(CollapseRefusal::NotAnEdge)?;
        let into = self
            .collapse_neighbour(&topology, p)
            .ok_or(CollapseRefusal::NotAnEdge)?;
        self.collapsed_into(&topology, into, p)
    }

    /// The neighbour of place `p` that Rhino's CollapseMeshVertex takes it into.
    fn collapse_neighbour(&self, topology: &Topology, p: u32) -> Option<u32> {
        let along = |q: u32| topology.edges.get(&(p.min(q), p.max(q)));
        // The edge to the lowest-numbered neighbour, on the border when the point is.
        let (_, start) = topology
            .edges
            .iter()
            .filter_map(|(&(x, y), uses)| {
                let inner = uses.len() == 2;
                (x == p)
                    .then_some((inner, y))
                    .or((y == p).then_some((inner, x)))
            })
            .min()?;
        let first = along(start)?.iter().min_by_key(|u| u.face)?;
        // A first face running from the neighbour to the point gives that neighbour.
        if first.forward == (start < p) {
            return Some(start);
        }
        // Otherwise the last neighbour going round the other way from it.
        let mut face = first.face;
        let mut last = start;
        for _ in 0..self.face_count() {
            let places: Vec<u32> = topology.face(self, face).collect();
            let k = places.iter().position(|&q| q == p)?;
            let before = places[(k + places.len() - 1) % places.len()];
            if before == start {
                break;
            }
            last = before;
            match along(before)?.iter().find(|u| u.face != face) {
                Some(u) => face = u.face,
                None => break,
            }
        }
        Some(last)
    }
}

#[cfg(test)]
mod tests {
    use crate::mesh_collapse_edge::tests::rhino_box;
    use crate::{Attribute, CollapseRefusal, Mesh, Point};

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

    /// `faces` written as Rhino printed them.
    fn listed(faces: &[&[u32]]) -> Vec<Vec<u32>> {
        faces.iter().map(|f| f.to_vec()).collect()
    }

    /// Point `v` of a mesh on `points` and `before` collapsed: the faces after, and where the
    /// neighbour it went into is now.
    fn collapsed(points: &[Point], before: &[Vec<u32>], v: u32) -> (Vec<Vec<u32>>, Mesh) {
        let mesh = Mesh::new(points.to_vec(), before).unwrap();
        let (after, number) = mesh.with_vertex_collapsed(v).unwrap();
        // The point goes, into a neighbour that stays where it was.
        let into = number[v as usize].unwrap();
        assert!(mesh.vertices().contains(&after.vertices()[into as usize]));
        assert_eq!(after.vertex_count(), mesh.vertex_count() - 1);
        (faces(&after), after)
    }

    #[test]
    fn a_point_goes_into_the_last_neighbour_round_it_as_in_rhino() {
        // Measured in Rhino 8 on the grid: inner point 5 went into 1, and with the faces listed
        // the other way round into 4; border point 1 went into 0.
        let (after, _) = collapsed(&GRID, &quads(), 5);
        let rhino: [&[u32]; 9] = [
            &[4, 0, 1],
            &[2, 5, 1],
            &[2, 3, 6, 5],
            &[4, 1, 8, 7],
            &[1, 5, 9, 8],
            &[5, 6, 10, 9],
            &[7, 8, 12, 11],
            &[8, 9, 13, 12],
            &[9, 10, 14, 13],
        ];
        assert_eq!(after, listed(&rhino));
        let reversed: Vec<Vec<u32>> = quads().into_iter().rev().collect();
        let (after, _) = collapsed(&GRID, &reversed, 5);
        let rhino: [&[u32]; 9] = [
            &[9, 10, 14, 13],
            &[8, 9, 13, 12],
            &[7, 8, 12, 11],
            &[5, 6, 10, 9],
            &[4, 5, 9, 8],
            &[8, 7, 4],
            &[2, 3, 6, 5],
            &[1, 2, 5, 4],
            &[0, 1, 4],
        ];
        assert_eq!(after, listed(&rhino));
        let (after, _) = collapsed(&GRID, &quads(), 1);
        let rhino: [&[u32]; 9] = [
            &[4, 3, 0],
            &[0, 1, 5, 4],
            &[1, 2, 6, 5],
            &[3, 4, 8, 7],
            &[4, 5, 9, 8],
            &[5, 6, 10, 9],
            &[7, 8, 12, 11],
            &[8, 9, 13, 12],
            &[9, 10, 14, 13],
        ];
        assert_eq!(after, listed(&rhino));
    }

    #[test]
    fn where_each_face_starts_and_how_far_points_are_do_not_matter_as_in_rhino() {
        // Measured in Rhino 8: each quad starting at its second corner, and point 1 moved far
        // off, still took point 5 into 1.
        let turned: Vec<Vec<u32>> = quads()
            .into_iter()
            .map(|mut q| {
                q.rotate_left(1);
                q
            })
            .collect();
        let (after, _) = collapsed(&GRID, &turned, 5);
        let rhino: [&[u32]; 9] = [
            &[4, 0, 1],
            &[2, 5, 1],
            &[3, 6, 5, 2],
            &[1, 8, 7, 4],
            &[5, 9, 8, 1],
            &[6, 10, 9, 5],
            &[8, 12, 11, 7],
            &[9, 13, 12, 8],
            &[10, 14, 13, 9],
        ];
        assert_eq!(after, listed(&rhino));
        let mut moved = GRID;
        moved[1] = [1.21, -0.5, 0.0];
        let (after, mesh) = collapsed(&moved, &quads(), 5);
        assert_eq!(after, collapsed(&GRID, &quads(), 5).0);
        assert_eq!(mesh.vertices()[1], [1.21, -0.5, 0.0]);
    }

    #[test]
    fn the_numbering_decides_as_in_rhino() {
        // Measured in Rhino 8: the grid numbered backwards, its middle point now 10, went into 9
        // (point 6 before), not into the one point 5 went into.
        let points: Vec<Point> = GRID.iter().rev().copied().collect();
        let backwards: Vec<Vec<u32>> = quads()
            .iter()
            .map(|q| q.iter().map(|&v| 15 - v).collect())
            .collect();
        let (after, _) = collapsed(&points, &backwards, 10);
        let rhino: [&[u32]; 9] = [
            &[14, 13, 9, 10],
            &[13, 12, 9],
            &[12, 11, 8, 9],
            &[10, 9, 6, 7],
            &[5, 6, 9],
            &[9, 8, 4, 5],
            &[7, 6, 2, 3],
            &[6, 5, 1, 2],
            &[5, 4, 0, 1],
        ];
        assert_eq!(after, listed(&rhino));
    }

    #[test]
    fn triangles_follow_the_same_rule_as_in_rhino() {
        // Measured in Rhino 8 on the grid split into triangles: along 0-5, point 5 went into 4;
        // along 1-4, into 1.
        let split = |a: bool| -> Vec<Vec<u32>> {
            quads()
                .iter()
                .flat_map(|q| {
                    if a {
                        [vec![q[0], q[1], q[2]], vec![q[0], q[2], q[3]]]
                    } else {
                        [vec![q[0], q[1], q[3]], vec![q[1], q[2], q[3]]]
                    }
                })
                .collect()
        };
        let (after, _) = collapsed(&GRID, &split(true), 5);
        let rhino: [&[u32]; 16] = [
            &[0, 1, 4],
            &[1, 2, 5],
            &[1, 5, 4],
            &[2, 3, 6],
            &[2, 6, 5],
            &[4, 8, 7],
            &[4, 5, 9],
            &[4, 9, 8],
            &[5, 6, 10],
            &[5, 10, 9],
            &[7, 8, 12],
            &[7, 12, 11],
            &[8, 9, 13],
            &[8, 13, 12],
            &[9, 10, 14],
            &[9, 14, 13],
        ];
        assert_eq!(after, listed(&rhino));
        let (after, _) = collapsed(&GRID, &split(false), 5);
        let rhino: [&[u32]; 16] = [
            &[0, 1, 4],
            &[2, 5, 1],
            &[2, 3, 5],
            &[3, 6, 5],
            &[4, 1, 7],
            &[1, 8, 7],
            &[1, 5, 8],
            &[5, 9, 8],
            &[5, 6, 9],
            &[6, 10, 9],
            &[7, 8, 11],
            &[8, 12, 11],
            &[8, 9, 12],
            &[9, 13, 12],
            &[9, 10, 13],
            &[10, 14, 13],
        ];
        assert_eq!(after, listed(&rhino));
    }

    #[test]
    fn the_point_goes_even_into_a_higher_numbered_neighbour_as_in_rhino() {
        // Predicted from the rule and measured in Rhino 8: corner 0 went into 4, both on the
        // border, where CollapseMeshEdge would keep 0.
        let (after, _) = collapsed(&GRID, &quads(), 0);
        let rhino: [&[u32]; 9] = [
            &[0, 4, 3],
            &[0, 1, 5, 4],
            &[1, 2, 6, 5],
            &[3, 4, 8, 7],
            &[4, 5, 9, 8],
            &[5, 6, 10, 9],
            &[7, 8, 12, 11],
            &[8, 9, 13, 12],
            &[9, 10, 14, 13],
        ];
        assert_eq!(after, listed(&rhino));
        // Points 0 and 5 swapping numbers: the middle point, now 0, went into 1.
        let mut points = GRID;
        points.swap(0, 5);
        let swapped: Vec<Vec<u32>> = quads()
            .iter()
            .map(|q| {
                q.iter()
                    .map(|&v| match v {
                        0 => 5,
                        5 => 0,
                        v => v,
                    })
                    .collect()
            })
            .collect();
        let (after, _) = collapsed(&points, &swapped, 0);
        let rhino: [&[u32]; 9] = [
            &[3, 4, 0],
            &[1, 5, 0],
            &[1, 2, 6, 5],
            &[3, 0, 8, 7],
            &[0, 5, 9, 8],
            &[5, 6, 10, 9],
            &[7, 8, 12, 11],
            &[8, 9, 13, 12],
            &[9, 10, 14, 13],
        ];
        assert_eq!(after, listed(&rhino));
    }

    #[test]
    fn the_first_face_on_the_first_edge_decides_as_in_rhino() {
        // Predicted from the rule and measured in Rhino 8: five triangles round point 3, the
        // ring numbered out of turn. The first face on edge 0-3 running from 3 to 0 took 3 into
        // 2, the ring point before 0; running from 0 to 3, into 0.
        let mut ring = vec![[0.0; 3]; 6];
        for (k, degrees) in [(0, 0.0), (4, 72.0), (1, 144.0), (5, 216.0), (2, 288.0_f64)] {
            let a = degrees.to_radians();
            ring[k] = [2.0 * a.cos(), 2.0 * a.sin(), 0.0];
        }
        let fan = |faces: [[u32; 3]; 5]| faces.iter().map(|f| f.to_vec()).collect::<Vec<_>>();
        let out = fan([[4, 1, 3], [3, 0, 4], [1, 5, 3], [0, 3, 2], [2, 3, 5]]);
        let (after, _) = collapsed(&ring, &out, 3);
        assert_eq!(after, listed(&[&[3, 1, 2], &[2, 0, 3], &[1, 4, 2]]));
        let back = fan([[0, 3, 2], [4, 1, 3], [3, 0, 4], [1, 5, 3], [2, 3, 5]]);
        let (after, _) = collapsed(&ring, &back, 3);
        assert_eq!(after, listed(&[&[3, 1, 0], &[1, 4, 0], &[2, 0, 4]]));
        // On the border the walk starts at the lowest border neighbour, 2, and ends at 3.
        let points = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.5, 1.0, 0.0],
            [0.5, -1.0, 0.0],
        ];
        let (after, _) = collapsed(&points, &[vec![1, 0, 2], vec![0, 1, 3]], 0);
        assert_eq!(after, listed(&[&[0, 2, 1]]));
    }

    #[test]
    fn unwelded_points_collapse_as_in_rhino() {
        // Measured in Rhino 8 on its own box, each side with points of its own, as predicted from
        // the rule before it ran. Each copy of a point, picked, gave the same.
        let m = rhino_box(2);
        let one_down = |after: &[Vec<u32>]| {
            let before = faces(&m);
            let pairs = after[4..].iter().zip(&before[4..]);
            pairs
                .flat_map(|(a, b)| a.iter().zip(b))
                .all(|(a, b)| a + 1 == *b)
        };
        // The bottom's middle (4, no copies) went into 1, as on a welded grid.
        let (out, _) = m.with_vertex_collapsed(4).unwrap();
        let bottom: [&[u32]; 4] = [&[3, 0, 1], &[2, 4, 1], &[3, 1, 6, 5], &[1, 4, 7, 6]];
        assert_eq!(faces(&out)[..4], listed(&bottom));
        assert!(one_down(&faces(&out)));
        // The bottom's front edge middle (7, copy 19 on the front) went into the middle (4); the
        // front's copy, in no face along the edge, moved there, so the box stays closed.
        for v in [7, 19] {
            let (out, _) = m.with_vertex_collapsed(v).unwrap();
            let bottom: [&[u32]; 4] = [&[0, 1, 4, 3], &[1, 2, 5, 4], &[6, 3, 4], &[5, 7, 4]];
            assert_eq!(faces(&out)[..4], listed(&bottom));
            assert!(one_down(&faces(&out)));
            let mut points = m.vertices().to_vec();
            points.remove(7);
            points[18] = [1.0, 1.0, 0.0];
            assert_eq!(out.vertices(), points);
            assert!(out.is_closed());
        }
        // Corner 6 (copies 18 on the front, 47 on the left) went into the front's point above it
        // (21): the bottom's copy stayed, moved up there, and each other copy went into its
        // side's copy of that point.
        let rhino: [&[u32]; 24] = [
            &[0, 1, 4, 3],
            &[1, 2, 5, 4],
            &[3, 4, 7, 6],
            &[4, 5, 8, 7],
            &[9, 10, 13, 12],
            &[10, 11, 14, 13],
            &[12, 13, 16, 15],
            &[13, 14, 17, 16],
            &[18, 21, 20],
            &[18, 19, 22, 21],
            &[20, 21, 24, 23],
            &[21, 22, 25, 24],
            &[26, 27, 30, 29],
            &[27, 28, 31, 30],
            &[29, 30, 33, 32],
            &[30, 31, 34, 33],
            &[35, 36, 39, 38],
            &[36, 37, 40, 39],
            &[38, 39, 42, 41],
            &[39, 40, 43, 42],
            &[44, 45, 47, 46],
            &[47, 45, 48],
            &[46, 47, 50, 49],
            &[47, 48, 51, 50],
        ];
        for v in [6, 18, 47] {
            let (out, _) = m.with_vertex_collapsed(v).unwrap();
            assert_eq!(faces(&out), listed(&rhino));
            let mut points = m.vertices().to_vec();
            points.remove(47);
            points.remove(18);
            points[6] = [0.0, 0.0, 1.0];
            assert_eq!(out.vertices(), points);
            assert!(out.is_closed());
        }
    }

    #[test]
    fn a_copy_in_a_face_off_the_edge_moves_as_in_rhino() {
        // Measured in Rhino 8: a 2 × 2 grid unwelded below the middle, point 9 a copy of point 1
        // that only the second face uses. Either copy went into 0, and the copy moved there.
        let mut points: Vec<Point> = (0..9)
            .map(|k| [f64::from(k % 3), f64::from(k / 3), 0.0])
            .collect();
        points.push([1.0, 0.0, 0.0]);
        let before = [[0, 1, 4, 3], [9, 2, 5, 4], [3, 4, 7, 6], [4, 5, 8, 7]].map(Vec::from);
        let m = Mesh::new(points, &before).unwrap();
        let rhino: [&[u32]; 4] = [&[3, 2, 0], &[8, 1, 4, 3], &[2, 3, 6, 5], &[3, 4, 7, 6]];
        for v in [1, 9] {
            let (out, _) = m.with_vertex_collapsed(v).unwrap();
            assert_eq!(faces(&out), listed(&rhino));
            assert_eq!(out.vertex_count(), 9);
            assert_eq!(out.vertices()[8], [0.0, 0.0, 0.0]);
        }
    }

    #[test]
    fn texture_coordinates_stay_with_their_points_as_in_rhino() {
        // Measured in Rhino 8 on the grid with a texture coordinate for each point: point 5 went
        // into 1, and every other point kept its own.
        let texture: Vec<[f64; 2]> = GRID.iter().map(|p| [p[0] / 4.0, p[1] / 4.0]).collect();
        let m = Mesh::new(GRID.to_vec(), &quads())
            .unwrap()
            .with_texture(Attribute::PerVertex(texture.clone()))
            .unwrap();
        let (out, _) = m.with_vertex_collapsed(5).unwrap();
        let Attribute::PerVertex(after) = out.texture() else {
            panic!("texture coordinates for each point")
        };
        let mut kept = texture;
        kept.remove(5);
        assert_eq!(after, &kept);
    }

    #[test]
    fn what_cannot_be_collapsed_is_refused() {
        // Rhino 8: "Cannot collapse last mesh face." for a lone triangle.
        let triangle = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let mesh = Mesh::new(triangle, &[vec![0, 1, 2]]).unwrap();
        assert_eq!(
            mesh.with_vertex_collapsed(0).unwrap_err(),
            CollapseRefusal::LastFace
        );
        let grid = Mesh::new(GRID.to_vec(), &quads()).unwrap();
        assert_eq!(
            grid.with_vertex_collapsed(99).unwrap_err(),
            CollapseRefusal::NotAnEdge
        );
        // A point no face uses is on no edge.
        let mut points = GRID.to_vec();
        points.push([9.0, 9.0, 0.0]);
        let loose = Mesh::new(points, &quads()).unwrap();
        assert_eq!(
            loose.with_vertex_collapsed(16).unwrap_err(),
            CollapseRefusal::NotAnEdge
        );
    }
}
