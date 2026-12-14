//! `ExtractDuplicateMeshFaces`: the faces of each chosen mesh that have a copy in it (the same
//! corners), taken out into a mesh of their own, as `ExtractMeshFaces` does. By default the last copy
//! of each group stays in the mesh; with `SelectAllDuplicates=Yes` every copy is taken out (measured in
//! Rhino 8). The option is remembered for the document (Rhino keeps it for the profile). The geometry
//! comes from `curva-mesh` (`mesh_duplicate_faces.rs`); this command chooses the meshes and puts the
//! results back.

use super::check::meshes;
use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;

/// `SelectAllDuplicates`: Yes takes out every copy, not only all but the last of each group.
const SELECT_ALL: &str = "SelectAllDuplicates";

/// `ExtractDuplicateMeshFaces`: the duplicate faces of the chosen meshes, taken out into meshes of
/// their own.
#[derive(Default)]
pub struct ExtractDuplicateMeshFaces;

impl Recipe for ExtractDuplicateMeshFaces {
    const NAME: &'static str = "extractduplicatemeshfaces";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(SELECT_ALL, false)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        // As Rhino asks, the option is shown in the prompt itself and Enter runs the command: there
        // is no separate options step.
        vec![StepDef::objects("prompt.extractduplicatemeshfaces.objects").offering(&[SELECT_ALL])]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let all = cx.toggle(SELECT_ALL);
        let mut made = Made::default();
        let mut faces = 0;
        for (id, mesh) in meshes(cx) {
            let chosen = if all {
                mesh.duplicate_faces_to_extract()
            } else {
                mesh.duplicate_copies_to_extract()
            };
            if chosen.is_empty() {
                continue;
            }
            let (taken, rest) = mesh.split_off(&chosen);
            faces += taken.face_count();
            made.derived.push(Derived {
                shape: Shape::Mesh(taken),
                from: id,
                history: None,
            });
            made.replace.push((id, Shape::Mesh(rest)));
        }
        // Nothing found is reported as Rhino reports it ("Extracted 0 faces"), and nothing changes.
        made.message = Some(Message::with(
            "done.extractduplicatemeshfaces",
            vec![faces.to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::run;
    use curva_document::Document;
    use curva_mesh::Mesh;

    /// A mesh of four faces: three copies of one triangle (the second and third wound differently)
    /// and one triangle with no copy.
    fn three_alike_and_one() -> Mesh {
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [20.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [20.0, 10.0, 0.0],
        ];
        Mesh::new(
            points,
            &[vec![0, 1, 2], vec![0, 2, 1], vec![0, 1, 2], vec![3, 4, 5]],
        )
        .unwrap()
    }

    /// A document holding one mesh of the given faces, and its id.
    fn with_mesh(mesh: Mesh) -> (Document, u64) {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(mesh));
        (doc, id)
    }

    /// Runs the command on `ids` selected at its prompt, after typing `typed` at that prompt.
    fn extract(doc: &mut Document, ids: &[u64], typed: &[&str]) {
        let mut processor = run(doc, &["extractduplicatemeshfaces"]);
        for word in typed {
            processor.submit(doc, word);
        }
        doc.select(ids);
        processor.submit(doc, "");
    }

    /// The face counts of the meshes in the model, sorted, so that object order does not matter.
    fn face_counts(doc: &Document) -> Vec<usize> {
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
    fn by_default_the_last_copy_of_each_group_stays_in_the_mesh() {
        // Three alike: two copies are taken out and the last stays, with the face that has no copy.
        let (mut doc, id) = with_mesh(three_alike_and_one());
        extract(&mut doc, &[id], &[]);
        assert_eq!(face_counts(&doc), vec![2, 2]);
    }

    #[test]
    fn with_select_all_duplicates_every_copy_is_taken_out() {
        // Three alike all go (measured in Rhino 8): the mesh keeps the face with no copy.
        let (mut doc, id) = with_mesh(three_alike_and_one());
        extract(&mut doc, &[id], &[SELECT_ALL]);
        assert_eq!(face_counts(&doc), vec![1, 3]);
    }

    #[test]
    fn the_setting_is_remembered_for_the_next_run() {
        // Remembered Yes: the next run shows it in the prompt and takes every copy.
        let (mut doc, id) = with_mesh(three_alike_and_one());
        doc.remember("extractduplicatemeshfaces.selectallduplicates", 1.0);
        let mut processor = run(&mut doc, &["extractduplicatemeshfaces"]);
        assert_eq!(
            processor.prompt().as_deref(),
            Some("Select meshes. Press Enter when done ( SelectAllDuplicates=Yes )"),
        );
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        assert_eq!(face_counts(&doc), vec![1, 3]);
    }

    #[test]
    fn with_no_copies_nothing_changes() {
        // A mesh of two faces with no copy: nothing is taken and the mesh is as it was (Rhino says
        // "Extracted 0 faces").
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ];
        let mesh = Mesh::new(points, &[vec![0, 1, 2], vec![1, 3, 2]]).unwrap();
        let (mut doc, id) = with_mesh(mesh);
        extract(&mut doc, &[id], &[]);
        assert_eq!(face_counts(&doc), vec![2]);
        assert!(doc.state().objects.iter().any(|o| o.id == id));
    }

    #[test]
    fn two_chosen_meshes_each_give_up_their_copies() {
        // Each mesh gives two copies (the default) and keeps two faces.
        let mut doc = Document::default();
        let first = doc.add_shape(Shape::Mesh(three_alike_and_one()));
        let second = doc.add_shape(Shape::Mesh(three_alike_and_one()));
        extract(&mut doc, &[first, second], &[]);
        assert_eq!(face_counts(&doc), vec![2, 2, 2, 2]);
    }

    #[test]
    fn undo_puts_the_copies_back() {
        let (mut doc, id) = with_mesh(three_alike_and_one());
        extract(&mut doc, &[id], &[SELECT_ALL]);
        assert_eq!(face_counts(&doc), vec![1, 3]);
        run(&mut doc, &["undo"]);
        assert_eq!(face_counts(&doc), vec![4]);
        assert!(doc.state().objects.iter().any(|o| o.id == id));
    }
}
