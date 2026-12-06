//! Rhino 8's MeshEllipsoid and SubDEllipsoid, as measured on 3 December 2026 (#847).
//!
//! The poles are the ends of the first axis, and the points run round from the second axis to the
//! third. Rhino takes the points at even parameters of the NURBS ellipsoid, not at even angles: at
//! 10 faces the first ring stands 17.09° from the pole, not 18°. Normals are the ellipsoid's own.
//!
//! SubDEllipsoid's cage is that mesh, stretched along each axis until its smooth surface is as long
//! as the mesh is.

use crate::primitives::{Builder, unit, uv_faces, uv_texture};
use crate::{Frame, Mesh, Point, SubD};
use std::f64::consts::{FRAC_PI_2, SQRT_2};

/// The angle at parameter `t` (0 to 1) of a full circle made of four NURBS quarters.
fn circle_angle(t: f64) -> f64 {
    let quarters = t * 4.0;
    let f = quarters.fract();
    let blend = SQRT_2 * f * (1.0 - f);
    quarters.floor() * FRAC_PI_2 + (f * f + blend).atan2((1.0 - f).powi(2) + blend)
}

/// The unit sphere's points Rhino stretches: the pole at the first axis's start, the rings, then
/// the pole at its end.
fn directions(vertical: u32, around: u32) -> Vec<Point> {
    let mut d = vec![[-1.0, 0.0, 0.0]];
    for r in 1..vertical {
        let (sin, cos) = circle_angle(f64::from(r) / f64::from(2 * vertical)).sin_cos();
        d.extend((0..around).map(|k| {
            let round = circle_angle(f64::from(k) / f64::from(around));
            [-cos, sin * round.cos(), sin * round.sin()]
        }));
    }
    d.push([1.0, 0.0, 0.0]);
    d
}

impl Mesh {
    /// An ellipsoid about the frame's origin, `radii` along its three directions, as Rhino's
    /// MeshEllipsoid: `vertical` faces along the first axis (at least 2) and `around` it (at least
    /// 3), with quads at the poles when `quad_caps` and `around` is even, triangles otherwise.
    #[must_use]
    pub fn mesh_ellipsoid(
        frame: &Frame,
        radii: [f64; 3],
        (vertical, around): (u32, u32),
        quad_caps: bool,
    ) -> Self {
        let (vertical, around) = (vertical.max(2), around.max(3));
        let directions = directions(vertical, around);
        let mut b = Builder::new();
        b.texture = uv_texture(vertical, around);
        for d in &directions {
            b.point(frame.at(radii[0] * d[0], radii[1] * d[1], radii[2] * d[2]));
        }
        for face in uv_faces(vertical, around, quad_caps && around % 2 == 0) {
            let normals: Vec<Point> = face
                .iter()
                .map(|&v| {
                    let d = directions[v as usize];
                    unit(frame.direction(d[0] / radii[0], d[1] / radii[1], d[2] / radii[2]))
                })
                .collect();
            b.face(&face, &normals);
        }
        b.mesh()
    }
}

impl SubD {
    /// An ellipsoid as Rhino's SubDEllipsoid: [`Mesh::mesh_ellipsoid`]'s points and faces as a
    /// cage, stretched along each axis until the smooth surface is as long as that mesh.
    #[must_use]
    pub fn subd_ellipsoid(
        frame: &Frame,
        radii: [f64; 3],
        counts: (u32, u32),
        quad_caps: bool,
    ) -> Self {
        // Measured on the unit sphere's cage: stretching the cage stretches its surface alike.
        let round = Mesh::mesh_ellipsoid(&Frame::world(), [1.0; 3], counts, quad_caps);
        let faces: Vec<Vec<u32>> = round.faces().map(<[u32]>::to_vec).collect();
        let cage = |points: Vec<Point>| Self::new(Mesh::new(points, &faces).unwrap_or_default());
        let smooth = cage(round.vertices().to_vec()).bounds();
        let stretch = match (round.bounds(), smooth) {
            (Some((a, b)), Some((c, d))) => std::array::from_fn(|i| (b[i] - a[i]) / (d[i] - c[i])),
            _ => [1.0; 3],
        };
        let by: Point = std::array::from_fn(|i| radii[i] * stretch[i]);
        cage(
            round
                .vertices()
                .iter()
                .map(|p| frame.at(by[0] * p[0], by[1] * p[1], by[2] * p[2]))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Attribute;

    fn near(a: Point, b: Point, within: f64) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() <= within)
    }

