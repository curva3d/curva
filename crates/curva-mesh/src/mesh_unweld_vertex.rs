//! Rhino 8's `UnweldVertex`, as measured on 6 December 2026 (#847): each picked point goes, and
//! every face round it gets a point of its own there, so the faces part at that point only.
//!
//! - The other points keep their order; the new ones follow, place by place in the order of each
//!   place's first point, and round each place in the order Rhino's `Unweld` goes round it (see
//!   `mesh_unweld_angle.rs`). Two picks are taken by point number, not in the order picked.
//! - With `ModifyNormals` (on at first, as in Rhino) each new point takes the normal of its face;
//!   without, the normal of the point it came from (measured on a fold). Texture coordinates and
//!   colours are copied. Points that stay keep theirs.
//! - A point that already has copies (an unwelded seam) gets new points too: on Rhino's box, a
//!   corner's three copies were renumbered to the end though they were apart already.
//! - A point with one face round it stays as it was.

use crate::{Mesh, MeshError};
use std::collections::BTreeSet;

impl Mesh {
    /// The mesh with each face round `vertices` on a point of its own there (see the module
    /// notes), each new point with the normal of its face when `modify_normals`, else its old
    /// one. Points out of range are left out.
    ///
    /// # Errors
    /// When the unwelded faces do not make a mesh, which they always should.
    pub fn with_vertices_unwelded(
        &self,
        vertices: &[u32],
        modify_normals: bool,
    ) -> Result<Self, MeshError> {
        // CUSTOM MESH OPERATION: unweld-vertex
        let place = self.places();
        let apart: BTreeSet<u32> = vertices
            .iter()
            .filter_map(|&v| place.get(v as usize).copied())
            .collect();
        self.unwelded_from(&self.unweld_parts(0.0, Some(&apart)), modify_normals)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attribute, Mesh};

    /// A welded 3 × 3 grid of points, 2 × 2 quads.
    fn grid() -> Mesh {
        let points = (0..9)
            .map(|k| [f64::from(k % 3), f64::from(k / 3), 0.0])
            .collect();
        Mesh::new(
            points,
            &[[0, 1, 4, 3], [1, 2, 5, 4], [3, 4, 7, 6], [4, 5, 8, 7]],
        )
        .unwrap()
    }

    fn faces(m: &Mesh) -> Vec<Vec<u32>> {
        m.faces().map(<[u32]>::to_vec).collect()
    }

    #[test]
    fn an_inner_point_parts_as_in_rhino() {
        let m = grid().with_vertices_unwelded(&[4], true).unwrap();
        assert_eq!(m.vertex_count(), 12);
        assert_eq!(
            faces(&m),
            [
                vec![0, 1, 10, 3],
                vec![1, 2, 4, 11],
                vec![3, 9, 6, 5],
                vec![8, 4, 7, 6]
            ]
        );
    }

    #[test]
    fn border_points_part_by_number_as_in_rhino() {
        let m = grid().with_vertices_unwelded(&[1], true).unwrap();
        assert_eq!(
            faces(&m),
            [
                vec![0, 9, 3, 2],
                vec![8, 1, 4, 3],
                vec![2, 3, 6, 5],
                vec![3, 4, 7, 6]
            ]
        );
        let m = grid().with_vertices_unwelded(&[4, 1], true).unwrap();
        assert_eq!(m.vertex_count(), 13);
        assert_eq!(
            faces(&m),
            [
                vec![0, 8, 11, 2],
                vec![7, 1, 3, 12],
                vec![2, 10, 5, 4],
                vec![9, 3, 6, 5]
            ]
        );
    }

    #[test]
    fn new_points_take_their_faces_normals_as_in_rhino() {
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        ];
        let fold = Mesh::new(points, &[[0, 1, 4, 3], [1, 2, 5, 4]]).unwrap();
        let texture = (0..6)
            .map(|k| [0.1 * f64::from(k), 0.05 * f64::from(k)])
            .collect();
        let fold = fold.with_texture(Attribute::PerVertex(texture)).unwrap();
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let before = vec![
            [0.0, 0.0, 1.0],
            [-s, 0.0, s],
            [-1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [-s, 0.0, s],
            [-1.0, 0.0, 0.0],
        ];
        let fold = fold.with_normals(Attribute::PerVertex(before)).unwrap();
        let m = fold.with_vertices_unwelded(&[1], true).unwrap();
        assert_eq!(faces(&m), [vec![0, 6, 3, 2], vec![5, 1, 4, 3]]);
        let Attribute::PerVertex(n) = m.normals() else {
            panic!("normals per point")
        };
        assert!(near(n[5], [-1.0, 0.0, 0.0]) && near(n[6], [0.0, 0.0, 1.0]));
        let Attribute::PerVertex(t) = m.texture() else {
            panic!("texture per point")
        };
        assert!((t[5][0] - 0.1).abs() < 1e-9 && (t[6][0] - 0.1).abs() < 1e-9);
        // Without ModifyNormals, both new points keep the old point's normal, as Rhino 8 measured.
        let m = fold.with_vertices_unwelded(&[1], false).unwrap();
        let Attribute::PerVertex(n) = m.normals() else {
            panic!("normals per point")
        };
        assert!(near(n[5], [-s, 0.0, s]) && near(n[6], [-s, 0.0, s]));
    }

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn a_seam_point_is_renumbered_as_in_rhino() {
        // Rhino 8's `Mesh.CreateFromBox` of 1, its vertex 0 picked (at 0,1,0; copies 17 and 20).
        let p = [
            (0, 1, 0),
            (1, 1, 0),
            (0, 0, 0),
            (1, 0, 0),
            (0, 0, 1),
            (1, 0, 1),
            (0, 1, 1),
            (1, 1, 1),
            (0, 0, 0),
            (1, 0, 0),
            (0, 0, 1),
            (1, 0, 1),
            (1, 0, 0),
            (1, 1, 0),
            (1, 0, 1),
            (1, 1, 1),
            (1, 1, 0),
            (0, 1, 0),
            (1, 1, 1),
            (0, 1, 1),
            (0, 1, 0),
            (0, 0, 0),
            (0, 1, 1),
            (0, 0, 1),
        ];
        let points = p
            .iter()
            .map(|&(x, y, z)| [x, y, z].map(f64::from))
            .collect();
        let sides: Vec<[u32; 4]> = (0..6)
            .map(|s| [4 * s, 4 * s + 1, 4 * s + 3, 4 * s + 2])
            .collect();
        let m = Mesh::new(points, &sides)
            .unwrap()
            .with_vertices_unwelded(&[0], true)
            .unwrap();
        assert_eq!(
            faces(&m),
            [
                vec![21, 0, 2, 1],
                vec![3, 4, 6, 5],
                vec![7, 8, 10, 9],
                vec![11, 12, 14, 13],
                vec![15, 23, 17, 16],
                vec![22, 18, 20, 19],
            ]
        );
    }

    #[test]
    fn a_corner_point_stays_as_in_rhino() {
        assert_eq!(
            faces(&grid().with_vertices_unwelded(&[0], true).unwrap()),
            faces(&grid())
        );
    }
}
