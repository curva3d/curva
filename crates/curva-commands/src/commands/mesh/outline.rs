//! Rhino 8's `MeshOutline`, on `curva-mesh`'s `mesh_outline.rs`: the silhouette of each mesh chosen,
//! as a closed polyline on the current layer, seen along the last-used viewport's direction. The
//! meshes stay, and nothing is selected afterwards. Parallel only: in a perspective viewport the
//! parallel outline along its direction comes back and the command says so, because Rhino's
//! perspective outline is not matched. Curva outlines meshes only; Rhino also takes surfaces and
//! polysurfaces.

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::Curve;
use curva_mesh::OutlineLoop;

/// The curve for one loop: a polyline, closed when the loop closes.
fn curve_of(outline: OutlineLoop) -> Option<Curve> {
    Curve::polyline(outline.points, outline.closed).ok()
}

/// The recipe.
#[derive(Default)]
pub struct MeshOutline;

impl Recipe for MeshOutline {
    const NAME: &'static str = "meshoutline";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.meshoutline.objects")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let Some(view) = cx.doc.view() else {
            return Err(Message::new("error.meshoutline_view"));
        };
        let mut made = Made::default();
        for (_, mesh) in found {
            for outline in mesh.outline_parallel(view.forward) {
                if let Some(curve) = curve_of(outline) {
                    made.add.push(Shape::Curve(curve));
                }
            }
        }
        if !view.parallel {
            made.message = Some(Message::new("note.meshoutline_perspective"));
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;
    use curva_kernel::hidden::View;
    use curva_mesh::{Frame, Mesh};

    /// A parallel view looking straight down the Z axis, as the Top view does.
    fn top(parallel: bool) -> View {
        View {
            eye: [0.0, 0.0, 100.0],
            forward: [0.0, 0.0, -1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            parallel,
        }
    }

    /// The curves in the document, in order.
    fn curves(doc: &Document) -> Vec<Curve> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Curve(c) => Some(c.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_box_seen_from_above_is_one_closed_polyline() {
        // Measured in Rhino 8: one closed curve, length 40.0, flat in the Top view.
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            [10.0; 3],
            [1, 1, 1],
        )));
        doc.select(&[id]);
        doc.set_view(top(true));
        run(&mut doc, &["meshoutline"]);
        let outlines = curves(&doc);
        assert_eq!(outlines.len(), 1);
        assert!(matches!(outlines[0], Curve::Polyline { closed: true, .. }));
    }

    #[test]
    fn a_mesh_seen_edge_on_has_no_outline_and_no_error() {
        // Measured in Rhino 8: a quad in XZ seen from above gives no output and no message.
        let mut doc = Document::default();
        let quad = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 0.0, 10.0],
                [0.0, 0.0, 10.0],
            ],
            &[[0u32, 1, 2, 3]],
        )
        .unwrap();
        let id = doc.add_shape(Shape::Mesh(quad));
        doc.select(&[id]);
        doc.set_view(top(true));
        run(&mut doc, &["meshoutline"]);
        assert!(curves(&doc).is_empty());
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn a_perspective_view_gets_the_parallel_outline_along_its_direction() {
        // Parallel only: the same outline as the parallel view, with the command's note that
        // Rhino's perspective outline is not matched.
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            [10.0; 3],
            [1, 1, 1],
        )));
        doc.select(&[id]);
        doc.set_view(top(false));
        run(&mut doc, &["meshoutline"]);
        assert_eq!(curves(&doc).len(), 1);
    }

    #[test]
    fn a_curve_is_no_mesh_and_makes_nothing() {
        // The step takes any object. A curve is no mesh, so the command says so and changes nothing.
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap(),
        ));
        doc.select(&[id]);
        doc.set_view(top(true));
        run(&mut doc, &["meshoutline"]);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
