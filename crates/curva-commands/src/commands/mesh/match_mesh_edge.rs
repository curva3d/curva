//! MatchMeshEdge, as Rhino 8 has it (`rhino-reference.md`): open edges of the chosen meshes that lie
//! within the distance of each other are matched, and a vertex near another open edge splits that
//! edge's triangle. The work is `Mesh::with_edges_matched_across` in `curva-mesh`, which matches the chosen
//! meshes together, so an edge of one can match an edge of another. The distance is asked
//! for, and Enter keeps the last one, first the document's absolute tolerance. Rhino 8 matched a
//! gap of 0.0009 and not one of 0.0011 at the 0.001 tolerance, and matched 0.0011 with
//! DistanceToAdjust 0.5.

use super::check::meshes;
use crate::Message;
use crate::commands::arguments::number;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_mesh::Mesh;

/// Rhino's `MatchMeshEdge`: open edges within the distance are matched, in place.
#[derive(Default)]
pub struct MatchMeshEdge;

impl Recipe for MatchMeshEdge {
    const NAME: &'static str = "matchmeshedge";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let tolerance = cx.doc.state().unit.tolerance();
        vec![
            StepDef::objects("prompt.matchmeshedge.objects"),
            StepDef::number("prompt.matchmeshedge.distance")
                .remembered_length("DistanceToAdjust", tolerance),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let distance = number(cx, 1).unwrap_or_else(|| cx.doc.state().unit.tolerance());
        let chosen: Vec<&Mesh> = found.iter().map(|&(_, mesh)| mesh).collect();
        let matched = Mesh::with_edges_matched_across(&chosen, distance);
        let mut made = Made::default();
        for ((id, _), result) in found.iter().zip(matched) {
            if let Some(mesh) = result {
                made.replace.push((*id, Shape::Mesh(mesh)));
            }
        }
        made.message = Some(Message::new("done.matchmeshedge"));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::{Mesh, Point};

    /// One open quad from x0 to x1, y 0 to 1.
    fn quad(x0: f64, x1: f64) -> Mesh {
        let points: Vec<Point> = vec![
            [x0, 0.0, 0.0],
            [x1, 0.0, 0.0],
            [x1, 1.0, 0.0],
            [x0, 1.0, 0.0],
        ];
        Mesh::new(points, &[vec![0u32, 1, 2, 3]][..]).unwrap()
    }

    /// Two quads side by side: the first ends at x = 1, the second starts `gap` beyond it.
    fn pair(gap: f64) -> (Mesh, Mesh) {
        (quad(0.0, 1.0), quad(1.0 + gap, 2.0 + gap))
    }

    fn x_of(doc: &Document, id: u64, vertex: usize) -> f64 {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.mesh().unwrap().vertices()[vertex][0]
    }

    fn said(processor: &crate::Processor, message: &str) -> bool {
        processor.log().iter().any(|l| l.contains(message))
    }

    fn metres_pair(doc: &mut Document, gap: f64) -> (u64, u64) {
        doc.set_unit(curva_document::Unit::Metres, false);
        let (a, b) = pair(gap);
        let ida = doc.add_shape(Shape::Mesh(a));
        let idb = doc.add_shape(Shape::Mesh(b));
        doc.select(&[ida, idb]);
        (ida, idb)
    }

    #[test]
    fn a_gap_within_the_documents_tolerance_is_matched() {
        // Rhino 8 (metres, tolerance 0.001): a 0.0009 gap is matched. The near corners of the
        // second quad (vertices 0 and 3) move onto the first quad's edge; the far ones stay.
        let mut doc = Document::default();
        let (_, idb) = metres_pair(&mut doc, 0.0009);
        let processor = run(&mut doc, &["matchmeshedge", ""]);
        assert!(
            (x_of(&doc, idb, 0) - 1.0).abs() < 1e-9,
            "{:?}",
            processor.log()
        );
        assert!((x_of(&doc, idb, 3) - 1.0).abs() < 1e-9);
        assert!((x_of(&doc, idb, 1) - 2.0009).abs() < 1e-9);
        assert!(said(&processor, "Done."), "{:?}", processor.log());
    }

    #[test]
    fn a_gap_beyond_the_documents_tolerance_is_not_matched() {
        // Rhino 8 (metres, tolerance 0.001): a 0.0011 gap is not matched and nothing moves.
        let mut doc = Document::default();
        let (_, idb) = metres_pair(&mut doc, 0.0011);
        run(&mut doc, &["matchmeshedge", ""]);
        assert!((x_of(&doc, idb, 0) - 1.0011).abs() < 1e-9);
    }

    #[test]
    fn a_distance_asked_for_matches_a_gap_beyond_the_tolerance() {
        // Rhino 8 (metres): with DistanceToAdjust 0.5 the 0.0011 gap is matched.
        let mut doc = Document::default();
        let (_, idb) = metres_pair(&mut doc, 0.0011);
        run(&mut doc, &["matchmeshedge", "0.5"]);
        assert!((x_of(&doc, idb, 0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn undo_brings_the_gap_back() {
        let mut doc = Document::default();
        let (_, idb) = metres_pair(&mut doc, 0.0009);
        run(&mut doc, &["matchmeshedge", ""]);
        run(&mut doc, &["undo"]);
        assert!((x_of(&doc, idb, 0) - 1.0009).abs() < 1e-9);
    }
}
