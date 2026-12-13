//! Rhino 8's `SplitMeshWithCurve`, on `curva-mesh`'s `mesh_split_curve.rs`: select the meshes, then
//! the curves (polylines; other curves are left out), then Enter. Each mesh the curves cut is
//! replaced by its pieces, the first one in place and the others added; the curves stay. A mesh the
//! curves do not cut is left alone. What Rhino does differently is in the reference and the PR.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Curve, Point};
use curva_mesh::{Mesh, SplitCurveError};

/// The cutting polylines chosen: their points and whether each is closed.
fn cutters(cx: &Context<'_>) -> Vec<(Vec<Point>, bool)> {
    let ids = objects(cx, 1);
    cx.doc
        .state()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
        .filter_map(|o| match o.curve() {
            Some(Curve::Polyline { points, closed }) => Some((points.clone(), *closed)),
            _ => None,
        })
        .collect()
}

/// The command bar's words for a split that could not be made.
fn failed(error: &SplitCurveError) -> Message {
    match error {
        SplitCurveError::NotFlat => Message::new("error.splitmeshwithcurve_flat"),
        SplitCurveError::OffPlane => Message::new("error.splitmeshwithcurve_plane"),
        SplitCurveError::Dangling => Message::new("error.splitmeshwithcurve_ends"),
        SplitCurveError::NoCut => Message::new("error.splitmeshwithcurve_none"),
        SplitCurveError::Build(e) => Message::with("error.geometry", vec![e.to_string()]),
    }
}

/// The recipe.
#[derive(Default)]
pub struct SplitMeshWithCurve;

impl Recipe for SplitMeshWithCurve {
    const NAME: &'static str = "splitmeshwithcurve";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.splitmeshwithcurve.meshes")];
        if !cx.values.is_empty() {
            steps.push(
                StepDef::objects("prompt.splitmeshwithcurve.curves")
                    .curves()
                    .apart(),
            );
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.values.len() < 2 {
            return Ok(Made::default());
        }
        let ids = objects(cx, 0);
        let cuts = cutters(cx);
        let mut made = Made::default();
        let mut changed = 0;
        for object in &cx.doc.state().objects {
            if !ids.contains(&object.id) {
                continue;
            }
            let Some(mesh) = object.shape.mesh() else {
                continue;
            };
            let mut pieces: Vec<Mesh> = vec![mesh.clone()];
            let mut cut_here = false;
            for (points, closed) in &cuts {
                let mut next = Vec::new();
                for piece in &pieces {
                    match piece.split_with_polyline(points, *closed) {
                        Ok(parts) => {
                            cut_here = true;
                            next.extend(parts);
                        }
                        Err(SplitCurveError::NoCut) => next.push(piece.clone()),
                        Err(e) => return Err(failed(&e)),
                    }
                }
                pieces = next;
            }
            if !cut_here {
                continue;
            }
            changed += 1;
            let mut pieces = pieces.into_iter();
            if let Some(first) = pieces.next() {
                made.replace.push((object.id, Shape::Mesh(first)));
            }
            made.derived.extend(pieces.map(|m| Derived {
                shape: Shape::Mesh(m),
                from: object.id,
                history: None,
            }));
        }
        if changed == 0 {
            return Err(Message::new("error.splitmeshwithcurve_none"));
        }
        made.message = Some(Message::with(
            "done.splitmeshwithcurve",
            vec![changed.to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::{Document, Shape};
    use curva_kernel::{Curve, Point};
    use curva_mesh::Mesh;

    /// A 2 × 2 grid of quads on (0..4, 0..4), cells 2.0.
    fn grid() -> Mesh {
        let mut vertices: Vec<Point> = Vec::new();
        for j in 0..3 {
            for i in 0..3 {
                vertices.push([i as f64 * 2.0, j as f64 * 2.0, 0.0]);
            }
        }
        let mut faces: Vec<[u32; 4]> = Vec::new();
        for j in 0..2_u32 {
            for i in 0..2_u32 {
                let a = j * 3 + i;
                faces.push([a, a + 1, a + 4, a + 3]);
            }
        }
        Mesh::new(vertices, faces.as_slice()).unwrap()
    }

    /// Selects the first set, then the second, and runs the command on them.
    fn split(doc: &mut Document, first: &[u64], second: &[u64]) {
        let mut processor = Processor::default();
        doc.select(first);
        processor.submit(doc, "splitmeshwithcurve");
        doc.select(second);
        processor.submit(doc, "");
        assert!(!processor.is_running());
    }

    #[test]
    fn a_curve_across_a_mesh_makes_two_pieces_and_keeps_the_curve() {
        let mut doc = Document::default();
        let mesh = doc.add_shape(Shape::Mesh(grid()));
        let line =
            doc.add(Curve::polyline(vec![[-1.0, 3.0, 0.0], [5.0, 3.0, 0.0]], false).unwrap());
        split(&mut doc, &[mesh], &[line]);
        let meshes = doc
            .state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Mesh(_)))
            .count();
        assert_eq!(meshes, 2);
        assert_eq!(doc.state().objects.len(), 3, "the curve stays");
    }

    #[test]
    fn a_curve_that_misses_the_mesh_changes_nothing() {
        let mut doc = Document::default();
        let mesh = doc.add_shape(Shape::Mesh(grid()));
        let line =
            doc.add(Curve::polyline(vec![[-1.0, 10.0, 0.0], [5.0, 10.0, 0.0]], false).unwrap());
        split(&mut doc, &[mesh], &[line]);
        assert_eq!(doc.state().objects.len(), 2);
    }

    /// SplitMeshWithCurve has no preview: the cut is made once the curves are chosen with Enter, so
    /// there is no step at which a preview could show. Nothing is shown or cut while they are picked.
    #[test]
    fn nothing_is_previewed_while_the_curves_are_asked_for() {
        let mut doc = Document::default();
        let mesh = doc.add_shape(Shape::Mesh(grid()));
        let line =
            doc.add(Curve::polyline(vec![[-1.0, 3.0, 0.0], [5.0, 3.0, 0.0]], false).unwrap());
        let mut processor = Processor::default();
        doc.select(&[mesh]);
        processor.submit(&mut doc, "splitmeshwithcurve");
        assert!(processor.is_running());
        doc.select(&[line]);
        assert!(
            processor
                .preview(&doc, Some([2.0, 3.0, 0.0]), "")
                .is_empty()
        );
        assert_eq!(
            doc.state().objects.len(),
            2,
            "nothing is cut while the curves are asked for"
        );
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(
            doc.state().objects.len(),
            3,
            "the cut is made once the curves are chosen"
        );
    }
}
