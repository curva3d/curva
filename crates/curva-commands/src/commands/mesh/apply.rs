//! Rhino 8's `ApplyMesh` (#847), on `curva-mesh`'s `mesh_apply.rs`. As measured in Rhino 8: it
//! asks "Select polygon mesh to apply", then "Select target surface", and has no options. The
//! mesh is wrapped onto the surface by its texture coordinates as a new mesh on its layer, and the
//! original stays. A mesh without texture coordinates is refused with Rhino's words. Like Rhino, a
//! trimmed face is wrapped onto the surface under its trim, over its whole domain.

use super::check::meshes;
use crate::Message;
use crate::commands::arguments::objects;
use crate::commands::bodies_of;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_document::Shape;

/// The recipe.
#[derive(Default)]
pub struct ApplyMesh;

impl Recipe for ApplyMesh {
    const NAME: &'static str = "applymesh";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.applymesh.mesh").one(),
            StepDef::objects("prompt.applymesh.surface")
                .bodies()
                .one()
                .apart(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.values.len() < 2 {
            return Ok(Made::default());
        }
        let Some(&(id, mesh)) = meshes(cx).first() else {
            return Err(Message::new("error.check_no_meshes"));
        };
        let Some((_, body)) = bodies_of(cx.doc, objects(cx, 1)).into_iter().next() else {
            return Err(Message::new("error.applymesh_surface"));
        };
        // One face, trimmed or not: Rhino wraps the mesh onto the surface under the trim.
        let surface = match body.face_surfaces() {
            Ok(faces) if faces.len() == 1 => body.face_surface_whole(0).ok().flatten(),
            _ => None,
        }
        .ok_or_else(|| Message::new("error.applymesh_surface"))?;
        let applied = mesh
            .applied_to(&surface)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?
            .ok_or_else(|| Message::new("error.applymesh_no_texture"))?;
        Ok(Made {
            derived: vec![Derived {
                shape: Shape::Mesh(applied),
                from: id,
                history: None,
            }],
            message: Some(Message::new("done.applymesh")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::{Document, Shape};
    use curva_kernel::{Body, Curve};
    use curva_mesh::{Frame, Mesh};

    fn applied(mesh: Mesh) -> (Document, Processor) {
        let mut doc = Document::default();
        let m = doc.add_shape(Shape::Mesh(mesh));
        let line = Curve::line([5.0, 0.0, 0.0], [5.0, 0.0, 20.0]).unwrap();
        let tau = std::f64::consts::TAU;
        let side = Body::revolved(&[line], [0.0; 3], [0.0, 0.0, 1.0], tau, false).unwrap();
        let s = doc.add_body(side);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "applymesh");
        doc.select(&[m]);
        processor.submit(&mut doc, "");
        doc.select(&[s]);
        processor.submit(&mut doc, "");
        (doc, processor)
    }

    #[test]
    fn a_mesh_plane_wraps_round_a_cylinder_and_stays_as_in_rhino() {
        let (doc, processor) = applied(Mesh::mesh_plane(&Frame::world(), [10.0, 10.0], [2, 2]));
        assert!(!processor.is_running());
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3);
        let wrapped = objects[2].shape.mesh().unwrap();
        assert_eq!((wrapped.vertex_count(), wrapped.face_count()), (9, 4));
        assert!(
            wrapped
                .vertices()
                .iter()
                .all(|p| (p[0].hypot(p[1]) - 5.0).abs() < 1e-6)
        );
    }

    #[test]
    fn a_trimmed_face_takes_the_mesh_by_the_surface_under_its_trim() {
        let mut doc = Document::default();
        let m = doc.add_shape(Shape::Mesh(Mesh::mesh_plane(
            &Frame::world(),
            [10.0, 10.0],
            [2, 2],
        )));
        let disc = Body::planar(&[Curve::circle([0.0; 3], 5.0).unwrap()]).unwrap();
        assert!(disc.face_is_trimmed(0).unwrap());
        let s = doc.add_body(disc);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "applymesh");
        doc.select(&[m]);
        processor.submit(&mut doc, "");
        doc.select(&[s]);
        processor.submit(&mut doc, "");
        // The plane under the circle is bigger than the circle, so the mesh is wrapped onto the
        // whole plane, not cut to the disc: its corners are not inside the radius-5 circle.
        let wrapped = doc.state().objects[2].shape.mesh().unwrap();
        assert_eq!(wrapped.vertex_count(), 9);
        assert!(
            wrapped
                .vertices()
                .iter()
                .any(|p| p[0].hypot(p[1]) > 5.0 + 1e-6)
        );
    }

    #[test]
    fn a_mesh_without_texture_coordinates_makes_nothing() {
        let bare = Mesh::new(
            vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            &[[0, 1, 2]],
        )
        .unwrap();
        let (doc, _) = applied(bare);
        assert_eq!(doc.state().objects.len(), 2);
    }
}
