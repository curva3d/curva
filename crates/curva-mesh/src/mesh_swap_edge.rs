//! Rhino 8's SwapMeshEdge, as measured on 5 December 2026 (#847): the edge between two triangles
//! gives way to the one between their other corners.
//!
//! - **Which edges:** an edge used by exactly two faces, both triangles, which share its two points
//!   (it is welded) and run along it opposite ways. Rhino refused a naked edge, a triangle beside
//!   a quad, two quads, an unwelded edge and two faces that disagree. It swapped a pair whose
//!   outline is not convex, though one of the new triangles then faces the other way.
//! - **The faces** keep their places in the list. Each runs along the edge from one of its points
//!   to the other and has a far corner of its own; it becomes that second point, its own far
//!   corner, then the other face's far corner.
//! - **Normals** stay as they were: Rhino does not work them out again.

use crate::Mesh;
use crate::check::{EdgeUse, Topology};
use crate::mesh::NewCorner;

/// A triangle's side of an edge: its corners where the edge starts and ends, and its far corner,
/// as places in [`Mesh::corners`].
#[derive(Clone, Copy)]
struct Side {
    start: usize,
    end: usize,
    far: usize,
}

impl Mesh {
    /// The edge between points `a` and `b` swapped for the one between the far corners of its two
    /// triangles, as Rhino's SwapMeshEdge (see the module notes). `None` when it is not an edge
    /// that Rhino swaps.
    // CUSTOM MESH OPERATION: swap-mesh-edge
    #[must_use]
    pub fn with_edge_swapped(&self, a: u32, b: u32) -> Option<Self> {
        let topology = Topology::of(self);
        let place = |v: u32| topology.place.get(v as usize).copied();
        let (pa, pb) = (place(a)?, place(b)?);
        let uses = topology.edges.get(&(pa.min(pb), pa.max(pb)))?;
        let &[one, other] = uses.as_slice() else {
            return None;
        };
        let (f, g) = (self.side(one)?, self.side(other)?);
        let at = |c: usize| self.corners()[c];
        // Welded, and run along opposite ways.
        let agree = one.face != other.face && at(f.start) == at(g.end) && at(f.end) == at(g.start);
        // Curva's own: far corners at one place would make faces without area.
        if !agree || place(at(f.far)) == place(at(g.far)) {
            return None;
        }
        let corner = |c: usize| NewCorner {
            vertex: at(c),
            from: c,
            flip: false,
        };
        let mut faces = self.own_faces();
        faces[one.face] = vec![corner(f.end), corner(f.far), corner(g.far)];
        faces[other.face] = vec![corner(g.end), corner(g.far), corner(f.far)];
        Some(self.rebuilt(&self.all_vertices(), &faces))
    }

