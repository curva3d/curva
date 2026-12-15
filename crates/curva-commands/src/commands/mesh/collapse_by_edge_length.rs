//! `CollapseMeshFacesByEdgeLength`: the edges of each chosen mesh that are shorter (or longer)
//! than a length are collapsed, as Rhino does. The geometry comes from `curva-mesh`
//! (`mesh_collapse_faces_by_edge_length.rs`, measured in Rhino 8); this command chooses the meshes
//! and puts the results back.
//!
//! Rhino 8 asks in the window "Collapse mesh faces by edge length" (read on screen on 14 December
//! 2026): "Edge length:" and "Select edges:", "Shorter than edge length" or "Longer than edge
//! length". The option names follow those words. The starting length (0, which collapses nothing
//! among the shorter edges) is Curva's.

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;

/// Whether the shorter or the longer edges are picked.
const SELECT_EDGES: &str = "SelectEdges";
/// The second value of `SelectEdges`.
const LONGER: &str = "LongerThanEdgeLength";
/// The length the edges are tested against.
const LENGTH: &str = "EdgeLength";

/// `CollapseMeshFacesByEdgeLength`: the chosen meshes with the edges the length picks collapsed.
#[derive(Default)]
pub struct CollapseMeshFacesByEdgeLength;

impl Recipe for CollapseMeshFacesByEdgeLength {
    const NAME: &'static str = "collapsemeshfacesbyedgelength";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::flip(SELECT_EDGES, "ShorterThanEdgeLength", LONGER),
        OptionDef::number(LENGTH, 0.0),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.collapsemeshfacesbyedgelength.objects").offering(&[]),
            StepDef::accepting_options("prompt.collapsemeshfacesbyedgelength.options"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let (longer, length) = (cx.name(SELECT_EDGES) == LONGER, cx.number(LENGTH));
        let mut made = Made::default();
        let mut collapsed = 0;
        for (id, mesh) in found {
            let (result, count) = mesh.with_faces_collapsed_by_edge_length(longer, length);
            collapsed += count;
            match result {
                // Nothing left of the mesh: the object goes.
                None => made.remove.push(id),
                Some(result) if count > 0 => made.replace.push((id, Shape::Mesh(result))),
                Some(_) => {}
            }
        }
        made.message = Some(Message::with(
            "done.collapsemeshedges",
            vec![collapsed.to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_mesh::{Frame, Mesh};

    /// A cube of 10 as six separate faces with edges of 10, and its id.
    fn cube() -> (Document, u64) {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            [10.0; 3],
            [1, 1, 1],
        )));
        (doc, id)
    }

    /// Selects `id`, types each of `typed` at the options and presses Enter.
    fn collapse(doc: &mut Document, id: u64, typed: &[&str]) {
        doc.select(&[id]);
        let mut processor = run(doc, &["collapsemeshfacesbyedgelength"]);
        for word in typed {
            processor.submit(doc, word);
        }
        processor.submit(doc, "");
    }

    #[test]
    fn the_starting_length_collapses_nothing() {
        let (mut doc, id) = cube();
        collapse(&mut doc, id, &[]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn a_length_that_takes_every_face_removes_the_mesh() {
        let (mut doc, id) = cube();
        collapse(&mut doc, id, &["EdgeLength=10"]);
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn longer_takes_the_faces_with_a_long_edge() {
        let (mut doc, id) = cube();
        collapse(
            &mut doc,
            id,
            &["SelectEdges=LongerThanEdgeLength", "EdgeLength=11"],
        );
        assert_eq!(doc.state().objects.len(), 1, "no edge is that long");
        collapse(&mut doc, id, &["EdgeLength=10"]);
        assert!(doc.state().objects.is_empty());
    }
}
