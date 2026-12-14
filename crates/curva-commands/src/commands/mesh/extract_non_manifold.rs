//! `ExtractNonManifoldMeshEdges`: the faces of one mesh that sit on an edge shared by too many
//! faces, taken out into a mesh of their own, as Rhino 8 does (measured 14 December 2026). Despite
//! its name it takes faces, not edges. The geometry comes from `curva-mesh`
//! (`mesh_extract_non_manifold.rs`); this command chooses the mesh and puts the results back. The
//! options are remembered for the document (Rhino keeps them for the profile).

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;

/// `ExtractHangingFacesOnly`: Yes takes only the faces that also have a naked edge.
const HANGING: &str = "ExtractHangingFacesOnly";
/// `MinimumFaceCount`: how many faces an edge needs before its faces are taken.
const LEAST: &str = "MinimumFaceCount";
/// Rhino takes no number under this: two faces on an edge is an ordinary edge.
const FEWEST: f64 = 3.0;

/// `ExtractNonManifoldMeshEdges`: the faces on a mesh's non-manifold edges, taken out.
#[derive(Default)]
pub struct ExtractNonManifoldMeshEdges;

impl Recipe for ExtractNonManifoldMeshEdges {
    const NAME: &'static str = "extractnonmanifoldmeshedges";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(HANGING, false),
        OptionDef::number(LEAST, FEWEST),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        // One mesh, and picking it runs the command, as in Rhino.
        vec![
            StepDef::objects("prompt.extractnonmanifoldmeshedges.mesh")
                .one()
                .offering(&[HANGING, LEAST]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let least = cx.number(LEAST).round().max(FEWEST) as usize;
        let mut made = Made::default();
        for (id, mesh) in found {
            let chosen = mesh.non_manifold_edge_faces(least, cx.toggle(HANGING));
            // Rhino does nothing, and says nothing, when there is no such face or when every face
            // of the mesh is one.
            if chosen.is_empty() || chosen.len() == mesh.face_count() {
                continue;
            }
            let (taken, rest) = mesh.split_off(&chosen);
            made.message = Some(Message::with(
                "done.extractnonmanifoldmeshedges",
                vec![taken.face_count().to_string()],
            ));
            made.derived.push(Derived {
                shape: Shape::Mesh(taken),
                from: id,
                history: None,
            });
            made.replace.push((id, Shape::Mesh(rest)));
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::Mesh;

    /// Three triangles on one edge and, if `more`, one on an ordinary edge of the first.
    fn fan(more: bool) -> Mesh {
        let mut points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [5.0, 10.0, 0.0],
            [5.0, -10.0, 0.0],
            [5.0, 0.0, 10.0],
        ];
        let mut faces = vec![vec![0, 1, 2], vec![1, 0, 3], vec![0, 1, 4]];
        if more {
            points.push([12.0, 8.0, 0.0]);
            faces.push(vec![1, 5, 2]);
        }
        Mesh::new(points, &faces).unwrap()
    }

    /// Runs the command with `typed` given at its prompt, then picks a new mesh of `mesh`.
    fn extract(mesh: Mesh, typed: &[&str]) -> (Document, Vec<usize>) {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(mesh));
        let mut processor = run(&mut doc, &["extractnonmanifoldmeshedges"]);
        for word in typed {
            processor.submit(&mut doc, word);
        }
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        let mut counts: Vec<usize> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.shape.mesh().map(Mesh::face_count))
            .collect();
        counts.sort_unstable();
        (doc, counts)
    }

    #[test]
    fn the_faces_on_the_shared_edge_become_their_own_mesh() {
        assert_eq!(extract(fan(true), &[]).1, vec![1, 3]);
    }

    #[test]
    fn a_higher_minimum_leaves_an_edge_of_three_faces() {
        assert_eq!(extract(fan(true), &["MinimumFaceCount=4"]).1, vec![4]);
    }

    #[test]
    fn a_mesh_that_would_be_taken_whole_is_left_as_it_is() {
        assert_eq!(extract(fan(false), &[]).1, vec![3]);
    }

    #[test]
    fn a_mesh_selected_beforehand_runs_at_once() {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(fan(true)));
        doc.select(&[id]);
        run(&mut doc, &["extractnonmanifoldmeshedges"]);
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn undo_puts_the_faces_back() {
        let (mut doc, _) = extract(fan(true), &[]);
        run(&mut doc, &["undo"]);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
