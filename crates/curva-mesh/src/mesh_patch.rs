//! MeshPatch, for a planar outer boundary: the Delaunay triangulation of the boundary's polygon, with
//! the boundary's corners as its vertices. Ear clipping gives a triangulation; Lawson's flips make it
//! Delaunay.
//!
//! Measured in Rhino 8 on 12 December 2026, headless, through `Mesh.CreatePatch(outerBoundary,
//! angleToleranceRadians, pullbackSurface, innerBoundaryCurves, innerBothSideCurves, innerPoints,
//! trimback, divisions)` with only the outer boundary given. The command's prompts and defaults are
//! **to confirm on screen**.
//!
//! - **Triangulation:** a pentagon, an L-shape, a kite and two irregular hexagons came out Delaunay (no
//!   triangle's circle held another corner). The pentagon, L-shape and kite triangles are the ones tested
//!   here.
//! - **Square:** two triangles. All four corners lie on one circle, so the diagonal is a tie. Rhino took
//!   the diagonal from corner 1 to corner 3 for a counter-clockwise square and from corner 0 to corner 2 for
//!   a clockwise one. This module breaks the tie by ear clipping, so the square's diagonal may differ.
//! - **Faces:** they follow the boundary's direction: counter-clockwise faces for a counter-clockwise
//!   square and clockwise faces for a clockwise one, seen from +Z. This module does the same, through the
//!   boundary's Newell normal.
//! - **Options:** angle tolerance (0, 0.5 and pi/2) and divisions (0, 1, 2, 4) changed nothing on the
//!   square. Not measured on other boundaries.
//! - **Vertex order:** Rhino lists the vertices by x, then y. This module keeps the boundary's order.
//! - **Not implemented:** inner boundary curves, inner points, a pullback surface and trimback. Rhino's
//!   output for those is not measured here.

use std::collections::HashMap;

use crate::triangulate::{ear_clip, flatten};
use crate::{Mesh, MeshError, Point};

impl Mesh {
    /// The mesh of the Delaunay triangulation of the planar polygon `boundary`, its corners in the same
    /// order. See the module notes.
    ///
    /// # Errors
    ///
    /// `FaceTooSmall` when there are fewer than three corners.
    // CUSTOM MESH OPERATION: mesh-patch
    pub fn patch_planar_boundary(boundary: &[Point]) -> Result<Mesh, MeshError> {
        if boundary.len() < 3 {
            return Err(MeshError::FaceTooSmall { face: 0 });
        }
        let flat = flatten(boundary);
        let mut triangles = ear_clip(boundary);
        flip_to_delaunay(&flat, &mut triangles);
        let faces: Vec<Vec<u32>> = triangles
            .iter()
            .map(|t| t.iter().map(|&v| v as u32).collect())
            .collect();
        Mesh::new(boundary.to_vec(), &faces[..])
    }
}

/// Two triangles sharing the edge `a` to `b`: `c` is the far corner of `t`, `d` the far corner of `u`.
struct Pair {
    t: usize,
    u: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
}

/// Lawson's flips: while an edge shared by two triangles has the far corner of one strictly inside the
/// circle of the other, flip it. Triangles are counter-clockwise on the page in `flat`.
fn flip_to_delaunay(flat: &[[f64; 2]], triangles: &mut [[usize; 3]]) {
    // A flip cannot cycle in exact arithmetic; the bound only guards against rounding.
    let limit = 4 * triangles.len() * triangles.len();
    for _ in 0..limit {
        let Some(pair) = flippable(flat, triangles) else {
            return;
        };
        triangles[pair.t] = [pair.a, pair.d, pair.c];
        triangles[pair.u] = [pair.d, pair.b, pair.c];
    }
}

/// The first pair of triangles across an edge whose far corners fail the circle test.
fn flippable(flat: &[[f64; 2]], triangles: &[[usize; 3]]) -> Option<Pair> {
    // The triangle that has each directed edge, so the triangle across an edge is found at once.
    let mut owner: HashMap<(usize, usize), usize> = HashMap::new();
    for (t, tri) in triangles.iter().enumerate() {
        for k in 0..3 {
            owner.insert((tri[k], tri[(k + 1) % 3]), t);
        }
    }
    for (t, tri) in triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            let Some(&u) = owner.get(&(b, a)) else {
                continue;
            };
            if u == t {
                continue;
            }
            let c = tri[(k + 2) % 3];
            let Some(d) = triangles[u].into_iter().find(|&v| v != a && v != b) else {
                continue;
            };
            if strictly_inside_circle(flat[a], flat[b], flat[c], flat[d]) {
                return Some(Pair { t, u, a, b, c, d });
            }
        }
    }
    None
}

/// Whether `d` is strictly inside the circle through `a`, `b`, `c`, which are counter-clockwise. A
/// margin scaled to the triangle keeps rounding from flipping an edge back and forth.
fn strictly_inside_circle(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let (ax, ay) = (a[0] - d[0], a[1] - d[1]);
    let (bx, by) = (b[0] - d[0], b[1] - d[1]);
    let (cx, cy) = (c[0] - d[0], c[1] - d[1]);
    let (a2, b2, c2) = (ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy);
    let det = a2 * (bx * cy - cx * by) - b2 * (ax * cy - cx * ay) + c2 * (ax * by - bx * ay);
    let scale = a2.max(b2).max(c2);
    det > 1e-12 * scale * scale
}

