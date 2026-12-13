//! Rhino 8's `PlanarMesh`, as far as Curva matches it (the rule and its known differences are in
//! `curva_mesh`'s `mesh_planar.rs`): each closed polyline gives a mesh of its own on its layer, as
//! MeshPolyline does; a rectangle is filled with a quad grid and any other outline with triangles.
//! Other curves are left out.

use super::polyline::corners;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_mesh::Mesh;

/// The recipe.
#[derive(Default)]
pub struct PlanarMesh;

impl Recipe for PlanarMesh {
    const NAME: &'static str = "planarmesh";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.planarmesh.objects").curves()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let chosen = objects(cx, 0);
        let mut made = Made::default();
        for object in &cx.doc.state().objects {
            if !chosen.contains(&object.id) {
                continue;
            }
            let Some(points) = object.curve().and_then(corners) else {
                continue;
            };
            let mesh = Mesh::planar_from_polyline(&points)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            made.derived.push(Derived {
                shape: Shape::Mesh(mesh),
                from: object.id,
                history: None,
            });
        }
        if made.derived.is_empty() {
            return Err(Message::new("error.planarmesh_none"));
        }
        made.message = Some(Message::with(
            "done.planarmesh",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_kernel::{Curve, Point};

    fn rectangle(w: f64, h: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]]
    }

    /// The face counts of the meshes PlanarMesh makes from these curves, and how many were quads.
    fn made(curves: Vec<Curve>) -> Vec<(usize, usize)> {
        let mut doc = Document::default();
        let ids: Vec<u64> = curves.into_iter().map(|c| doc.add(c)).collect();
        doc.select(&ids);
        run(&mut doc, &["planarmesh"]);
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Mesh(m) => Some((
                    m.faces().count(),
                    m.faces().filter(|f| f.len() == 4).count(),
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_square_gives_a_quad_grid_of_four_cells_a_side() {
        let curve = Curve::polyline(rectangle(8.0, 8.0), true).unwrap();
        assert_eq!(made(vec![curve]), vec![(16, 16)]);
    }

    #[test]
    fn an_outline_that_is_not_a_rectangle_gives_triangles() {
        let l = vec![
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 2.0, 0.0],
            [2.0, 2.0, 0.0],
            [2.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ];
        let curve = Curve::polyline(l, true).unwrap();
        let counts = made(vec![curve]);
        assert_eq!(counts.len(), 1);
        assert_eq!(counts[0].1, 0, "no quads on an L");
    }

    #[test]
    fn open_polylines_and_circles_make_nothing() {
        let open = Curve::polyline(rectangle(2.0, 2.0), false).unwrap();
        let circle = Curve::circle([0.0; 3], 1.0).unwrap();
        assert!(made(vec![open, circle]).is_empty());
    }

    /// PlanarMesh has no preview: it asks for the outlines and makes the meshes at once, as Rhino
    /// does, so nothing is shown while it asks and the model changes only once they are chosen.
    #[test]
    fn nothing_is_previewed_while_the_outlines_are_asked_for() {
        let mut doc = Document::default();
        let id = doc.add(Curve::polyline(rectangle(4.0, 2.0), true).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "planarmesh");
        assert!(processor.is_running());
        assert!(
            processor
                .preview(&doc, Some([2.0, 1.0, 0.0]), "")
                .is_empty()
        );
        assert_eq!(
            doc.state().objects.len(),
            1,
            "nothing changes while it asks"
        );
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(
            doc.state().objects.len(),
            2,
            "the mesh comes once the outline is chosen"
        );
    }
}
