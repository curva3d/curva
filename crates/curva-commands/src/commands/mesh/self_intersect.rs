//! Rhino 8's `MeshSelfIntersect`, on `curva-mesh`'s `mesh_self_intersect.rs`: polylines where a mesh's
//! faces cut through each other, on the current layer. Measured in Rhino 8 on 13 and 14 December 2026:
//!
//! - At least one object, as Rhino asks again on Enter with none. Surfaces, solids and SubDs are meshed
//!   first, kept in memory only, as Rhino's prompt says.
//! - `Tolerance`: Auto (1e-7, as `MeshIntersect` takes it), Document, Zero. Two faces 0.0003 apart that do
//!   not cross give nothing at Auto and at Zero, and a polyline at Document (0.001).
//! - `CoplanarFaces`: Polylines, the first choice, outlines where two faces of one mesh overlap in one
//!   plane; Drop leaves them out; Mesh makes nothing, as Rhino 8 made no overlap mesh.
//! - Faces of two separate meshes are never compared.
//! - "A total of N intersections were computed.", N being the polylines made, even when 1.

use super::meshing::{mesh_objects, remembered_settings};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::Curve;
use curva_mesh::CoplanarFaces;

const TOLERANCE: &str = "Tolerance";
const COPLANAR_FACES: &str = "CoplanarFaces";
/// `Tolerance`'s choices, as Rhino 8 lists them.
const TOLERANCES: [&str; 3] = ["Auto", "Document", "Zero"];
/// `CoplanarFaces`' choices, as Rhino 8 lists them.
const COPLANAR_CHOICES: [&str; 3] = ["Drop", "Mesh", "Polylines"];
/// `Tolerance=Auto`'s distance, as `MeshIntersect` takes it.
const AUTO: f64 = 1e-7;

/// Rhino's `MeshSelfIntersect`: polylines where a mesh's faces cut through each other.
#[derive(Default)]
pub struct MeshSelfIntersect;

impl Recipe for MeshSelfIntersect {
    const NAME: &'static str = "meshselfintersect";
    // Rhino 8's options and their first choices, measured.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(TOLERANCE, "Auto"),
        OptionDef::name(COPLANAR_FACES, "Polylines"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let choices: &[&str] = match option {
            TOLERANCE => &TOLERANCES,
            COPLANAR_FACES => &COPLANAR_CHOICES,
            _ => return None,
        };
        Some(choices.iter().map(|&c| c.to_owned()).collect())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.meshselfintersect.objects").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let ids = objects(cx, 0);
        let (meshes, _) = mesh_objects(cx.doc, ids, &remembered_settings(cx.doc));
        if meshes.is_empty() {
            return Err(Message::new("error.meshselfintersect_none"));
        }
        let tolerance = match cx.name(TOLERANCE).as_str() {
            "Document" => cx.doc.state().unit.tolerance(),
            "Zero" => 0.0,
            _ => AUTO,
        };
        let coplanar = match cx.name(COPLANAR_FACES).as_str() {
            "Drop" => CoplanarFaces::Drop,
            "Mesh" => CoplanarFaces::Mesh,
            _ => CoplanarFaces::Polylines,
        };
        let mut made = Made::default();
        for (_, _, mesh) in meshes {
            for (points, closed) in mesh.self_intersections(tolerance, coplanar) {
                let curve = Curve::polyline(points, closed)
                    .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
                made.add.push(Shape::Curve(curve));
            }
        }
        made.message = Some(Message::with(
            "done.meshselfintersect",
            vec![made.add.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;
    use curva_mesh::Mesh;

    const A: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]];
    const CROSSING: [[f64; 3]; 3] = [[1.0, -1.0, -1.0], [1.0, 3.0, -1.0], [1.0, 1.0, 1.0]];

    /// A mesh of the given triangles, each with corners of its own.
    fn triangles(tris: &[[[f64; 3]; 3]]) -> Shape {
        let points: Vec<[f64; 3]> = tris.iter().flatten().copied().collect();
        let faces: Vec<Vec<u32>> = (0..tris.len() as u32)
            .map(|t| vec![3 * t, 3 * t + 1, 3 * t + 2])
            .collect();
        Shape::Mesh(Mesh::new(points, &faces[..]).unwrap())
    }

    /// SelfIntersect on these shapes: `options` typed first, then every shape chosen and Enter.
    /// The model, what was said, and whether the command still asks.
    fn self_intersect(shapes: Vec<Shape>, options: &[&str]) -> (Document, Vec<String>, bool) {
        let mut doc = Document::default();
        // Metres, as Rhino was measured: the Document tolerance is then 0.001.
        doc.set_unit(curva_document::Unit::Metres, false);
        let ids: Vec<u64> = shapes.into_iter().map(|s| doc.add_shape(s)).collect();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "meshselfintersect");
        for option in options {
            processor.submit(&mut doc, option);
        }
        doc.select(&ids);
        processor.submit(&mut doc, "");
        let asking = processor.is_running();
        (doc, processor.log().to_vec(), asking)
    }

    fn curves(doc: &Document) -> Vec<(Vec<[f64; 3]>, bool)> {
        let shapes = doc.state().objects.iter().map(|o| &o.shape);
        shapes
            .filter_map(|s| match s {
                Shape::Curve(Curve::Polyline { points, closed }) => Some((points.clone(), *closed)),
                _ => None,
            })
            .collect()
    }

    fn meshes(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.shape.mesh().is_some())
            .count()
    }

