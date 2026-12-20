//! AddNgonsToMesh, as Rhino 8 has it (`rhino-reference.md`): the connected triangles of each chosen
//! mesh that lie in one plane are merged, each group into one n-gon. The work is
//! `Mesh::with_ngons_counted` in `curva-mesh`, with the document's absolute tolerance. Rhino's
//! exact prompt wording was not measured.

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;

/// Rhino's `AddNgonsToMesh`: coplanar connected triangles become n-gons, in place.
#[derive(Default)]
pub struct AddNgonsToMesh;

impl Recipe for AddNgonsToMesh {
    const NAME: &'static str = "addngonstomesh";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.addngonstomesh.objects")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let tolerance = cx.doc.state().unit.tolerance();
        let mut made = Made::default();
        let (mut faces, mut ngons) = (0, 0);
        for (id, mesh) in found {
            let (merged, merged_faces, merged_ngons) = mesh.with_ngons_counted(tolerance);
            if merged_ngons > 0 {
                made.replace.push((id, Shape::Mesh(merged)));
                faces += merged_faces;
                ngons += merged_ngons;
            }
        }
        made.message = Some(Message::with(
            "done.addngonstomesh",
            vec![faces.to_string(), ngons.to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::{Mesh, Point};

    /// Triangles (0, 1, 2) on z = 0 and (0, 2, 3), with corner 3 lifted `lift` off that plane.
    fn pair(size: f64, lift: f64) -> Mesh {
        Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [size, 0.0, 0.0],
                [size, size, 0.0],
                [0.0, size, lift],
            ],
            &[vec![0u32, 1, 2], vec![0, 2, 3]][..],
        )
        .unwrap()
    }

    /// Eight triangles round a hole in a flat square, the ring Rhino 8 was measured on.
    fn ring() -> Mesh {
        let outer = [
            [0.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [30.0, 30.0, 0.0],
            [0.0, 30.0, 0.0],
        ];
        let inner = [
            [10.0, 10.0, 0.0],
            [20.0, 10.0, 0.0],
            [20.0, 20.0, 0.0],
            [10.0, 20.0, 0.0],
        ];
        let points: Vec<Point> = outer.into_iter().chain(inner).collect();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for i in 0..4_u32 {
            let j = (i + 1) % 4;
            faces.push(vec![i, j, 4 + j]);
            faces.push(vec![i, 4 + j, 4 + i]);
        }
        Mesh::new(points, &faces[..]).unwrap()
    }

    fn mesh(doc: &Document, id: u64) -> &Mesh {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.mesh().unwrap()
    }

    fn said(processor: &crate::Processor, message: &str) -> bool {
        processor.log().iter().any(|l| l.contains(message))
    }

    #[test]
    fn a_pair_within_the_documents_tolerance_merges_into_one_quad() {
        // Rhino 8 (measured in a metres document, tolerance 0.001): a corner 0.0009 off the plane
        // merges.
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        let id = doc.add_shape(Shape::Mesh(pair(10.0, 0.0009)));
        doc.select(&[id]);
        let processor = run(&mut doc, &["addngonstomesh"]);
        assert_eq!(mesh(&doc, id).face_count(), 1);
        assert!(
            said(&processor, "Merged 2 faces into 1 n-gons."),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn a_corner_beyond_the_documents_tolerance_stays_apart() {
        // Rhino 8 (measured in a metres document, tolerance 0.001): a corner 0.0011 off the plane
        // does not merge. A new model starts in millimetres, whose tolerance is 0.01.
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        let id = doc.add_shape(Shape::Mesh(pair(10.0, 0.0011)));
        doc.select(&[id]);
        run(&mut doc, &["addngonstomesh"]);
        assert_eq!(mesh(&doc, id).face_count(), 2);
    }

    #[test]
    fn in_a_millimetre_model_a_corner_within_the_tolerance_merges() {
        // The same real-size mesh as a metres model with a corner 0.000005 m off the plane: 10 m
        // across, the corner 0.005 mm off. Both units merge it.
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(pair(10_000.0, 0.005)));
        doc.select(&[id]);
        run(&mut doc, &["addngonstomesh"]);
        assert_eq!(mesh(&doc, id).face_count(), 1);
    }

    #[test]
    fn in_a_millimetre_model_a_corner_beyond_the_tolerance_stays_apart() {
        // The same real-size mesh as the 0.0011 metres test above: 10 m across, the corner 1.1 mm
        // off the plane, beyond the millimetres tolerance of 0.01. Both units keep it apart.
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(pair(10_000.0, 1.1)));
        doc.select(&[id]);
        run(&mut doc, &["addngonstomesh"]);
        assert_eq!(mesh(&doc, id).face_count(), 2);
    }

    #[test]
    fn a_ring_stays_as_its_triangles_grouped_with_its_loops() {
        // Rhino 8 (measured): "8 faces were merged into 1 n-gons". A face cannot have a hole, so the
        // eight triangles stay, and the group keeps the outer loop and the hole's loop.
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(ring()));
        doc.select(&[id]);
        let processor = run(&mut doc, &["addngonstomesh"]);
        assert_eq!(mesh(&doc, id).face_count(), 8);
        assert_eq!(mesh(&doc, id).ngon_groups().len(), 1);
        assert!(
            said(&processor, "Merged 8 faces into 1 n-gons."),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn undo_brings_the_triangles_back() {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(pair(10.0, 0.0009)));
        doc.select(&[id]);
        run(&mut doc, &["addngonstomesh"]);
        run(&mut doc, &["undo"]);
        assert_eq!(mesh(&doc, id).face_count(), 2);
    }
}
