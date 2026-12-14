//! Rhino 8's ApplyMesh, as measured on 1 December 2026 (#847): each point of the mesh goes to the
//! point of the surface at its texture coordinates, read across the surface's whole domain, so
//! (0, 0) is the domain's first corner and (1, 1) its last. The mesh's own positions (its height
//! too) play no part. A 10 × 10 MeshPlane in 2 × 2 quads on a cylinder of radius 5 and height 20
//! puts its point at texture (0.5, 0) at (−5, 0, 0) and the one at (0, 0.5) at (5, 0, 10). The
//! faces and texture coordinates are kept; normals are worked out again. A mesh without texture
//! coordinates cannot be applied.

use crate::{Attribute, Mesh, MeshError, Point};
use curva_kernel::NurbsSurface;
use std::collections::HashMap;

/// The surface's point at texture coordinates `t`, read across its whole domain.
fn at(surface: &NurbsSurface, t: [f64; 2]) -> Point {
    let [[u0, u1], [v0, v1]] = surface.domain();
    surface.point(u0 + t[0] * (u1 - u0), v0 + t[1] * (v1 - v0))
}

impl Mesh {
    /// The mesh wrapped onto `surface` by its texture coordinates, as Rhino's ApplyMesh (see the
    /// module notes); `None` when it has none. A vertex with two texture coordinates (a texture
    /// seam) is split into one vertex for each.
    ///
    /// # Errors
    /// When the wrapped mesh is not valid (a surface point that is not a finite number).
    // CUSTOM MESH OPERATION: apply-mesh
    pub fn applied_to(&self, surface: &NurbsSurface) -> Result<Option<Self>, MeshError> {
        match self.texture() {
            Attribute::None => Ok(None),
            Attribute::PerVertex(texture) => {
                let vertices = texture.iter().map(|&t| at(surface, t)).collect();
                let faces: Vec<&[u32]> = self.faces().collect();
                let applied = Self::new(vertices, &faces)?
                    .with_texture(Attribute::PerVertex(texture.clone()))?;
                Ok(Some(applied))
            }
            Attribute::PerCorner(texture) => {
                let mut index: HashMap<(u32, [u64; 2]), u32> = HashMap::new();
                let mut kept: Vec<[f64; 2]> = Vec::new();
                let mut faces: Vec<Vec<u32>> = Vec::with_capacity(self.face_count());
                for f in 0..self.face_count() {
                    let face = self
                        .face_range(f)
                        .map(|corner| {
                            let t = texture[corner];
                            let key = (self.corners()[corner], t.map(f64::to_bits));
                            *index.entry(key).or_insert_with(|| {
                                kept.push(t);
                                u32::try_from(kept.len() - 1).unwrap_or(u32::MAX)
                            })
                        })
                        .collect();
                    faces.push(face);
                }
                let vertices = kept.iter().map(|&t| at(surface, t)).collect();
                let applied =
                    Self::new(vertices, &faces)?.with_texture(Attribute::PerVertex(kept))?;
                Ok(Some(applied))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attribute, Frame, Mesh};
    use curva_kernel::Body;

    /// Rhino's measuring plane: 10 × 10 in 2 × 2 quads, with MeshPlane's texture coordinates.
    fn plane() -> Mesh {
        Mesh::mesh_plane(&Frame::world(), [10.0, 10.0], [2, 2])
    }

    /// The side of a cylinder of radius 5 and height 20, Rhino's measuring surface.
    fn cylinder_side() -> curva_kernel::NurbsSurface {
        let line = curva_kernel::Curve::line([5.0, 0.0, 0.0], [5.0, 0.0, 20.0]).unwrap();
        let tau = std::f64::consts::TAU;
        let body = Body::revolved(&[line], [0.0; 3], [0.0, 0.0, 1.0], tau, false).unwrap();
        body.untrimmed_face_surface(0).unwrap().unwrap()
    }

    #[test]
    fn a_plane_wraps_round_a_cylinder_by_its_texture_as_in_rhino() {
        let surface = cylinder_side();
        let applied = plane().applied_to(&surface).unwrap().unwrap();
        assert_eq!((applied.vertex_count(), applied.face_count()), (9, 4));
        for p in applied.vertices() {
            assert!(
                (p[0].hypot(p[1]) - 5.0).abs() < 1e-6,
                "{p:?} is not on the cylinder"
            );
        }
        let heights: Vec<f64> = applied.vertices().iter().map(|p| p[2]).collect();
        let (low, high) = heights
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &z| (a.min(z), b.max(z)));
        assert!(
            low.abs() < 1e-6 && (high - 20.0).abs() < 1e-6,
            "{low} {high}"
        );
    }

    #[test]
    fn u_runs_round_the_cylinder_and_v_up_it_as_in_rhino() {
        let circle = curva_kernel::Curve::circle([0.0; 3], 5.0).unwrap();
        let body = Body::extruded(&[circle], [0.0, 0.0, 1.0], 20.0, false).unwrap();
        let surface = body.untrimmed_face_surface(0).unwrap().unwrap();
        let applied = plane().applied_to(&surface).unwrap().unwrap();
        let Attribute::PerVertex(texture) = applied.texture() else {
            panic!("the texture coordinates are kept for each vertex");
        };
        assert_eq!(texture.len(), 9);
        for (p, t) in applied.vertices().iter().zip(texture) {
            // Rhino 8's nine points: x is 5 at u = 0 and 1, −5 at u = 0.5; the height is 20 v.
            let rhino = [if t[0] == 0.5 { -5.0 } else { 5.0 }, 0.0, 20.0 * t[1]];
            assert!(
                (0..3).all(|i| (p[i] - rhino[i]).abs() < 1e-6),
                "{p:?} at {t:?}, Rhino has {rhino:?}"
            );
        }
    }

    #[test]
    fn a_mesh_without_texture_coordinates_is_refused_as_in_rhino() {
        let mesh = Mesh::new(
            vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            &[[0, 1, 2]],
        )
        .unwrap();
        assert!(mesh.applied_to(&cylinder_side()).unwrap().is_none());
    }

    #[test]
    fn a_texture_seam_splits_its_vertex() {
        let mesh = Mesh::new(
            vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            &[[0, 1, 2], [0, 2, 3]],
        )
        .unwrap()
        .with_texture(Attribute::PerCorner(vec![
            [0.0, 0.0],
            [0.5, 0.0],
            [0.5, 0.5],
            [0.1, 0.0],
            [0.5, 0.5],
            [0.0, 0.5],
        ]))
        .unwrap();
        let applied = mesh.applied_to(&cylinder_side()).unwrap().unwrap();
        // Vertex 0 has two texture coordinates; vertex 2 one, used twice.
        assert_eq!(applied.vertex_count(), 5);
    }

    #[test]
    fn a_plane_wraps_onto_a_trimmed_face_by_the_surface_under_its_trim() {
        // A disc of radius 5 is trimmed; ApplyMesh uses the plane under the circle, over its whole
        // domain, so the texture corner (1, 1) lands on that domain's last corner.
        let circle = curva_kernel::Curve::circle([0.0; 3], 5.0).unwrap();
        let disc = Body::planar(&[circle]).unwrap();
        assert!(disc.face_is_trimmed(0).unwrap());
        let whole = disc.face_surface_whole(0).unwrap().unwrap();
        let applied = plane().applied_to(&whole).unwrap().unwrap();
        let [[_, u1], [_, v1]] = whole.domain();
        let Attribute::PerVertex(texture) = applied.texture() else {
            panic!("the applied mesh keeps its texture coordinates");
        };
        let last = texture
            .iter()
            .position(|t| *t == [1.0, 1.0])
            .expect("a corner at (1, 1)");
        let corner = applied.vertices()[last];
        let want = whole.point(u1, v1);
        assert!(
            (0..3).all(|k| (corner[k] - want[k]).abs() < 1e-9),
            "{corner:?} vs {want:?}"
        );
    }
}