    fn said(log: &[String], words: &str) -> bool {
        log.iter().any(|line| line.contains(words))
    }

    fn has(points: &[[f64; 3]], p: [f64; 3]) -> bool {
        points
            .iter()
            .any(|q| (0..3).all(|k| (q[k] - p[k]).abs() < 1e-9))
    }

    #[test]
    fn a_crossing_in_one_mesh_gives_its_polyline_on_the_current_layer() {
        let mut doc = Document::default();
        let current = doc.current_layer();
        let elsewhere = doc.add_layer("MeshesHere".to_owned());
        doc.set_current_layer(elsewhere);
        let a = doc.add_shape(triangles(&[A, CROSSING]));
        doc.set_current_layer(current);
        doc.select(&[a]);
        let processor = crate::commands::run(&mut doc, &["meshselfintersect"]);
        let found = curves(&doc);
        assert_eq!(found.len(), 1, "{found:?}");
        let (points, closed) = &found[0];
        assert!(!closed && points.len() == 2);
        assert!(has(points, [1.0, 0.0, 0.0]) && has(points, [1.0, 1.0, 0.0]));
        let curve = doc
            .state()
            .objects
            .iter()
            .find(|o| o.shape.mesh().is_none());
        assert_eq!(curve.map(|o| o.layer), Some(current));
        assert_eq!(meshes(&doc), 1);
        assert!(
            said(processor.log(), "A total of 1 intersections were computed."),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn coplanar_overlap_is_outlined_left_out_or_kept_as_it_was() {
        // Two triangles of one mesh overlap in (1, 0, 0), (2, 0, 0), (1, 1, 0).
        let flat = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]];
        let overlapping = [[1.0, 0.0, 0.0], [3.0, 0.0, 0.0], [1.0, 2.0, 0.0]];
        let shapes = || vec![triangles(&[flat, overlapping])];
        let (doc, log, _) = self_intersect(shapes(), &[]);
        let found = curves(&doc);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1, "the outline closes");
        assert_eq!(found[0].0.len(), 3);
        assert!(has(&found[0].0, [2.0, 0.0, 0.0]) && has(&found[0].0, [1.0, 1.0, 0.0]));
        assert!(said(&log, "A total of 1 intersections were computed."));
        let (doc, log, _) = self_intersect(shapes(), &["CoplanarFaces", "Drop"]);
        assert!(curves(&doc).is_empty() && meshes(&doc) == 1);
        assert!(said(&log, "A total of 0 intersections were computed."));
        let (doc, _, _) = self_intersect(shapes(), &["CoplanarFaces", "Mesh"]);
        assert!(curves(&doc).is_empty());
        assert_eq!(meshes(&doc), 1, "no overlap mesh, as Rhino 8 made none");
    }

    #[test]
    fn faces_of_separate_meshes_are_not_compared() {
        // Two meshes, each one triangle, that cross each other: Rhino 8 gave nothing.
        let shapes = vec![triangles(&[A]), triangles(&[CROSSING])];
        let (doc, log, _) = self_intersect(shapes, &[]);
        assert!(curves(&doc).is_empty());
        assert!(said(&log, "A total of 0 intersections were computed."));
    }

    #[test]
    fn tolerance_document_takes_the_models_tolerance() {
        // Rhino 8, metres at 0.001: a base edge 0.0003 above a triangle, over it, with the apex 0.001 above.
        // Document gave the base edge over the other triangle; Auto and Zero gave nothing.
        let near = || {
            vec![triangles(&[
                [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
                [[1.0, -1.0, 0.0003], [1.0, 3.0, 0.0003], [1.0, 1.0, 0.001]],
            ])]
        };
        let (doc, log, _) = self_intersect(near(), &["Tolerance", "Document"]);
        let found = curves(&doc);
        assert_eq!(found.len(), 1, "{found:?}");
        let (points, closed) = &found[0];
        assert!(!*closed && points.len() == 2, "{found:?}");
        assert!(has(points, [1.0, 0.0, 0.0003]) && has(points, [1.0, 1.0, 0.0003]));
        assert!(said(&log, "A total of 1 intersections were computed."));
        let (doc, log, _) = self_intersect(near(), &[]);
        assert!(curves(&doc).is_empty());
        assert!(said(&log, "A total of 0 intersections were computed."));
    }

    #[test]
    fn one_mesh_is_enough_and_a_curve_alone_is_not_a_mesh() {
        let (_, _, asking) = self_intersect(vec![triangles(&[A])], &[]);
        assert!(!asking, "one mesh is enough");
        let line = Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap();
        let (doc, log, _) = self_intersect(vec![Shape::Curve(line)], &[]);
        assert!(said(&log, "MeshSelfIntersect needs a mesh"), "{log:?}");
        assert_eq!(doc.state().objects.len(), 1, "nothing made");
    }
}
