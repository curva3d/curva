//! CollapseMeshFacesByEdgeLength: Rhino 8 collapses the edges that pass the length test, not whole
//! faces (worked out on 15 December 2026, headless, through `Mesh.CollapseFacesByEdgeLength`).
//!
//! - **Order:** the mesh's edges by their point numbers, each tried once.
//! - **Which point stays:** the lower numbered one, unless only the other is on the border. It does
//!   not move.
//! - **Shorter than:** at most the length, measured when the edge is tried. Against Rhino this gave
//!   the same mesh on 126 of 128 jittered grids of quads and triangles.
//! - **Longer than:** at least the length, measured before anything moves. A known difference: the
//!   same mesh as Rhino on about 70 of 100 jittered grids.
//! - **Faces:** a face that loses a corner stays as a triangle; with fewer than three it goes.
//! - **The count** is the edges collapsed.

use crate::mesh_collapse_common::with_points_joined;
use crate::{Mesh, Point};
use std::collections::BTreeSet;

impl Mesh {
    /// The mesh with the edges collapsed that are at most `edge_length` long (or, when
    /// `greater_than`, at least that long), and the number of edges collapsed. `None` when no face
    /// is left. See the module notes.
    #[must_use]
    // CUSTOM MESH OPERATION: collapse-mesh-faces-by-edge-length
    pub fn with_faces_collapsed_by_edge_length(
        &self,
        greater_than: bool,
        edge_length: f64,
    ) -> (Option<Self>, usize) {
        let mut joining = Joining::of(self);
        // The edges in the order of their point numbers, each tried once.
        let edges: BTreeSet<(u32, u32)> = self
            .faces()
            .flat_map(|f| (0..f.len()).map(move |i| pair(f[i], f[(i + 1) % f.len()])))
            .collect();
        let points = self.vertices();
        let mut collapsed = 0;
        for (first, second) in edges {
            let (a, b) = (joining.now(first), joining.now(second));
            if a == b || joining.uses(a, b) == 0 {
                continue;
            }
            // The longer edges are picked by their lengths at the start, the shorter ones by
            // their lengths now.
            let passes = if greater_than {
                distance(points[first as usize], points[second as usize]) >= edge_length
            } else {
                distance(points[a as usize], points[b as usize]) <= edge_length
            };
            if !passes {
                continue;
            }
            let (mut stays, mut goes) = pair(a, b);
            if joining.on_border(goes) && !joining.on_border(stays) {
                std::mem::swap(&mut stays, &mut goes);
            }
            joining.join(goes, stays);
            collapsed += 1;
        }
        let place: Vec<u32> = (0..self.vertex_count() as u32)
            .map(|v| joining.now(v))
            .collect();
        let mesh = with_points_joined(self, &place);
        ((mesh.face_count() > 0).then_some(mesh), collapsed)
    }
}

/// The faces of a mesh while its points are joined one edge at a time.
struct Joining {
    /// Each face's points now; empty once the face has gone.
    faces: Vec<Vec<u32>>,
    /// The faces at each point.
    at: Vec<Vec<usize>>,
    /// The point each point has joined, itself while it has not.
    joined: Vec<u32>,
}

impl Joining {
    fn of(mesh: &Mesh) -> Self {
        let faces: Vec<Vec<u32>> = mesh.faces().map(<[u32]>::to_vec).collect();
        let mut at = vec![Vec::new(); mesh.vertex_count()];
        for (k, face) in faces.iter().enumerate() {
            for &v in face {
                at[v as usize].push(k);
            }
        }
        let joined = (0..mesh.vertex_count() as u32).collect();
        Self { faces, at, joined }
    }

    /// The point that stands for `v` now.
    fn now(&self, mut v: u32) -> u32 {
        while self.joined[v as usize] != v {
            v = self.joined[v as usize];
        }
        v
    }

    /// How many faces have the edge from `a` to `b`.
    fn uses(&self, a: u32, b: u32) -> usize {
        self.at[a as usize]
            .iter()
            .filter(|&&k| {
                let f = &self.faces[k];
                (0..f.len()).any(|i| pair(f[i], f[(i + 1) % f.len()]) == pair(a, b))
            })
            .count()
    }