    #[test]
    fn the_default_has_rhinos_points_and_normals() {
        let m = Mesh::mesh_ellipsoid(&Frame::world(), [3.0, 2.0, 1.0], (10, 10), false);
        assert_eq!((m.vertex_count(), m.face_count()), (92, 100));
        assert!(m.volume().unwrap() > 0.0, "it faces out");
        let rhino = [
            (0, [-3.0, 0.0, 0.0], [-1.0, 0.0, 0.0]),
            (2, [-2.868, 0.48, 0.1707], [-0.8368, 0.314, 0.4484]),
            (12, [-2.441, 0.95, 0.3377], [-0.5497, 0.4792, 0.6843]),
            (70, [1.743, 1.32, -0.4729], [0.3181, 0.5438, -0.7766]),
            (91, [3.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ];
        let Attribute::PerVertex(normals) = m.normals() else {
            panic!("one normal per point")
        };
        for (v, point, normal) in rhino {
            // Rhino's points were read to four figures, y from a centre at 90.
            assert!(near(m.vertices()[v], point, 6e-3), "{v}");
            assert!(near(normals[v], normal, 1e-4), "{v}: {:?}", normals[v]);
        }
        let Attribute::PerVertex(texture) = m.texture() else {
            panic!("one per point")
        };
        assert_eq!(
            [texture[0], texture[2], texture[91]],
            [[0.0, 0.0], [0.1, 0.1], [0.0, 1.0]]
        );
    }

    #[test]
    fn quad_poles_have_rhinos_faces() {
        let m = Mesh::mesh_ellipsoid(&Frame::world(), [3.0, 2.0, 1.0], (3, 6), true);
        let faces: Vec<&[u32]> = m.faces().collect();
        let rhino: [&[u32]; 12] = [
            &[0, 3, 2, 1],
            &[0, 5, 4, 3],
            &[0, 1, 6, 5],
            &[1, 2, 8, 7],
            &[2, 3, 9, 8],
            &[3, 4, 10, 9],
            &[4, 5, 11, 10],
            &[5, 6, 12, 11],
            &[6, 1, 7, 12],
            &[7, 8, 9, 13],
            &[9, 10, 11, 13],
            &[11, 12, 7, 13],
        ];
        assert_eq!(faces, rhino);
        let odd = Mesh::mesh_ellipsoid(&Frame::world(), [3.0, 2.0, 1.0], (3, 5), true);
        assert_eq!(odd.faces().filter(|f| f.len() == 4).count(), 5);
        assert_eq!(odd.face_count(), 15);
    }

    #[test]
    fn the_subd_cage_is_rhinos() {
        // Rhino 8's cage points, by the cage's faces, to four figures.
        let cases = [
            ((4, 6), false, 0, [-3.426, 0.0, 0.0]),
            ((4, 6), false, 1, [-2.422, 1.889, 0.0]),
            ((4, 6), false, 8, [0.0, 1.306, 1.009]),
            ((3, 4), true, 0, [-4.724, 0.0, 0.0]),
            ((3, 4), true, 1, [-2.31, 2.791, 0.0]),
            ((3, 4), true, 2, [-2.31, 0.0, 1.401]),
            ((3, 5), false, 0, [-3.939, 0.0, 0.0]),
            ((3, 5), false, 2, [-1.926, 0.6268, 1.074]),
            ((10, 10), true, 43, [0.0, 0.64, 0.9862]),
        ];
        for (counts, quads, v, want) in cases {
            let subd = SubD::subd_ellipsoid(&Frame::world(), [3.0, 2.0, 1.0], counts, quads);
            let got = subd.cage().vertices()[v];
            assert!(near(got, want, 0.02), "{counts:?} {v}: {got:?} {want:?}");
        }
    }
}
