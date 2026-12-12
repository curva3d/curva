//! DeleteMeshNgons: the mesh keeps its faces and points, and its n-gons are no longer grouped.
//! Measured in Rhino 8 (12 Dec 2026, headless, one slot): on a mesh of a triangle, a quad, a
//! pentagon and a hexagon (the last two as n-gons, each made of its fan of triangles; 18 points,
//! 9 faces: 8 triangles and 1 quad), the command removed both n-gon records and left all 9 faces
//! and all 18 points. It acts only on the selected meshes, and a selected mesh with no n-gons was
//! left as it was. Nothing was printed.
//!
//! Curva keeps a face of more than four corners as one polygon, so the same result is each such
//! face split into triangles: the split RebuildMesh already makes (`without_large_faces`). A
//! pentagon gives 3 triangles and a hexagon 4, so the counts above match. Which triangles is
//! Curva's split; Rhino's are the ones the n-gon was made of, which Curva does not keep.
//!
//! The command and its prompt are not wired; the prompt wording is **to confirm on screen**.

use crate::Mesh;

impl Mesh {
    /// The mesh with each face of more than four corners split into triangles, so that no n-gon
    /// grouping is left. Triangles and quads, points and per-corner data are unchanged.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-delete-ngons
    pub fn without_ngons(&self) -> Self {
        self.without_large_faces()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attribute, Mesh};

    /// The mesh measured in Rhino 8: a triangle, a quad, a regular pentagon and a regular hexagon,
    /// 18 points in all. Rhino had the last two as n-gons; here they are polygon faces.
    fn triangle_quad_pentagon_hexagon() -> Mesh {
        let mut points = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for (cx, n) in [(0.0_f64, 3_u32), (20.0, 4), (40.0, 5), (60.0, 6)] {
            let base = u32::try_from(points.len()).unwrap();
            for k in 0..n {
                let a = 2.0 * std::f64::consts::PI * f64::from(k) / f64::from(n);
                points.push([cx + 5.0 * a.cos(), 5.0 * a.sin(), 0.0]);
            }
            faces.push((base..base + n).collect());
        }
        Mesh::new(points, &faces[..]).unwrap()
    }

    #[test]
    fn the_measured_mesh_keeps_nine_faces_of_eight_triangles_and_a_quad() {
        let mesh = triangle_quad_pentagon_hexagon().without_ngons();
        let sizes: Vec<usize> = mesh.faces().map(|f| f.len()).collect();
        assert_eq!(sizes.len(), 9);
        assert_eq!(sizes.iter().filter(|&&n| n == 3).count(), 8);
        assert_eq!(sizes.iter().filter(|&&n| n == 4).count(), 1);
        assert_eq!(mesh.vertices().len(), 18);
    }

    #[test]
    fn a_mesh_without_ngons_is_unchanged() {
        let mesh = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [2.0, 0.0, 0.0],
            ],
            &[vec![0u32, 1, 2, 3], vec![1, 4, 2]][..],
        )
        .unwrap();
        assert_eq!(mesh.without_ngons(), mesh);
    }

    #[test]
    fn per_vertex_data_keeps_its_points() {
        let uv: Vec<[f64; 2]> = (0..18).map(|i| [f64::from(i) / 32.0, 0.0]).collect();
        let mesh = triangle_quad_pentagon_hexagon()
            .with_texture(Attribute::PerVertex(uv.clone()))
            .unwrap()
            .without_ngons();
        assert_eq!(mesh.texture(), &Attribute::PerVertex(uv));
    }
}
