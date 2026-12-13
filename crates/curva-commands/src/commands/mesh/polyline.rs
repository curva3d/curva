//! Rhino 8's `MeshPolyline` (#847), on `curva-mesh`'s `mesh_polyline.rs`: each closed polyline gives
//! a mesh of its own on its layer, nested ones too, and the polyline stays. Other curves are left
//! out.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Curve, Point};
use curva_mesh::Mesh;

/// A closed polyline's corners, each once; `None` for any other curve.
pub(crate) fn corners(curve: &Curve) -> Option<Vec<Point>> {
    let Curve::Polyline { points, closed } = curve else {
        return None;
    };
    let mut points = points.clone();
    points.dedup();
    let returns = points.len() > 1 && points.first() == points.last();
    if returns {
        points.pop();
    }
    ((*closed || returns) && points.len() > 2).then_some(points)
}

/// The recipe.
#[derive(Default)]
pub struct MeshPolyline;

impl Recipe for MeshPolyline {
    const NAME: &'static str = "meshpolyline";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.meshpolyline.objects").curves()]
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
            let mesh = Mesh::from_polyline(&points)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            made.derived.push(Derived {
                shape: Shape::Mesh(mesh),
                from: object.id,
                history: None,
            });
        }
        if made.derived.is_empty() {
            return Err(Message::new("error.meshpolyline_none"));
        }
        made.message = Some(Message::with(
            "done.meshpolyline",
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

    fn square(size: f64) -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [size, 0.0, 0.0],
            [size, size, 0.0],
            [0.0, size, 0.0],
        ]
    }

    /// The meshes MeshPolyline makes from these curves.
    fn meshes(curves: Vec<Curve>) -> (usize, usize) {
        let mut doc = Document::default();
        let ids: Vec<u64> = curves.into_iter().map(|c| doc.add(c)).collect();
        doc.select(&ids);
        run(&mut doc, &["meshpolyline"]);
        let objects = &doc.state().objects;
        let made = objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Mesh(_)))
            .count();
        (objects.len() - made, made)
    }

    #[test]
    fn each_closed_polyline_gives_a_mesh_and_stays_as_in_rhino() {
        let nested = [9.0, 3.0].map(|s| Curve::polyline(square(s), true).unwrap());
        assert_eq!(meshes(nested.to_vec()), (2, 2));
    }

    #[test]
    fn a_polyline_drawn_back_to_its_start_counts_as_closed() {
        let mut points = square(2.0);
        points.push(points[0]);
        assert_eq!(
            meshes(vec![Curve::polyline(points, false).unwrap()]),
            (1, 1)
        );
    }

    #[test]
    fn open_polylines_and_circles_make_nothing() {
        let open = Curve::polyline(square(2.0), false).unwrap();
        let circle = Curve::circle([0.0; 3], 1.0).unwrap();
        assert_eq!(meshes(vec![open, circle]), (2, 0));
    }
}
