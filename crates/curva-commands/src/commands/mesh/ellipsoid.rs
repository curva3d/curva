//! Rhino 8's `MeshEllipsoid`, `SubDEllipsoid`, `MeshTruncatedCone` and `SubDTruncatedCone` (#847),
//! on `curva-mesh`'s `ellipsoid.rs` and `truncated_cone.rs`. Prompts, options and defaults as
//! measured on 3 December 2026; the SubD ones start from the counts a fresh Rhino 8 gave the testing
//! stream on 5 December (#938).

use super::primitives::*;
use crate::Message;
use crate::commands::arguments::{number, point};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Curve, Point, cross, dot, sub, unit};
use curva_mesh::{Frame, Mesh, SubD};

/// `MeshEllipsoid`: its centre and the ends of its three axes.
#[derive(Default)]
pub struct Ellipsoided<const SUBD: bool>;

/// Rhino's `MeshEllipsoid`.
pub type MeshEllipsoid = Ellipsoided<false>;
/// Rhino's `SubDEllipsoid`: the same picking, a SubD cage with quads at its poles.
pub type SubDEllipsoid = Ellipsoided<true>;

/// The ellipsoid's axes from the picks: the second is the part of its pick across the first, and
/// the third runs across both (Rhino's third pick at (1, 1, -1) gives a length of 1).
fn ellipsoid(c: Point, first: Point, second: Point, third: &Value) -> Option<(Frame, [f64; 3])> {
    let (first, second) = (sub(first, c), sub(second, c));
    let x = unit(first)?;
    let along = dot(second, x);
    let across: Point = std::array::from_fn(|i| second[i] - along * x[i]);
    let y = unit(across)?;
    let z = cross(x, y);
    let last = match third {
        Value::Number(length) => length.abs(),
        other => dot(sub(other.point()?, c), z).abs(),
    };
    let radii = [dot(first, x), dot(across, y), last];
    let frame = Frame { origin: c, x, y, z };
    radii
        .iter()
        .all(|r| *r > SMALLEST)
        .then_some((frame, radii))
}

impl<const SUBD: bool> Recipe for Ellipsoided<SUBD> {
    const NAME: &'static str = if SUBD {
        "subdellipsoid"
    } else {
        "meshellipsoid"
    };
    const OPTIONS: &'static [OptionDef] = &[
        faces_for(VERTICAL, SUBD, 3),
        faces_for(AROUND, SUBD, 4),
        OptionDef::name(CAP_STYLE, if SUBD { "Quad" } else { "Tri" }),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        cap_choices(option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::point("prompt.meshellipsoid.centre").offering(&[VERTICAL, AROUND, CAP_STYLE]),
        ];
        let Some(c) = point(cx, 0) else {
            return steps;
        };
        steps.push(StepDef::point("prompt.ellipse.first").from(c).offering(&[]));
        if cx.values.len() >= 2 {
            steps.push(
                StepDef::point("prompt.ellipse.second")
                    .from(c)
                    .offering(&[]),
            );
        }
        if cx.values.len() >= 3 {
            steps.push(
                StepDef::point_or_number("prompt.ellipsoid.third")
                    .from(c)
                    .offering(&[]),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(c), Some(first)) = (point(cx, 0), point(cx, 1)) else {
            return Ok(Made::default());
        };
        let (Some(second), Some(third)) = (point(cx, 2), cx.values.get(3)) else {
            return Ok(Made {
                guides: Curve::line(c, first).ok().into_iter().collect(),
                ..Made::default()
            });
        };
        let (frame, radii) =
            ellipsoid(c, first, second, third).ok_or_else(|| Message::new("error.bad_radius"))?;
        let faces = (count(cx, VERTICAL), count(cx, AROUND));
        let quads = quad_caps(cx);
        added(
            either(
                SUBD,
                || Mesh::mesh_ellipsoid(&frame, radii, faces, quads),
                || Ok(SubD::subd_ellipsoid(&frame, radii, faces, quads)),
            ),
            if SUBD {
                "done.subdellipsoid"
            } else {
                "done.meshellipsoid"
            },
        )
    }
}

/// `MeshTruncatedCone`: the centre of its base, its radius, its top, then the radius there.
#[derive(Default)]
pub struct TruncatedConed<const SUBD: bool>;

/// Rhino's `MeshTruncatedCone`.
pub type MeshTruncatedCone = TruncatedConed<false>;
/// Rhino's `SubDTruncatedCone`: the same picking, a SubD cage; it has no `CapFaceStyle`.
pub type SubDTruncatedCone = TruncatedConed<true>;

