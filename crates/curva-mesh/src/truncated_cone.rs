//! Rhino 8's MeshTruncatedCone and SubDTruncatedCone, as measured on 3 December 2026 (#847).
//!
//! The mesh is a cylinder whose top has a radius of its own: the same order of points, the same
//! texture coordinates, and ends with their own points. With 3 faces around, an end is one
//! triangle without a middle point.
//!
//! A closed SubDTruncatedCone is the plain cage, its smooth surface inside it, as SubDCone. An open
//! one has its ends creased and its rings widened so that the smooth surface stands at the radii,
//! as SubDCylinder. It has at least 2 faces up, and triangles at its ends.

use crate::primitives::{Builder, cap, neg, outward, round, side};
use crate::{Frame, Mesh, SubD};
use std::f64::consts::TAU;

/// An end: one triangle for a ring of three, or [`cap`] from its middle.
fn end(
    b: &mut Builder,
    frame: &Frame,
    ring: &[u32],
    (height, turn): (f64, f64),
    bottom: bool,
    quads: bool,
) {
    let normal = if bottom { neg(frame.z) } else { frame.z };
    if let &[p, q, r] = ring {
        let own = [p, q, r].map(|v| b.copied(v));
        for (k, &v) in own.iter().enumerate() {
            let a = TAU * k as f64 / 3.0;
            b.texture[v as usize] = [0.5 + 0.5 * a.cos(), 0.5 + 0.5 * turn * a.sin()];
        }
        let [p, q, r] = own;
        let face = if bottom { [p, r, q] } else { [p, q, r] };
        b.face(&face, &[normal; 3]);
        return;
    }
    let middle = b.textured(frame.at(0.0, 0.0, height), [0.5; 2]);
    cap(b, middle, ring, normal, (bottom, turn), quads);
}

impl Mesh {
    /// A cone with its point cut off, standing on the frame's origin along its third direction, as
    /// Rhino's MeshTruncatedCone: `radii` at its base and top, `vertical` faces up its side (at
    /// least 1) and `around` it (at least 3), closed at both ends when `solid`, with quads there
    /// when `quad_caps` and `around` is even.
    #[must_use]
    pub fn mesh_truncated_cone(
        frame: &Frame,
        radii: [f64; 2],
        height: f64,
        (vertical, around): (u32, u32),
        solid: bool,
        quad_caps: bool,
    ) -> Self {
        let (nv, na) = (vertical.max(1), around.max(3));
        let mut b = Builder::new();
        let rings: Vec<Vec<u32>> = (0..=nv)
            .map(|j| {
                let up = f64::from(j) / f64::from(nv);
                let r = radii[0] + (radii[1] - radii[0]) * up;
                (0..na)
                    .map(|k| {
                        let a = TAU * f64::from(k) / f64::from(na);
                        let p = frame.at(r * a.cos(), r * a.sin(), height * up);
                        b.textured(p, [round(k, na, height < 0.0), up])
                    })
                    .collect()
            })
            .collect();
        // The side leans by the difference of the radii.
        let lean = |a: f64| [height * a.cos(), height * a.sin(), radii[0] - radii[1]];
        side(&mut b, frame, &rings, na, lean);
        if solid {
            let quads = quad_caps && na % 2 == 0;
            let turn = height.signum();
            end(&mut b, frame, &rings[0], (0.0, turn), true, quads);
            let top = &rings[nv as usize];
            end(&mut b, frame, top, (height, -turn), false, quads);
        }
        outward(b.mesh(), height)
    }
}