    /// Whether an edge at `v` has only one face.
    fn on_border(&self, v: u32) -> bool {
        self.at[v as usize].iter().any(|&k| {
            let f = &self.faces[k];
            (0..f.len()).any(|i| {
                let (a, b) = (f[i], f[(i + 1) % f.len()]);
                (a == v || b == v) && self.uses(a, b) == 1
            })
        })
    }

    /// Joins point `goes` to point `stays`.
    fn join(&mut self, goes: u32, stays: u32) {
        self.joined[goes as usize] = stays;
        for k in std::mem::take(&mut self.at[goes as usize]) {
            let mut face = std::mem::take(&mut self.faces[k]);
            for v in &mut face {
                if *v == goes {
                    *v = stays;
                }
            }
            face.dedup();
            if face.len() > 1 && face.first() == face.last() {
                face.pop();
            }
            let twice = (1..face.len()).any(|i| face[..i].contains(&face[i]));
            if face.len() >= 3 && !twice {
                if !self.at[stays as usize].contains(&k) {
                    self.at[stays as usize].push(k);
                }
                self.faces[k] = face;
            }
        }
    }
}

/// An edge by its two points, the lower number first.
fn pair(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// The distance between two points.
fn distance(a: Point, b: Point) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    /// The mesh left, which these tests expect to be there.
    fn left((mesh, n): (Option<Mesh>, usize)) -> (Mesh, usize) {
        (mesh.expect("a mesh is left"), n)
    }

    /// A triangle with sides `a` (point 0 to 1), `b` (point 0 to 2) and `c` (point 1 to 2), placed
    /// `off` along x.
    fn sides_points(a: f64, b: f64, c: f64, off: f64) -> [Point; 3] {
        let x = (a * a + b * b - c * c) / (2.0 * a);
        let y = (b * b - x * x).sqrt();
        [[off, 0.0, 0.0], [off + a, 0.0, 0.0], [off + x, y, 0.0]]
    }

    /// Triangles with the given sides, each 100 apart along x, so no two share a point.
    fn triangles(sides: &[(f64, f64, f64)]) -> Mesh {
        let mut points: Vec<Point> = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for (k, &(a, b, c)) in sides.iter().enumerate() {
            let i = points.len() as u32;
            points.extend(sides_points(a, b, c, 100.0 * k as f64));
            faces.push(vec![i, i + 1, i + 2]);
        }
        Mesh::new(points, &faces[..]).unwrap()
    }

    /// Sides 1, 1 and 1.5: shortest 1.0, longest 1.5.
    const A: (f64, f64, f64) = (1.0, 1.0, 1.5);
    /// Sides 3, 4 and 5: shortest 3.0, longest 5.0.
    const C: (f64, f64, f64) = (3.0, 4.0, 5.0);

    #[test]
    fn a_lone_face_with_a_short_enough_edge_goes_with_its_points() {
        // Rhino 8, less 1.2 on [A, C]: A collapsed; 1 face and 3 points left.
        let (mesh, n) = left(triangles(&[A, C]).with_faces_collapsed_by_edge_length(false, 1.2));
        assert_eq!(n, 1);
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.vertex_count(), 3);
    }

    #[test]
    fn the_less_than_bound_includes_equal_lengths() {
        // Rhino 8, less 1.0 on [A, A, C]: both A (shortest edge exactly 1.0) went; C stayed; 3 points left.
        let (mesh, _) = left(triangles(&[A, A, C]).with_faces_collapsed_by_edge_length(false, 1.0));
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.vertex_count(), 3);
    }

    #[test]
    fn the_greater_than_bound_includes_equal_lengths() {
        // Rhino 8, greater 5.0 on [C, A]: C (longest edge exactly 5.0) went; A stayed; 3 points left.
        let (mesh, _) = left(triangles(&[C, A]).with_faces_collapsed_by_edge_length(true, 5.0));
        assert_eq!(mesh.face_count(), 1);
        assert_eq!(mesh.vertex_count(), 3);
    }

    /// Six triangles in a strip: 1 x 1, 2 x 1 and 4 x 1 squares, each split along a diagonal.
    fn strip() -> Mesh {
        let points: Vec<Point> = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [7.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [3.0, 1.0, 0.0],
            [7.0, 1.0, 0.0],
        ];
        let faces: Vec<Vec<u32>> = vec![
            vec![0, 1, 5],
            vec![0, 5, 4],
            vec![1, 2, 6],
            vec![1, 6, 5],
            vec![2, 3, 7],
            vec![2, 7, 6],
        ];
        Mesh::new(points, &faces[..]).unwrap()
    }

    #[test]
    fn connected_faces_on_the_strip_at_the_less_than_length() {
        // Rhino 8, less 1.2 on the strip: the triangle (0,0), (3,0), (1,1) is left.
        let (mesh, _) = left(strip().with_faces_collapsed_by_edge_length(false, 1.2));
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (1, 3));
        let corners: Vec<Point> = mesh
            .face(0)
            .iter()
            .map(|&v| mesh.vertices()[v as usize])
            .collect();
        assert_eq!(
            corners,
            vec![[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [1.0, 1.0, 0.0]]
        );
    }

    #[test]
    fn connected_faces_on_the_strip_at_the_greater_than_length() {
        // Rhino 8, greater 2.5 on the strip: returned 3, with 3 faces and 5 points left, on the same
        // points as Rhino's. The two 4.12-long faces went, and the face that then repeated a point too.
        let (mesh, n) = left(strip().with_faces_collapsed_by_edge_length(true, 2.5));
        assert_eq!(n, 3);
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (3, 5));
    }

    #[test]
    fn a_mesh_that_would_be_empty_is_no_mesh() {
        // Rhino 8, less 1.2 on [A, A]: both went, leaving an empty mesh ("Output mesh is invalid.").
        // Curva returns no mesh; both faces are counted.
        let (mesh, n) = triangles(&[A, A]).with_faces_collapsed_by_edge_length(false, 1.2);
        assert_eq!((mesh, n), (None, 2));
    }

    #[test]
    fn zero_or_negative_less_than_collapses_nothing() {
        // Rhino 8, on two 3-4-5 triangles: less 0 and less -1 collapsed nothing.
        for less in [0.0, -1.0] {
            let (mesh, n) =
                left(triangles(&[C, C]).with_faces_collapsed_by_edge_length(false, less));
            assert_eq!(n, 0);
            assert_eq!(mesh.face_count(), 2);
        }
    }

    /// Quads on a grid of the given lines.
    fn grid(xs: &[f64], ys: &[f64]) -> Mesh {
        let points: Vec<Point> = ys
            .iter()
            .flat_map(|&y| xs.iter().map(move |&x| [x, y, 0.0]))
            .collect();
        let n = xs.len() as u32;
        let faces: Vec<Vec<u32>> = (0..ys.len() as u32 - 1)
            .flat_map(|j| (0..n - 1).map(move |i| j * n + i))
            .map(|a| vec![a, a + 1, a + n + 1, a + n])
            .collect();
        Mesh::new(points, &faces[..]).unwrap()
    }

    #[test]
    fn short_edges_between_quads_collapse() {
        // Rhino 8 (curva3d/curva#1278): the 3 x 3 grid with a 1 x 1 middle cell, shorter than 1.5,
        // leaves 4 quads on the lines 0, 4 and 9.
        let lines = [0.0, 4.0, 5.0, 9.0];
        let (mesh, _) = left(grid(&lines, &lines).with_faces_collapsed_by_edge_length(false, 1.5));
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (4, 9));
        assert!(mesh.vertices().iter().all(|p| p[0] != 5.0 && p[1] != 5.0));
    }

    #[test]
    fn long_edges_between_quads_collapse() {
        // Rhino 8 (curva3d/curva#1278): three quads 2, 10 and 2 wide, longer than 8, leave quads from
        // 0 to 2 and from 2 to 14; shorter than 1.5 empties the strip.
        let strip = grid(&[0.0, 2.0, 12.0, 14.0], &[0.0, 1.0]);
        let (mesh, _) = left(strip.with_faces_collapsed_by_edge_length(true, 8.0));
        assert_eq!(mesh.face_count(), 2);
        assert!(mesh.vertices().iter().all(|p| p[0] != 12.0));
        assert_eq!(
            strip.with_faces_collapsed_by_edge_length(false, 1.5).0,
            None
        );
    }
}
