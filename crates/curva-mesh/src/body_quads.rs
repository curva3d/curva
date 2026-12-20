//! The quads in a polysurface's curved faces (#733).
//!
//! The kernel meshes an untrimmed curved face, such as a cylinder's side, as a grid whose cells
//! are each cut in two. Putting each pair of triangles back together gives Rhino's quads on the
//! kernel's own points, so the face still meets its neighbours point for point. Triangles that
//! have no partner, such as those round a cone's tip, stay triangles. A gridded face of
//! its own (`surface_grid`) would not, and would leave the mesh open. Flat faces keep their
//! triangles, as Rhino's `Mesh` cuts a box's faces into triangles.

use crate::{Attribute, Mesh};
use curva_kernel::{BodyMesh, Point, cross};
use std::collections::HashMap;

impl Mesh {
    /// A body's mesh from the kernel's triangles `made`, face by face, with the triangles of each
    /// curved face marked in `untrimmed` (by face number) paired into quads where they pair.
    #[must_use]
    pub fn from_body_with_quads(made: &BodyMesh, untrimmed: &[bool]) -> Self {
        let face_count = made.triangle_faces.iter().max().map_or(0, |f| f + 1);
        let mut parts: Vec<Mesh> = Vec::with_capacity(face_count);
        for face in 0..face_count {
            let triangles: Vec<[u32; 3]> = (made.triangles.iter().zip(&made.triangle_faces))
                .filter(|&(_, &f)| f == face)
                .map(|(t, _)| *t)
                .collect();
            let quads = untrimmed
                .get(face)
                .is_some_and(|&yes| yes)
                .then(|| paired(&made.positions, &triangles))
                .flatten();
            let part = match quads {
                Some(quads) => quad_mesh(made, &quads),
                None => Mesh::from_body_mesh(&BodyMesh {
                    positions: made.positions.clone(),
                    normals: made.normals.clone(),
                    triangle_faces: vec![face; triangles.len()],
                    triangles,
                    ..BodyMesh::default()
                }),
            };
            let part = part.without_unused_vertices().0;
            if part.face_count() > 0 {
                parts.push(part);
            }
        }
        let refs: Vec<&Mesh> = parts.iter().collect();
        Mesh::joined(&refs).unwrap_or_default()
    }
}

/// The quads and the triangles left over, on all the kernel's points, normals with them.
fn quad_mesh(made: &BodyMesh, faces: &[Vec<u32>]) -> Mesh {
    let Ok(mesh) = Mesh::new(made.positions.clone(), faces) else {
        return Mesh::default();
    };
    mesh.clone()
        .with_normals(Attribute::PerVertex(made.normals.clone()))
        .unwrap_or(mesh)
}

/// The triangles of a curved face put together two by two across the longest edge of both, which
/// is a grid cell's diagonal; a triangle with no partner stays one. `None` when the face is flat
/// or none pair.
fn paired(points: &[Point], triangles: &[[u32; 3]]) -> Option<Vec<Vec<u32>>> {
    if is_flat(points, triangles) {
        return None;
    }
    // Each triangle turned so that its longest edge runs from its last point to its first.
    let turned: Vec<[u32; 3]> = triangles.iter().map(|&t| longest_last(points, t)).collect();
    let across: HashMap<(u32, u32), u32> = turned.iter().map(|&[a, b, c]| ((c, a), b)).collect();
    let mut faces: Vec<Vec<u32>> = Vec::with_capacity(triangles.len());
    let mut paired = 0;
    for &[a, b, c] in &turned {
        // The partner runs along the diagonal the other way.
        match across.get(&(a, c)) {
            Some(&d) if a < c => {
                faces.push(vec![a, b, c, d]);
                paired += 1;
            }
            Some(_) => {}
            None => faces.push(vec![a, b, c]),
        }
    }
    (paired > 0).then_some(faces)
}

fn longest_last(points: &[Point], t: [u32; 3]) -> [u32; 3] {
    let squared = |k: usize| -> f64 {
        let (a, b) = (points[t[k] as usize], points[t[(k + 1) % 3] as usize]);
        (0..3).map(|i| (b[i] - a[i]) * (b[i] - a[i])).sum()
    };
    let longest = (0..3).max_by(|&i, &j| squared(i).total_cmp(&squared(j)));
    let from = longest.unwrap_or(2);
    [t[(from + 1) % 3], t[(from + 2) % 3], t[from]]
}

/// Whether all the triangles lie in parallel planes.
fn is_flat(points: &[Point], triangles: &[[u32; 3]]) -> bool {
    let normal = |t: &[u32; 3]| -> Point {
        let [a, b, c] = t.map(|v| points[v as usize]);
        cross(
            std::array::from_fn(|k| b[k] - a[k]),
            std::array::from_fn(|k| c[k] - a[k]),
        )
    };
    let length = |v: Point| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let Some(first) = triangles.first().map(normal) else {
        return true;
    };
    triangles
        .iter()
        .map(normal)
        .all(|n| length(cross(first, n)) <= 1e-6 * length(first) * length(n))
}
