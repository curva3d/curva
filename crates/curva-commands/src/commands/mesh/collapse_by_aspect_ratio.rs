//! `CollapseMeshFacesByAspectRatio`: the thin triangles of each chosen mesh are collapsed. The
//! geometry comes from `curva-mesh` (`mesh_collapse_faces_by_aspect_ratio.rs`, measured in
//! Rhino 8); this command chooses the meshes and puts the results back.
//!
//! Rhino 8 asks in the window "Collapse mesh faces by aspect ratio" (read on screen on
//! 14 December 2026): "Aspect ratio:" 3 "to 1", which is the option name and starting value here.
//! Quads are left alone, which is a known difference: Rhino's window selected quad faces too.

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;

/// Triangles at least this many times longer than they are high are collapsed.
const RATIO: &str = "AspectRatio";

/// `CollapseMeshFacesByAspectRatio`: the chosen meshes with their thin triangles collapsed.
#[derive(Default)]
pub struct CollapseMeshFacesByAspectRatio;

impl Recipe for CollapseMeshFacesByAspectRatio {
    const NAME: &'static str = "collapsemeshfacesbyaspectratio";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::number(RATIO, 3.0)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.collapsemeshfacesbyaspectratio.objects").offering(&[]),
            StepDef::accepting_options("prompt.collapsemeshfacesbyaspectratio.options"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let found = meshes(cx);
        if found.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        let ratio = cx.number(RATIO);
        let mut made = Made::default();
        let mut collapsed = 0;
        for (id, mesh) in found {
            let (result, count) = mesh.with_faces_collapsed_by_aspect_ratio(ratio);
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
    use curva_mesh::Mesh;

    /// One triangle of aspect ratio 5 (base 5, height 1), and its id.
    fn thin_triangle() -> (Document, u64) {
        let mut doc = Document::default();
        let points = vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0], [2.5, 1.0, 0.0]];
        let faces: [Vec<u32>; 1] = [vec![0, 1, 2]];
        let id = doc.add_shape(Shape::Mesh(Mesh::new(points, &faces[..]).unwrap()));
        (doc, id)
    }

    /// Selects `id`, types each of `typed` at the options and presses Enter.
    fn collapse(doc: &mut Document, id: u64, typed: &[&str]) {
        doc.select(&[id]);
        let mut processor = run(doc, &["collapsemeshfacesbyaspectratio"]);
        for word in typed {
            processor.submit(doc, word);
        }
        processor.submit(doc, "");
    }

    #[test]
    fn the_starting_ratio_takes_a_thinner_triangle() {
        let (mut doc, id) = thin_triangle();
        collapse(&mut doc, id, &[]);
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn a_higher_ratio_leaves_it() {
        let (mut doc, id) = thin_triangle();
        collapse(&mut doc, id, &["AspectRatio=6"]);
        assert_eq!(doc.state().objects.len(), 1);
    }
}