#[cfg(test)]
mod tests {
    use super::{flatten, strictly_inside_circle};
    use crate::{Mesh, Point};

    fn outline(corners: &[(f64, f64)]) -> Vec<Point> {
        corners.iter().map(|&(x, y)| [x, y, 0.0]).collect()
    }

    /// The triangles as sorted corner numbers, the list sorted, for comparing with a triangulation.
    fn triangles_of(mesh: &Mesh) -> Vec<[u32; 3]> {
        let mut out: Vec<[u32; 3]> = mesh
            .faces()
            .map(|f| {
                let mut t = [f[0], f[1], f[2]];
                t.sort();
                t
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn a_pentagon_is_triangulated_as_rhino_does() {
        // Rhino 8: triangles (0, 1, 3), (0, 3, 4) and (1, 2, 3) of the corners in input order.
        let pts = outline(&[
            (0.0, 0.0),
            (10.0, 0.0),
            (12.0, 6.0),
            (5.0, 10.0),
            (-2.0, 6.0),
        ]);
        let mesh = Mesh::patch_planar_boundary(&pts).unwrap();
        assert_eq!(triangles_of(&mesh), vec![[0, 1, 3], [0, 3, 4], [1, 2, 3]]);
    }

    #[test]
    fn an_l_shape_is_triangulated_as_rhino_does() {
        // Rhino 8: triangles (0, 3, 5), (0, 1, 3), (3, 4, 5) and (1, 2, 3) of the corners in input order.
        let pts = outline(&[
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 4.0),
            (4.0, 4.0),
            (4.0, 10.0),
            (0.0, 10.0),
        ]);
        let mesh = Mesh::patch_planar_boundary(&pts).unwrap();
        assert_eq!(
            triangles_of(&mesh),
            vec![[0, 1, 3], [0, 3, 5], [1, 2, 3], [3, 4, 5]]
        );
    }

    #[test]
    fn a_kite_takes_its_delaunay_diagonal() {
        // Rhino 8: triangles (0, 1, 2) and (0, 2, 3) of the corners in input order. This is the Delaunay
        // diagonal, and here also the shorter one.
        let pts = outline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (0.0, 10.0)]);
        let mesh = Mesh::patch_planar_boundary(&pts).unwrap();
        assert_eq!(triangles_of(&mesh), vec![[0, 1, 2], [0, 2, 3]]);
    }

    #[test]
    fn a_square_is_two_triangles() {
        // Rhino 8: two triangles on four corners. The diagonal is a tie, so only the counts are checked.
        let pts = outline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
        let mesh = Mesh::patch_planar_boundary(&pts).unwrap();
        assert_eq!((mesh.face_count(), mesh.vertex_count()), (2, 4));
    }

    #[test]
    fn a_clockwise_square_has_clockwise_faces() {
        // Rhino 8: the faces of a clockwise square are clockwise seen from +Z, as its boundary is.
        let pts = outline(&[(0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0)]);
        let mesh = Mesh::patch_planar_boundary(&pts).unwrap();
        for face in mesh.faces() {
            let (p, q, r) = (
                pts[face[0] as usize],
                pts[face[1] as usize],
                pts[face[2] as usize],
            );
            assert!((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]) < 0.0);
        }
    }

    #[test]
    fn an_irregular_hexagon_is_delaunay() {
        // Rhino 8 also gave a Delaunay triangulation for this hexagon; the test checks ours the same way.
        let pts = outline(&[
            (0.0, 0.0),
            (9.0, 1.0),
            (12.0, 7.0),
            (8.0, 12.0),
            (2.0, 11.0),
            (-1.0, 5.0),
        ]);
        let mesh = Mesh::patch_planar_boundary(&pts).unwrap();
        assert_eq!(mesh.face_count(), 4);
        let flat = flatten(&pts);
        let faces: Vec<[usize; 3]> = mesh
            .faces()
            .map(|f| [f[0] as usize, f[1] as usize, f[2] as usize])
            .collect();
        // Whether the far corner of `of` lies inside the circle of `across`, which shares two corners.
        let inside_circle_across = |across: &[usize; 3], of: &[usize; 3]| {
            let far = *of.iter().find(|v| !across.contains(v)).unwrap();
            let (p, q, r) = (flat[across[0]], flat[across[1]], flat[across[2]]);
            let ccw = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]) > 0.0;
            let corners = if ccw { [p, q, r] } else { [p, r, q] };
            strictly_inside_circle(corners[0], corners[1], corners[2], flat[far])
        };
        for (i, fi) in faces.iter().enumerate() {
            for fj in &faces[i + 1..] {
                let shared = fi.iter().filter(|v| fj.contains(v)).count();
                if shared == 2 {
                    assert!(!inside_circle_across(fi, fj));
                    assert!(!inside_circle_across(fj, fi));
                }
            }
        }
    }

    #[test]
    fn fewer_than_three_corners_is_an_error() {
        assert!(Mesh::patch_planar_boundary(&outline(&[(0.0, 0.0), (1.0, 0.0)])).is_err());
    }
}