    /// The side of `edge` in its face; `None` unless that face is a triangle.
    fn side(&self, edge: EdgeUse) -> Option<Side> {
        let range = self.face_range(edge.face);
        (range.len() == 3).then(|| Side {
            start: range.start + edge.corner,
            end: range.start + (edge.corner + 1) % 3,
            far: range.start + (edge.corner + 2) % 3,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attribute, Mesh, Point};

    /// The square measured in Rhino, nudged so that its two diagonals differ.
    const SQUARE: [Point; 4] = [
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.2, 1.9, 0.0],
        [-0.1, 2.1, 0.0],
    ];

    fn mesh(points: &[Point], faces: &[&[u32]]) -> Mesh {
        let faces: Vec<Vec<u32>> = faces.iter().map(|f| f.to_vec()).collect();
        Mesh::new(points.to_vec(), &faces)
            .unwrap()
            .with_rebuilt_normals()
    }

    fn faces(m: &Mesh) -> Vec<Vec<u32>> {
        m.faces().map(<[u32]>::to_vec).collect()
    }

    #[test]
    fn two_triangles_swap_as_in_rhino() {
        // Measured in Rhino 8: the faces before, the edge picked, the faces after.
        let measured = [
            ([[0, 1, 2], [0, 2, 3]], (0, 2), [[0, 1, 3], [2, 3, 1]]),
            ([[2, 3, 0], [1, 2, 0]], (0, 2), [[2, 3, 1], [0, 1, 3]]),
            ([[1, 2, 0], [3, 0, 2]], (2, 0), [[0, 1, 3], [2, 3, 1]]),
        ];
        for (before, (a, b), after) in measured {
            let m = mesh(&SQUARE, &[&before[0], &before[1]]);
            let swapped = m.with_edge_swapped(a, b).unwrap();
            assert_eq!(faces(&swapped), after.map(|f| f.to_vec()));
            assert_eq!(swapped.vertices(), m.vertices());
        }
    }

    #[test]
    fn normals_stay_as_they_were_as_in_rhino() {
        let mut points = SQUARE;
        points[2][2] = 0.8;
        let m = mesh(&points, &[&[0, 1, 2], &[0, 2, 3]]);
        let swapped = m.with_edge_swapped(0, 2).unwrap();
        assert_eq!(faces(&swapped), [[0, 1, 3], [2, 3, 1]]);
        assert_eq!(swapped.normals(), m.normals());
        // Rhino 8's normals, the same before the swap and after.
        let rhino = [
            [-0.1702, -0.2084, 0.9631],
            [0.0, -0.3881, 0.9216],
            [-0.1702, -0.2084, 0.9631],
            [-0.3297, -0.0157, 0.9440],
        ];
        let Attribute::PerVertex(normals) = swapped.normals() else {
            panic!("one normal per point")
        };
        for (n, r) in normals.iter().zip(rhino) {
            assert!((0..3).all(|i| (n[i] - r[i]).abs() < 1e-4), "{n:?}");
        }
    }

    #[test]
    fn a_pair_that_is_not_convex_still_swaps_as_in_rhino() {
        let dart = [
            [0.0, 0.0, 0.0],
            [2.0, -1.0, 0.0],
            [0.5, 0.0, 0.0],
            [2.0, 1.0, 0.0],
        ];
        let m = mesh(&dart, &[&[0, 1, 2], &[0, 2, 3]]);
        assert_eq!(
            faces(&m.with_edge_swapped(0, 2).unwrap()),
            [[0, 1, 3], [2, 3, 1]]
        );
    }

    #[test]
    fn other_edges_are_refused_as_in_rhino() {
        // Rhino 8's `SwapEdge`, which gave SwapMeshEdge's faces wherever both were tried, refused
        // each of these.
        let two = mesh(&SQUARE, &[&[0, 1, 2], &[0, 2, 3]]);
        assert!(two.with_edge_swapped(0, 1).is_none(), "a naked edge");
        let mut five = SQUARE.to_vec();
        five.push([1.1, 3.5, 0.0]);
        let quad = mesh(&five, &[&[0, 1, 2], &[0, 2, 4, 3]]);
        assert!(
            quad.with_edge_swapped(0, 2).is_none(),
            "a triangle beside a quad"
        );
        let six = [
            [0.0, 0.0, 0.0],
            [1.1, 0.05, 0.0],
            [2.2, 0.1, 0.0],
            [0.05, 1.0, 0.0],
            [1.0, 1.1, 0.0],
            [2.1, 1.05, 0.0],
        ];
        let quads = mesh(&six, &[&[0, 1, 4, 3], &[1, 2, 5, 4]]);
        assert!(quads.with_edge_swapped(1, 4).is_none(), "two quads");
        let apart = [
            SQUARE[0], SQUARE[1], SQUARE[2], SQUARE[0], SQUARE[2], SQUARE[3],
        ];
        let unwelded = mesh(&apart, &[&[0, 1, 2], &[3, 4, 5]]);
        assert!(
            unwelded.with_edge_swapped(0, 2).is_none(),
            "an unwelded edge"
        );
        let disagree = mesh(&SQUARE, &[&[0, 1, 2], &[0, 3, 2]]);
        assert!(
            disagree.with_edge_swapped(0, 2).is_none(),
            "faces that disagree"
        );
        // Curva's own: both far corners are one point.
        let doubled = mesh(&SQUARE, &[&[0, 1, 2], &[1, 0, 2]]);
        assert!(
            doubled.with_edge_swapped(0, 1).is_none(),
            "one face both ways"
        );
    }
}
