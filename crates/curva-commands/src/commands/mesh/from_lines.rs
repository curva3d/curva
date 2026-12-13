//! Rhino 8's `MeshFromLines`, on `curva-mesh`'s `mesh_from_lines.rs`: each closed loop of three or
//! four lines chosen gives a face; a loop with more sides than MaxSidesPerFace, or an open chain,
//! gives none. With DeleteInput on, every chosen line goes once a face is made, as Rhino does
//! (measured: an open chain among the lines goes too), and nothing goes when no face is made. The
//! mesh goes on the current layer (OutputLayer=Current).

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Curve, Point};
use curva_mesh::Mesh;

const MAX_SIDES: &str = "MaxSidesPerFace";
const DELETE_INPUT: &str = "DeleteInput";

/// A line's two ends; `None` for any other curve.
fn segment(curve: &Curve) -> Option<(Point, Point)> {
    match curve {
        Curve::Line { start, end } => Some((*start, *end)),
        _ => None,
    }
}

/// The recipe.
#[derive(Default)]
pub struct MeshFromLines;

impl Recipe for MeshFromLines {
    const NAME: &'static str = "meshfromlines";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::whole(MAX_SIDES, 4, 3, 4),
        OptionDef::toggle(DELETE_INPUT, false),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.meshfromlines.objects")
                .curves()
                .at_least(3)
                .offering(&[MAX_SIDES, DELETE_INPUT]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let chosen = objects(cx, 0);
        let mut lines = Vec::new();
        let mut segments = Vec::new();
        for object in &cx.doc.state().objects {
            if !chosen.contains(&object.id) {
                continue;
            }
            if let Some(ends) = object.curve().and_then(segment) {
                lines.push(object.id);
                segments.push(ends);
            }
        }
        let max_sides = cx.number(MAX_SIDES) as usize;
        let mesh = Mesh::from_line_loops(&segments, max_sides)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        let Some(mesh) = mesh else {
            return Err(Message::new("error.meshfromlines_none"));
        };
        let counts = vec![
            mesh.face_count().to_string(),
            mesh.vertices().len().to_string(),
        ];
        let remove = if cx.toggle(DELETE_INPUT) {
            lines
        } else {
            Vec::new()
        };
        Ok(Made {
            add: vec![Shape::Mesh(mesh)],
            remove,
            message: Some(Message::with("done.meshfromlines", counts)),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_kernel::{Curve, Point};

    /// The lines round a closed loop through these points.
    fn loop_lines(points: &[Point]) -> Vec<Curve> {
        let n = points.len();
        (0..n)
            .map(|i| Curve::line(points[i], points[(i + 1) % n]).unwrap())
            .collect()
    }

    /// Runs MeshFromLines on these curves and returns the document.
    fn make(curves: Vec<Curve>) -> Document {
        let mut doc = Document::default();
        let ids: Vec<u64> = curves.into_iter().map(|c| doc.add(c)).collect();
        doc.select(&ids);
        run(&mut doc, &["meshfromlines"]);
        doc
    }

    fn meshes(doc: &Document) -> Vec<(usize, usize)> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Mesh(m) => Some((m.face_count(), m.vertices().len())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_triangle_loop_and_a_square_loop_make_one_mesh_of_two_faces() {
        let triangle = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
        let square = [
            [20.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [30.0, 10.0, 0.0],
            [20.0, 10.0, 0.0],
        ];
        let mut curves = loop_lines(&triangle);
        curves.extend(loop_lines(&square));
        let doc = make(curves);
        // Measured in Rhino 8: one mesh, two faces, seven vertices; the lines stay.
        assert_eq!(meshes(&doc), vec![(2, 7)]);
        // Seven lines stay, and the mesh is added.
        assert_eq!(doc.state().objects.len(), 8);
    }

    #[test]
    fn a_pentagon_loop_makes_nothing() {
        // Measured in Rhino 8: "Lines did not form any polygon."
        let pentagon: Vec<Point> = (0..5)
            .map(|k| {
                let a = 2.0 * std::f64::consts::PI * k as f64 / 5.0;
                [10.0 * a.cos(), 10.0 * a.sin(), 0.0]
            })
            .collect();
        let doc = make(loop_lines(&pentagon));
        assert!(meshes(&doc).is_empty());
        assert_eq!(doc.state().objects.len(), 5);
    }
}
