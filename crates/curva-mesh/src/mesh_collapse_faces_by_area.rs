//! CollapseMeshFacesByArea: each face whose area lies in a band is collapsed. The faces are chosen
//! once, from the mesh as it was, and taken in their order, as Rhino 8 does (curva3d/curva#1297).
//!
//! Measured in Rhino 8 on 12 December 2026, headless, through `Mesh.CollapseFacesByArea(lessThanArea,
//! greaterThanArea)`, which the command's two values feed. The prompt wording is **to confirm on
//! screen**.
//!
//! - **Upper bound, inclusive:** a face is collapsed when its area is at most `lessThanArea`. Faces of
//!   exactly 0.125, 0.5 and 1.0 went at those values.
//! - **Lower bound, strict:** with `greaterThanArea` 0.125 a face of exactly 0.125 stayed. Rhino is not
//!   consistent at that edge: with `greaterThanArea` 0.0625 a face of exactly 0.0625 was collapsed.
//!   Curva keeps the bound strict; that case differs from Rhino and is flagged for the owner.
//! - **No floor at 0:** `greaterThanArea` 0 leaves the lower side open. A band that is empty (a lower
//!   value above the upper one) collapses nothing, and so does a `lessThanArea` of zero or less.
//! - **How a face goes:** see `mesh_collapse_common.rs`. A face that shares no point goes with its
//!   points; a neighbouring quad that loses one corner stays as a triangle.
//! - **The count** is the faces that went, one fewer when nothing is left of faces that shared points
//!   (Rhino returned 5 for the six-triangle strip).
//! - **Every face qualifying:** Rhino leaves an empty mesh and prints "Output mesh is invalid.".
//!   Curva returns no mesh (`None`).

use crate::mesh_collapse_common::with_faces_closed;
use crate::triangulate::newell_normal;
use crate::{Mesh, Point};

impl Mesh {
    /// The mesh with each face whose area is above `greater_than` and at most `less_than` collapsed,
    /// and the number of faces collapsed. `None` when
    /// no face is left. See the module notes.
    #[must_use]
    // CUSTOM MESH OPERATION: collapse-mesh-faces-by-area
    pub fn with_faces_collapsed_by_area(
        &self,
        less_than: f64,
        greater_than: f64,
    ) -> (Option<Self>, usize) {
        with_faces_closed(self, |points| {
            let area = polygon_area(points);
            area > greater_than && area <= less_than
        })
    }
}