impl<const SUBD: bool> Recipe for TruncatedConed<SUBD> {
    const NAME: &'static str = if SUBD {
        "subdtruncatedcone"
    } else {
        "meshtruncatedcone"
    };
    const OPTIONS: &'static [OptionDef] = if SUBD {
        // Rhino's SubDTruncatedCone starts open, with 2 faces up and 4 around (#938).
        const {
            &[
                OptionDef::toggle(DIAMETER, false),
                OptionDef::toggle(SOLID, false),
                faces_for(VERTICAL, true, 2),
                faces_for(AROUND, true, 4),
            ]
        }
    } else {
        const {
            &[
                OptionDef::toggle(DIAMETER, false),
                OptionDef::toggle(SOLID, true),
                faces_for(VERTICAL, false, 10),
                faces_for(AROUND, false, 10),
                OptionDef::name(CAP_STYLE, "Tri"),
            ]
        }
    };

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        cap_choices(option)
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let at_base: &'static [&'static str] = if SUBD {
            &[SOLID, VERTICAL, AROUND]
        } else {
            &[SOLID, VERTICAL, AROUND, CAP_STYLE]
        };
        let mut steps = vec![StepDef::point("prompt.meshtruncatedcone.base").offering(at_base)];
        steps.extend(point(cx, 0).map(|c| {
            StepDef::number("prompt.meshtruncatedcone.radius")
                .from(c)
                .offering(&[DIAMETER])
        }));
        steps.extend(height_step(cx, "prompt.meshtruncatedcone.top", &[]));
        if let (Some(c), Some(high)) = (point(cx, 0), number(cx, 2)) {
            steps.push(
                StepDef::number("prompt.meshtruncatedcone.top_radius")
                    .from(frame_at(cx, c).at(0.0, 0.0, high))
                    .offering(&[]),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(c), Some(r)) = (point(cx, 0), radius(cx, 1)) else {
            return Ok(Made::default());
        };
        let (Some(high), Some(top)) = (number(cx, 2), number(cx, 3)) else {
            return Ok(circle_guide(cx, c, r));
        };
        if high.abs() <= SMALLEST {
            return Err(Message::new("error.bad_distance"));
        }
        if r <= SMALLEST || top <= SMALLEST {
            return Err(Message::new("error.bad_radius"));
        }
        let frame = frame_at(cx, c);
        let (radii, faces) = ([r, top], (count(cx, VERTICAL), count(cx, AROUND)));
        let solid = cx.toggle(SOLID);
        added(
            either(
                SUBD,
                || Mesh::mesh_truncated_cone(&frame, radii, high, faces, solid, quad_caps(cx)),
                || Ok(SubD::subd_truncated_cone(&frame, radii, high, faces, solid)),
            ),
            if SUBD {
                "done.subdtruncatedcone"
            } else {
                "done.meshtruncatedcone"
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::Mesh;

    /// The last shape's mesh, or its cage.
    fn made(steps: &[&str]) -> Mesh {
        let mut doc = Document::default();
        run(&mut doc, steps);
        match &doc.state().objects.last().expect("made").shape {
            Shape::Mesh(mesh) => mesh.clone(),
            Shape::SubD(subd) => subd.cage().clone(),
            _ => panic!("a mesh or a SubD"),
        }
    }

    #[test]
    fn each_default_matches_rhinos_counts() {
        // Rhino 8 (3 December 2026; the SubD ones in a fresh Rhino 8, 5 December, #938): points
        // and faces.
        let cases: [(&[&str], _); 4] = [
            (
                &["meshellipsoid", "0,0,0", "3,0,0", "0,2,0", "0,0,1"],
                (92, 100),
            ),
            (&["meshtruncatedcone", "0,0,0", "2", "3", "1"], (132, 120)),
            (
                &["subdellipsoid", "0,0,0", "3,0,0", "0,2,0", "0,0,1"],
                (10, 8),
            ),
            (&["subdtruncatedcone", "0,0,0", "2", "3", "1"], (12, 8)),
        ];
        for (steps, want) in cases {
            let mesh = made(steps);
            assert_eq!((mesh.vertex_count(), mesh.face_count()), want, "{steps:?}");
        }
    }

    #[test]
    fn an_ellipsoids_axes_come_from_its_picks_as_rhino() {
        let same = made(&["meshellipsoid", "0,0,0", "3,0,0", "0,2,0", "0,0,1"]);
        // Picks off the axes count by their part across the ones before.
        let off = made(&["meshellipsoid", "0,0,0", "3,0,0", "1,2,0", "1,1,-1"]);
        assert_eq!(same.vertices(), off.vertices());
        // The first axis need not lie in the plane: the third runs along first × second.
        let up = made(&["meshellipsoid", "0,0,0", "0,0,3", "0,2,0", "1,0,0"]);
        assert_eq!(up.vertices()[0], [0.0, 0.0, -3.0]);
        assert!(up.vertices()[3][0] < 0.0);
        let mut doc = Document::default();
        run(&mut doc, &["meshellipsoid", "0,0,0", "3,0,0", "1,0,0", "1"]);
        assert!(doc.state().objects.is_empty(), "no second axis");
    }

    #[test]
    fn a_truncated_cone_takes_a_diameter_and_open_ends() {
        let wide = made(&["meshtruncatedcone", "0,0,0", "Diameter", "4", "3", "1"]);
        assert_eq!(wide.vertices()[0], [2.0, 0.0, 0.0]);
        let open = made(&["meshtruncatedcone", "Solid", "0,0,0", "2", "3", "1"]);
        assert_eq!((open.vertex_count(), open.face_count()), (110, 100));
    }
}
