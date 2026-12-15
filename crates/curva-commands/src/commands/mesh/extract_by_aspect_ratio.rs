//! `ExtractMeshFacesByAspectRatio`: the faces of one mesh at least as thin as a ratio, taken out
//! into a mesh of their own, as Rhino 8 does (measured 14 December 2026). The ratio comes from
//! `curva-mesh` (`mesh_faces_by_aspect_ratio.rs`); this command chooses the mesh and puts the
//! results back. The options are remembered for the document (Rhino keeps them for the profile).

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;

/// `AspectRatio`: a face is taken at this ratio or above.
const RATIO: &str = "AspectRatio";
/// `MakeCopy`: Yes copies the faces and leaves the mesh whole.
const MAKE_COPY: &str = "MakeCopy";

/// `ExtractMeshFacesByAspectRatio`: the faces of a mesh picked by how thin they are.
#[derive(Default)]
pub struct ExtractMeshFacesByAspectRatio;

impl Recipe for ExtractMeshFacesByAspectRatio {
    const NAME: &'static str = "extractmeshfacesbyaspectratio";
    // Rhino's own starting ratio is not known: a Rhino that has run the command shows the last
    // one used.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number(RATIO, 4.0),
        OptionDef::toggle(MAKE_COPY, false),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            // As Rhino asks: the mesh first, then the options.
            StepDef::objects("prompt.extractmeshfacesbyaspectratio.mesh")
                .one()
                .offering(&[]),
            StepDef::accepting_options("prompt.extractmeshfacesbyaspectratio.options"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let ratio = cx.number(RATIO);
        let copy = cx.toggle(MAKE_COPY);
        let mut made = Made::default();
        for (id, mesh) in meshes(cx) {
            let chosen = mesh.faces_with_rhino_aspect_ratio_at_least(ratio);
            // Rhino does nothing, and says nothing, when no face fits, or when every face does
            // and it was to take them out.
            if chosen.is_empty() || (!copy && chosen.len() == mesh.face_count()) {
                continue;
            }
            let (taken, rest) = mesh.split_off(&chosen);
            let done = if copy {
                "done.copymeshfacesbyaspectratio"
            } else {
                "done.extractmeshfacesbyaspectratio"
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

    /// Rectangles 1 high and 1, 3, 4 and 10 long, side by side: to Rhino, ratios of 2, about 3.3,
    /// 4.25 and 10.1.
    fn four_quads() -> Mesh {
        let mut points = Vec::new();
        let mut faces = Vec::new();
        let mut x = 0.0;
        for w in [1.0, 3.0, 4.0, 10.0] {
            let first = points.len() as u32;
            points.extend([
                [x, 0.0, 0.0],
                [x + w, 0.0, 0.0],
                [x + w, 1.0, 0.0],
                [x, 1.0, 0.0],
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
        let mut processor = run(&mut doc, &["extractmeshfacesbyaspectratio"]);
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
    fn the_thin_faces_are_taken_from_four_up() {
        assert_eq!(extract(&[]), vec![2, 2]);
        assert_eq!(extract(&["AspectRatio=5"]), vec![1, 3]);
    }

    #[test]
    fn a_ratio_every_face_reaches_leaves_the_mesh_whole() {
        assert_eq!(extract(&["AspectRatio=2"]), vec![4]);
        assert_eq!(extract(&["AspectRatio=50"]), vec![4]);
    }

    #[test]
    fn make_copy_keeps_the_mesh_and_adds_the_faces() {
        assert_eq!(extract(&["MakeCopy=Yes"]), vec![2, 4]);
        assert_eq!(extract(&["AspectRatio=1", "MakeCopy=Yes"]), vec![4, 4]);
    }
}
