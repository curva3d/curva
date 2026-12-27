//! `ExtractMeshFacesByEdgeLength`: the faces of one mesh with an edge shorter, or longer, than a
//! length, taken out into a mesh of their own, as Rhino 8 does (measured 14 December 2026). The
//! geometry comes from `curva-mesh` (`mesh_faces_by_edge_length.rs`); this command chooses the mesh
//! and puts the results back. The options are remembered for the document (Rhino keeps them for
//! the profile).

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;

/// `SelectFaces`: whether a face needs an edge at most, or at least, the length.
const SELECT: &str = "SelectFaces";
/// The two answers to `SelectFaces`, as Rhino names them.
const SHORTER: &str = "ShorterThanEdgeLength";
const LONGER: &str = "LongerThanEdgeLength";
/// `EdgeLength`: the length compared with, itself included either way.
const LENGTH: &str = "EdgeLength";
/// `MakeCopy`: Yes copies the faces and leaves the mesh whole.
const MAKE_COPY: &str = "MakeCopy";

/// `ExtractMeshFacesByEdgeLength`: the faces of a mesh picked by their edges' lengths.
#[derive(Default)]
pub struct ExtractMeshFacesByEdgeLength;

impl Recipe for ExtractMeshFacesByEdgeLength {
    const NAME: &'static str = "extractmeshfacesbyedgelength";
    // Rhino's own starting length is not known: a Rhino that has run the command shows the last
    // one used.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(SELECT, SHORTER),
        OptionDef::distance(LENGTH, 1.0, true),
        OptionDef::toggle(MAKE_COPY, false),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            // As Rhino asks: the mesh first, then the options.
            StepDef::objects("prompt.extractmeshfacesbyedgelength.mesh")
                .one()
                .offering(&[]),
            StepDef::accepting_options("prompt.extractmeshfacesbyedgelength.options"),
        ]
    }

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == SELECT).then(|| vec![SHORTER.to_owned(), LONGER.to_owned()])
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let length = cx.number(LENGTH);
        let longer = cx.name(SELECT) == LONGER;
        let copy = cx.toggle(MAKE_COPY);
        let mut made = Made::default();
        for (id, mesh) in meshes(cx) {
            let chosen = if longer {
                mesh.faces_with_an_edge_at_least(length)
            } else {
                mesh.faces_with_an_edge_at_most(length)
            };
            // Rhino does nothing, and says nothing, when no face fits, or when every face does
            // and it was to take them out.
            if chosen.is_empty() || (!copy && chosen.len() == mesh.face_count()) {
                continue;
            }
            let (taken, rest) = mesh.split_off(&chosen);
            let done = if copy {
                "done.copymeshfacesbyedgelength"
            } else {
                "done.extractmeshfacesbyedgelength"
            };
            made.message = Some(Message::with(done, vec![taken.face_count().to_string()]));
            made.derived.push(Derived {
                shape: Shape::Mesh(taken),
                from: id,
                history: None,
            });
            if !copy {
                made.replace.push((id, Shape::Mesh(rest)));
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::Mesh;

    /// The mesh measured in Rhino 8: quads of 10 × 10, 2 × 10, 1 × 3 and 6 × 6, side by side.
    fn four_quads() -> Mesh {
        let mut points = Vec::new();
        let mut faces = Vec::new();
        let mut x = 0.0;
        for (w, h) in [(10.0, 10.0), (2.0, 10.0), (1.0, 3.0), (6.0, 6.0)] {
            let first = points.len() as u32;
            points.extend([
                [x, 0.0, 0.0],
                [x + w, 0.0, 0.0],
                [x + w, h, 0.0],
                [x, h, 0.0],
            ]);
            faces.push(vec![first, first + 1, first + 2, first + 3]);
            x += w + 5.0;
        }
        Mesh::new(points, &faces).unwrap()
    }

    /// Runs the command on the four quads with `typed` at the options, and gives the face counts
    /// of the meshes left in the model, sorted.
    fn extract(typed: &[&str]) -> Vec<usize> {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(four_quads()));
        let mut processor = run(&mut doc, &["extractmeshfacesbyedgelength"]);
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        for word in typed {
            processor.submit(&mut doc, word);
        }
        processor.submit(&mut doc, "");
        let mut counts: Vec<usize> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.shape.mesh().map(Mesh::face_count))
            .collect();
        counts.sort_unstable();
        counts
    }

    #[test]
    fn shorter_takes_the_faces_with_a_short_edge() {
        assert_eq!(extract(&["EdgeLength=3"]), vec![2, 2]);
    }

    #[test]
    fn longer_takes_the_faces_with_a_long_edge() {
        let typed = ["SelectFaces=LongerThanEdgeLength", "EdgeLength=6"];
        assert_eq!(extract(&typed), vec![1, 3]);
    }

    #[test]
    fn a_length_every_face_fits_leaves_the_mesh_whole() {
        assert_eq!(extract(&["EdgeLength=100"]), vec![4]);
    }

    #[test]
    fn make_copy_keeps_the_mesh_and_adds_the_faces() {
        assert_eq!(extract(&["EdgeLength=3", "MakeCopy=Yes"]), vec![2, 4]);
        assert_eq!(extract(&["EdgeLength=100", "MakeCopy=Yes"]), vec![4, 4]);
    }
}