impl SubD {
    /// A cone with its point cut off, as Rhino's SubDTruncatedCone (see the module notes):
    /// `vertical` faces up it (at least 2) and `around` it (at least 3).
    #[must_use]
    pub fn subd_truncated_cone(
        frame: &Frame,
        radii: [f64; 2],
        height: f64,
        (vertical, around): (u32, u32),
        solid: bool,
    ) -> Self {
        let around = around.max(3);
        let wider = if solid {
            1.0
        } else {
            6.0 / (4.0 + 2.0 * (TAU / f64::from(around)).cos())
        };
        let radii = radii.map(|r| r * wider);
        let counts = (vertical.max(2), around);
        let mesh = Mesh::mesh_truncated_cone(frame, radii, height, counts, solid, false);
        let faces: Vec<Vec<u32>> = mesh.faces().map(<[u32]>::to_vec).collect();
        Self::new(Mesh::new(mesh.vertices().to_vec(), &faces).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Attribute, Point};

    fn near(a: Point, b: Point) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() <= 1e-3)
    }

    fn mesh(height: f64, counts: (u32, u32), solid: bool, quads: bool) -> Mesh {
        Mesh::mesh_truncated_cone(&Frame::world(), [2.0, 1.0], height, counts, solid, quads)
    }

    #[test]
    fn the_default_has_rhinos_points_normals_and_texture() {
        let m = mesh(3.0, (10, 10), true, false);
        assert_eq!((m.vertex_count(), m.face_count()), (132, 120));
        assert!(near(m.vertices()[11], [1.537, 1.117, 0.3]));
        let Attribute::PerVertex(normals) = m.normals() else {
            panic!("one normal per point")
        };
        assert!(near(normals[1], [0.7675, 0.5576, 0.3162]));
        assert!(near(normals[111], [0.0, 0.0, -1.0]));
        let Attribute::PerVertex(texture) = m.texture() else {
            panic!("one per point")
        };
        for (v, want) in [
            (11, [0.1, 0.1]),
            (110, [0.5, 0.5]),
            (112, [0.905, 0.794]),
            (123, [0.905, 0.206]),
        ] {
            assert!(
                (0..2).all(|i| (texture[v][i] - want[i]).abs() < 1e-3),
                "{v}"
            );
        }
    }

    #[test]
    fn its_ends_are_rhinos() {
        let count = |m: &Mesh| (m.vertex_count(), m.face_count());
        assert_eq!(count(&mesh(3.0, (1, 6), true, true)), (26, 12));
        assert_eq!(count(&mesh(3.0, (1, 5), true, true)), (22, 15));
        assert_eq!(count(&mesh(3.0, (1, 4), false, false)), (8, 4));
        // Three faces around: one triangle at each end.
        let three = mesh(3.0, (1, 3), true, true);
        let faces: Vec<&[u32]> = three.faces().collect();
        let rhino: [&[u32]; 5] = [
            &[0, 1, 4, 3],
            &[1, 2, 5, 4],
            &[2, 0, 3, 5],
            &[6, 8, 7],
            &[9, 10, 11],
        ];
        assert_eq!(faces, rhino);
    }

    #[test]
    fn it_faces_out_and_shades_outwards_drawn_down_too() {
        for height in [3.0, -3.0] {
            let m = mesh(height, (2, 8), true, false);
            assert!(m.volume().unwrap() > 0.0, "{height}");
            let Attribute::PerVertex(normals) = m.normals() else {
                panic!("one normal per point")
            };
            let lean = 0.3162 * height.signum();
            assert!(near(normals[0], [0.9487, 0.0, lean]), "{:?}", normals[0]);
            assert!(near(normals[24], [0.0, 0.0, -height.signum()]), "{height}");
        }
    }

    #[test]
    fn the_subd_cage_is_rhinos() {
        let subd = |radii, counts, solid| {
            SubD::subd_truncated_cone(&Frame::world(), radii, 3.0, counts, solid)
        };
        let has = |s: &SubD, p: Point| s.cage().vertices().iter().any(|&q| near(p, q));
        let solid = subd([2.0, 1.0], (8, 3), true);
        assert_eq!(solid.cage().vertex_count(), 27);
        assert_eq!(solid.cage().face_count(), 26);
        assert!(has(&solid, [1.875, 0.0, 0.375]));
        // At least two faces up, and an open one's rings wider, with creased ends.
        let open = subd([2.0, 1.0], (1, 3), false);
        assert_eq!(open.cage().vertex_count(), 9);
        assert!(has(&open, [4.0, 0.0, 0.0]) && has(&open, [3.0, 0.0, 1.5]));
        let six = subd([1.0, 2.0], (2, 6), false);
        assert!(has(&six, [1.2, 0.0, 0.0]) && has(&six, [2.4, 0.0, 3.0]));
        let four = subd([2.0, 1.0], (1, 4), true);
        assert_eq!(four.cage().vertex_count(), 14);
        assert_eq!(four.cage().face_count(), 16);
    }
}
