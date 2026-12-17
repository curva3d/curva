//! `ExtractMeshFacesByDraftAngle`: the faces of one mesh whose angle from the camera lies in a
//! range, taken out into a mesh of their own, as Rhino 8 does (measured 14 December 2026). The
//! angles come from `curva-mesh` (`mesh_faces_by_draft_angle.rs`); this command chooses the mesh,
//! reads the last-used view and puts the results back. The options are remembered for the document
//! (Rhino keeps them for the profile).

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;

/// The smallest angle from the camera a face is taken at, in degrees, itself included.
const START: &str = "StartAngleFromCameraDir";
/// The largest angle, itself included.
const END: &str = "EndAngleFromCameraDir";
/// `MakeCopy`: Yes copies the faces and leaves the mesh whole.
const MAKE_COPY: &str = "MakeCopy";

/// `ExtractMeshFacesByDraftAngle`: the faces of a mesh picked by how they face the view.
#[derive(Default)]
pub struct ExtractMeshFacesByDraftAngle;

impl Recipe for ExtractMeshFacesByDraftAngle {
    const NAME: &'static str = "extractmeshfacesbydraftangle";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number(START, 0.0),
        OptionDef::number(END, 89.0),
        OptionDef::toggle(MAKE_COPY, false),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            // As Rhino asks: the mesh first, then the options.
            StepDef::objects("prompt.extractmeshfacesbydraftangle.mesh")
                .one()
                .offering(&[]),
            StepDef::accepting_options("prompt.extractmeshfacesbydraftangle.options"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (start, end) = (cx.number(START), cx.number(END));
        let copy = cx.toggle(MAKE_COPY);
        // With no view, as from a script, the faces are seen from above.
        let toward_camera = cx
            .doc
            .view()
            .map_or([0.0, 0.0, 1.0], |view| view.forward.map(|c| -c));
        let mut made = Made::default();
        for (id, mesh) in meshes(cx) {
            let chosen = mesh.faces_with_angle_from_camera_between(toward_camera, start, end);
            // Rhino does nothing, and says nothing, when no face fits, or when every face does
            // and it was to take them out.
            if chosen.is_empty() || (!copy && chosen.len() == mesh.face_count()) {
                continue;
            }
            let (taken, rest) = mesh.split_off(&chosen);
            let done = if copy {
                "done.copymeshfacesbydraftangle"
            } else {
                "done.extractmeshfacesbydraftangle"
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
    use curva_kernel::hidden::View;
    use curva_mesh::{Frame, Mesh};

    /// Runs the command on a box with `typed` at the options, seen along `forward` if given, and
    /// gives the face counts of the meshes left in the model, sorted.
    fn extract(forward: Option<[f64; 3]>, typed: &[&str]) -> Vec<usize> {
        let mut doc = Document::default();
        if let Some(forward) = forward {
            doc.set_view(View {
                eye: forward.map(|c| -100.0 * c),
                forward,
                right: [1.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                parallel: true,
            });
        }
        let boxed = Mesh::mesh_box(&Frame::world(), [10.0, 10.0, 10.0], [1, 1, 1]);
        let id = doc.add_shape(Shape::Mesh(boxed));
        let mut processor = run(&mut doc, &["extractmeshfacesbydraftangle"]);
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
    fn from_above_the_top_of_a_box_is_taken() {
        assert_eq!(extract(None, &[]), vec![1, 5]);
        assert_eq!(extract(Some([0.0, 0.0, -1.0]), &[]), vec![1, 5]);
    }

    #[test]
    fn the_view_decides_which_faces_are_taken() {
        // Looking down at 45 degrees onto one side: the top and that wall face the eye.
        let h = std::f64::consts::FRAC_1_SQRT_2;
        assert_eq!(extract(Some([-h, 0.0, -h]), &[]), vec![2, 4]);
    }

    #[test]
    fn a_range_every_face_fits_leaves_the_mesh_whole_and_make_copy_copies_it() {
        assert_eq!(extract(None, &["EndAngleFromCameraDir=180"]), vec![6]);
        let typed = ["EndAngleFromCameraDir=180", "MakeCopy=Yes"];
        assert_eq!(extract(None, &typed), vec![6, 6]);
    }
}
