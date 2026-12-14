//! `CollapseMeshFacesByArea`: the faces of each chosen mesh whose area lies in a band are
//! collapsed. The geometry comes from `curva-mesh` (`mesh_collapse_faces_by_area.rs`, measured in
//! Rhino 8); this command chooses the meshes and puts the results back.
//!
//! Rhino 8 asks for the limits in the window "Collapse mesh faces by area" (read on screen on
//! 14 December 2026): "Select faces larger than:" and "Select faces smaller than:", which are the
//! option names here, as in `ExtractMeshFacesByArea`. The starting values (0 and 0, which
//! collapse nothing) are Curva's: Rhino's window showed remembered ones.

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;

/// Faces above this area are collapsed.
const LARGER: &str = "SelectFacesLargerThan";
/// Faces up to and including this area are collapsed.
const SMALLER: &str = "SelectFacesSmallerThan";

/// `CollapseMeshFacesByArea`: the chosen meshes with every face in the area band collapsed.
#[derive(Default)]
pub struct CollapseMeshFacesByArea;

impl Recipe for CollapseMeshFacesByArea {
    const NAME: &'static str = "collapsemeshfacesbyarea";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number(LARGER, 0.0),
        OptionDef::number(SMALLER, 0.0),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.collapsemeshfacesbyarea.objects").offering(&[]),
            StepDef::accepting_options("prompt.collapsemeshfacesbyarea.options"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let (greater, less) = (cx.number(LARGER), cx.number(SMALLER));
        let mut made = Made::default();
        let mut collapsed = 0;
        for (id, mesh) in found {
            let (result, count) = mesh.with_faces_collapsed_by_area(less, greater);
            collapsed += count;
            match result {
                // Nothing left of the mesh: the object goes.
                None => made.remove.push(id),
                Some(result) if count > 0 => made.replace.push((id, Shape::Mesh(result))),
                Some(_) => {}
            }
        }
        made.message = Some(Message::with(
            "done.collapsemeshfaces",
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

    /// A cube of 10 as six separate faces of area 100, and its id.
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
        let mut processor = run(doc, &["collapsemeshfacesbyarea"]);
        for word in typed {
            processor.submit(doc, word);
        }
        processor.submit(doc, "");
    }

    fn face_counts(doc: &Document) -> Vec<usize> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| o.shape.mesh().map(Mesh::face_count))
            .collect()
    }

    #[test]
    fn the_starting_limits_collapse_nothing() {
        let (mut doc, id) = cube();
        collapse(&mut doc, id, &[]);
        assert_eq!(face_counts(&doc), vec![6]);
    }

    #[test]
    fn a_band_that_takes_every_face_removes_the_mesh() {
        let (mut doc, id) = cube();
        collapse(&mut doc, id, &["SelectFacesSmallerThan=200"]);
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn a_face_at_the_upper_limit_is_collapsed_and_one_at_the_lower_is_not() {
        let (mut doc, id) = cube();
        collapse(
            &mut doc,
            id,
            &["SelectFacesLargerThan=100", "SelectFacesSmallerThan=200"],
        );
        assert_eq!(face_counts(&doc), vec![6], "100 is not above 100");
        collapse(
            &mut doc,
            id,
            &["SelectFacesLargerThan=0", "SelectFacesSmallerThan=100"],
        );
        assert!(doc.state().objects.is_empty(), "100 is at most 100");
    }
}