/// The area of a face given by its corner points, as [`Mesh::area`] measures it.
fn polygon_area(points: &[Point]) -> f64 {
    let n = newell_normal(points);
    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
}

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    /// The area of face `face`, measured as [`Mesh::area`] measures each face.
    fn face_area(mesh: &Mesh, face: usize) -> f64 {
        let points: Vec<Point> = mesh
            .face(face)
            .iter()
            .map(|&v| mesh.vertices()[v as usize])
            .collect();
        super::polygon_area(&points)
    }

    /// The mesh left, which these tests expect to be there.
    fn left((mesh, n): (Option<Mesh>, usize)) -> (Mesh, usize) {
        (mesh.expect("a mesh is left"), n)
    }

    /// Right triangles with the given legs, each 50 apart along x, so no two share a point.
    fn triangles(legs: &[(f64, f64)]) -> Mesh {
        let mut points: Vec<Point> = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for (i, &(a, b)) in legs.iter().enumerate() {
            let ox = i as f64 * 50.0;
            let k = points.len() as u32;
            points.extend([[ox, 0.0, 0.0], [ox + a, 0.0, 0.0], [ox, b, 0.0]]);
            faces.push(vec![k, k + 1, k + 2]);
        }
        Mesh::new(points, &faces[..]).unwrap()
    }

    /// Six triangles in a strip: areas 0.5, 0.5, 1, 1, 2 and 2.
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

    /// Areas 0.01, 0.1, 1, 10 and 100.
    const FIVE: [(f64, f64); 5] = [(0.2, 0.1), (0.4, 0.5), (2.0, 1.0), (4.0, 5.0), (20.0, 10.0)];

    /// Areas 0.0625, 0.125, 0.5, 1, 10 and 100, all exact in binary.
    const SIX: [(f64, f64); 6] = [
        (0.25, 0.5),
        (0.5, 0.5),
        (1.0, 1.0),
        (2.0, 1.0),
        (4.0, 5.0),
        (20.0, 10.0),
    ];

    /// The face areas of `mesh`, sorted, to nine decimals.
    fn areas(mesh: &Mesh) -> Vec<f64> {
        let mut out: Vec<f64> = (0..mesh.face_count())
            .map(|f| (face_area(mesh, f) * 1e9).round() / 1e9)
            .collect();
        out.sort_by(f64::total_cmp);
        out
    }

    #[test]
    fn faces_at_most_the_less_than_area_collapse_and_larger_ones_stay() {
        // Rhino 8, less 0.125 and greater 0: the faces of 0.0625 and 0.125 collapsed; 2 returned.
        let (mesh, n) = left(triangles(&SIX).with_faces_collapsed_by_area(0.125, 0.0));
        assert_eq!(n, 2);
        assert_eq!(areas(&mesh), vec![0.5, 1.0, 10.0, 100.0]);
    }

    #[test]
    fn lone_faces_go_with_their_points() {
        // Rhino 8, less 0.5 and greater 0 on the five triangles: 2 returned, 3 faces and 9 points left.
        let (mesh, n) = left(triangles(&FIVE).with_faces_collapsed_by_area(0.5, 0.0));
        assert_eq!(n, 2);
        assert_eq!(mesh.face_count(), 3);
        assert_eq!(mesh.vertex_count(), 9);
        assert_eq!(areas(&mesh), vec![1.0, 10.0, 100.0]);
    }

    #[test]
    fn a_face_exactly_at_the_less_than_value_collapses() {
        // Rhino 8, less 1.0 and greater 0 on the five triangles: 3 returned, 2 faces and 6 points left.
        let (mesh, n) = left(triangles(&FIVE).with_faces_collapsed_by_area(1.0, 0.0));
        assert_eq!(n, 3);
        assert_eq!(mesh.face_count(), 2);
        assert_eq!(mesh.vertex_count(), 6);
        assert_eq!(areas(&mesh), vec![10.0, 100.0]);
    }

    #[test]
    fn the_greater_than_value_is_a_strict_floor() {
        // Rhino 8, less 1.0 and greater 0.125: the faces of 0.5 and 1.0 collapsed; 2 returned. The
        // face of exactly 0.125 stayed.
        let (mesh, n) = left(triangles(&SIX).with_faces_collapsed_by_area(1.0, 0.125));
        assert_eq!(n, 2);
        assert_eq!(areas(&mesh), vec![0.0625, 0.125, 10.0, 100.0]);
    }

    #[test]
    fn an_empty_band_collapses_nothing() {
        // Rhino 8, less 0.125 and greater 0.125: nothing collapsed.
        let (mesh, n) = left(triangles(&SIX).with_faces_collapsed_by_area(0.125, 0.125));
        assert_eq!(n, 0);
        assert_eq!(mesh.face_count(), 6);
    }

    #[test]
    fn a_zero_or_negative_upper_bound_collapses_nothing() {
        // Rhino 8, on the five triangles: less 0 with greater 0, and less -1 with greater 0, both
        // collapsed nothing.
        for less in [0.0, -1.0] {
            let (mesh, n) = left(triangles(&FIVE).with_faces_collapsed_by_area(less, 0.0));
            assert_eq!(n, 0);
            assert_eq!(mesh.face_count(), 5);
        }
    }

    #[test]
    fn connected_faces_in_the_band_merge_into_their_last_corner() {
        // Rhino 8, less 0.6 on the strip: both 0.5 faces went; 4 faces and 6 points left,
        // areas are 1.0, 1.5, 2.0 and 2.0.
        let (mesh, n) = left(strip().with_faces_collapsed_by_area(0.6, 0.0));
        assert_eq!(n, 2);
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (4, 6));
        assert_eq!(areas(&mesh), vec![1.0, 1.5, 2.0, 2.0]);
    }

    #[test]
    fn a_band_that_takes_every_connected_face_leaves_no_mesh() {
        // Rhino 8, less 1e9 on the strip: returned 5 and left an empty mesh ("Output mesh is invalid.").
        // Curva returns no mesh, with the last face not counted.
        let (mesh, n) = strip().with_faces_collapsed_by_area(1e9, 0.0);
        assert_eq!((mesh, n), (None, 5));
    }

    #[test]
    fn when_every_face_qualifies_no_mesh_is_left() {
        // Rhino 8 collapsed all five triangles (less 1e9) and left an empty mesh, printing "Output
        // mesh is invalid.": Curva returns no mesh, and all five are counted.
        let (mesh, n) = triangles(&FIVE).with_faces_collapsed_by_area(1e9, 0.0);
        assert_eq!((mesh, n), (None, 5));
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
    fn a_small_quad_among_quads_leaves_its_neighbours() {
        // Rhino 8 (curva3d/curva#1278), smaller than 1.5 on a 3 x 3 grid with a 1 x 1 middle cell: the
        // middle cell goes and 8 faces stay, some as triangles.
        let lines = [0.0, 4.0, 5.0, 9.0];
        let (mesh, n) = left(grid(&lines, &lines).with_faces_collapsed_by_area(1.5, 0.0));
        assert_eq!((n, mesh.face_count()), (1, 8));
        assert_eq!(mesh.faces().filter(|f| f.len() == 3).count(), 2);
    }

    #[test]
    fn faces_that_only_become_small_on_the_way_stay() {
        // Rhino 8 (curva3d/curva#1297): a jittered 4 x 4 grid with one face under the limit. Its
        // collapse leaves neighbours that would pass, and they stay: 1 returned, 15 faces left.
        #[rustfmt::skip]
        let points: [[f64; 2]; 25] = [
            [0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [30.0, 0.0], [40.0, 0.0],
            [0.0, 10.0], [12.755, 12.064], [19.365, 8.071], [30.09, 9.239], [40.0, 10.0],
            [0.0, 20.0], [12.27, 18.427], [19.813, 20.667], [33.265, 20.037], [40.0, 20.0],
            [0.0, 30.0], [8.255, 32.046], [20.947, 28.004], [33.278, 33.862], [40.0, 30.0],
            [0.0, 40.0], [10.0, 40.0], [20.0, 40.0], [30.0, 40.0], [40.0, 40.0],
        ];
        let points: Vec<Point> = points.iter().map(|p| [p[0], p[1], 0.0]).collect();
        let faces: Vec<Vec<u32>> = (0..4)
            .flat_map(|j| (0..4).map(move |i| j * 5 + i))
            .map(|a| vec![a, a + 1, a + 6, a + 5])
            .collect();
        let mesh = Mesh::new(points, &faces[..]).unwrap();
        let (mesh, n) = left(mesh.with_faces_collapsed_by_area(64.301, 0.0));
        assert_eq!((n, mesh.face_count()), (1, 15));
    }
}
