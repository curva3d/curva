//! `ExtractMeshFacesByArea`: the faces of each chosen mesh whose area lies within a range, taken out
//! into a mesh of their own, as `ExtractMeshFaces` does. The range starts at 0.9 and 1.1 of the mean
//! face area of a chosen mesh (a cube of 10 gives 90 and 110, as measured in Rhino 8; the same rule
//! gives 330 and 403.333 for a 10 × 20 × 30 box, which was not measured). Several chosen meshes pool
//! their faces for that mean, which was not measured. A typed range is remembered for the document
//! (Rhino keeps it for the profile, across documents), and both ends are taken. The geometry comes
//! from `curva-mesh` (`mesh_faces_by_area.rs`); this command chooses the meshes and puts the
//! results back.

use super::check::meshes;
use super::extract_edges::border_shapes;
use crate::Message;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::{Document, Shape};

/// The least area taken: Rhino's `SelectFacesLargerThan`.
const LARGER: &str = "SelectFacesLargerThan";
/// The greatest area taken: Rhino's `SelectFacesSmallerThan`.
const SMALLER: &str = "SelectFacesSmallerThan";
/// `MakeCopy`: Yes copies the faces and leaves each mesh whole.
const MAKE_COPY: &str = "MakeCopy";
/// `BorderOnly`: Yes gives the border curves of the faces in range and leaves each mesh alone.
const BORDER_ONLY: &str = "BorderOnly";

/// The starting limits as shares of the mean face area. Rhino 8 gave 90 and 110 for a cube of 10.
const LEAST_SHARE: f64 = 0.9;
const MOST_SHARE: f64 = 1.1;

/// A value rounded to six decimals, so 1.1 of 100 starts at 110 and not 110.00000000000001.
fn tidy(value: f64) -> f64 {
    (value * 1e6).round() / 1e6
}

/// The mean area of the faces of the meshes among the chosen objects, if there are any faces.
fn mean_face_area(doc: &Document, values: &[Value]) -> Option<f64> {
    let Some(Value::Objects(ids)) = values.first() else {
        return None;
    };
    let (mut total, mut count) = (0.0, 0_usize);
    for object in &doc.state().objects {
        let Some(mesh) = object.shape.mesh() else {
            continue;
        };
        if ids.contains(&object.id) {
            let areas = mesh.face_areas();
            total += areas.iter().sum::<f64>();
            count += areas.len();
        }
    }
    (count > 0).then(|| total / count as f64)
}

/// `ExtractMeshFacesByArea`: the faces of the chosen meshes whose area is in the range, taken out
/// into a mesh of their own. With `MakeCopy`, or when every face of a mesh is in range, the faces
/// are copied and the mesh stays whole.
#[derive(Default)]
pub struct ExtractMeshFacesByArea;

impl Recipe for ExtractMeshFacesByArea {
    const NAME: &'static str = "extractmeshfacesbyarea";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number(LARGER, 0.0),
        OptionDef::number(SMALLER, 0.0),
        OptionDef::toggle(MAKE_COPY, false),
        OptionDef::toggle(BORDER_ONLY, false),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            // As Rhino asks the meshes, the options are not offered until after them.
            StepDef::objects("prompt.extractmeshfacesbyarea.objects").offering(&[]),
            StepDef::accepting_options("prompt.extractmeshfacesbyarea.options"),
        ]
    }

    fn default_number(doc: &Document, values: &[Value], option: &str) -> Option<f64> {
        let mean = mean_face_area(doc, values)?;
        match option {
            LARGER => Some(tidy(LEAST_SHARE * mean)),
            SMALLER => Some(tidy(MOST_SHARE * mean)),
            _ => None,
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (least, most) = (cx.number(LARGER), cx.number(SMALLER));
        let copy = cx.toggle(MAKE_COPY);
        let border = cx.toggle(BORDER_ONLY);
        let mut made = Made::default();
        let mut faces = 0;
        for (id, mesh) in meshes(cx) {
            let chosen = mesh.faces_with_area_between(least, most);
            if chosen.is_empty() {
                continue;
            }
            if border {
                let (taken, _) = mesh.split_off(&chosen);
                faces += taken.face_count();
                made.add.extend(border_shapes(&taken));
                continue;
            }
            // Every face in range: the original stays whole and only the copy is added, as with
            // MakeCopy (measured in Rhino 8, 14 December).
            let whole = copy || chosen.len() == mesh.face_count();
            let (taken, rest) = mesh.split_off(&chosen);
            faces += taken.face_count();
            made.derived.push(Derived {
                shape: Shape::Mesh(taken),
                from: id,
                history: None,
            });
            if !whole {
                made.replace.push((id, Shape::Mesh(rest)));
            }
        }
        if faces == 0 {
            return Err(Message::new("error.extractmeshfacesbyarea_none"));
        }
        if border {
            if made.add.is_empty() {
                return Err(Message::new("error.extractmeshfacesbyarea_none"));
            }
            made.message = Some(Message::with(
                "done.borderofmeshfacesbyarea",
                vec![faces.to_string()],
            ));
            return Ok(made);
        }
        let done = if copy {
            "done.copymeshfacesbyarea"
        } else {
            "done.extractmeshfacesbyarea"
        };
        made.message = Some(Message::with(done, vec![faces.to_string()]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::run;
    use curva_mesh::{Frame, Mesh};

    /// A document holding one box of these sides, as one mesh of one face per side, and its id.
    fn boxed(sides: [f64; 3]) -> (Document, u64) {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            sides,
            [1, 1, 1],
        )));
        (doc, id)
    }

    /// Runs the command on `ids` selected beforehand: the selection answers the meshes' prompt, and
    /// Enter accepts the options it then asks, so the command runs with the limits remembered for the
    /// document, or else the defaults.
    fn run_selected(doc: &mut Document, ids: &[u64]) {
        doc.select(ids);
        let mut processor = run(doc, &["extractmeshfacesbyarea"]);
        processor.submit(doc, "");
    }

    /// Selects `ids` at the meshes' prompt and presses Enter, types each of `typed` at the options
    /// that follow, and presses Enter to accept them.
    fn extract_typed(doc: &mut Document, ids: &[u64], typed: &[&str]) {
        let mut processor = run(doc, &["extractmeshfacesbyarea"]);
        doc.select(ids);
        processor.submit(doc, "");
        for word in typed {
            processor.submit(doc, word);
        }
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

    fn is_in_model(doc: &Document, id: u64) -> bool {
        doc.state().objects.iter().any(|o| o.id == id)
    }

    /// The starting value, which must be there, to within what Rhino shows (three decimals).
    fn assert_starts(actual: Option<f64>, expected: f64) {
        let value = actual.expect("a starting value");
        assert!((value - expected).abs() < 1e-3, "{value} is not {expected}");
    }

    #[test]
    fn the_starting_limits_are_nine_and_eleven_tenths_of_the_mean_face_area() {
        // A cube of 10 has six faces of 100: Rhino 8 starts at 90 and 110 (measured).
        let (doc, id) = boxed([10.0; 3]);
        let values = [Value::Objects(vec![id])];
        assert_starts(
            ExtractMeshFacesByArea::default_number(&doc, &values, LARGER),
            90.0,
        );
        assert_starts(
            ExtractMeshFacesByArea::default_number(&doc, &values, SMALLER),
            110.0,
        );
    }

    #[test]
    fn a_box_of_10_by_20_by_30_starts_at_330_and_403_333() {
        // Its faces are 200, 200, 300, 300, 600 and 600, mean 366.67: the rule gives 330 and 403.333
        // (not measured in Rhino).
        let (doc, id) = boxed([10.0, 20.0, 30.0]);
        let values = [Value::Objects(vec![id])];
        assert_starts(
            ExtractMeshFacesByArea::default_number(&doc, &values, LARGER),
            330.0,
        );
        assert_starts(
            ExtractMeshFacesByArea::default_number(&doc, &values, SMALLER),
            403.333,
        );
    }

    #[test]
    fn the_starting_limits_pool_the_faces_of_every_chosen_mesh() {
        // A cube of 10 (six faces of 100) and the 10 × 20 × 30 box (mean 366.67) make twelve
        // faces with mean 233.33; their starting least is 0.9 of that, 210.
        let mut doc = Document::default();
        let cube = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            [10.0; 3],
            [1, 1, 1],
        )));
        let block = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            [10.0, 20.0, 30.0],
            [1, 1, 1],
        )));
        let values = [Value::Objects(vec![cube, block])];
        assert_starts(
            ExtractMeshFacesByArea::default_number(&doc, &values, LARGER),
            210.0,
        );
    }

    #[test]
    fn no_starting_limit_without_a_chosen_mesh() {
        let (doc, id) = boxed([10.0; 3]);
        assert_eq!(
            ExtractMeshFacesByArea::default_number(&doc, &[], LARGER),
            None
        );
        let other = [Value::Objects(vec![id + 1_000])];
        assert_eq!(
            ExtractMeshFacesByArea::default_number(&doc, &other, SMALLER),
            None
        );
        let by_mesh = [Value::Objects(vec![id])];
        assert_eq!(
            ExtractMeshFacesByArea::default_number(&doc, &by_mesh, MAKE_COPY),
            None
        );
    }

    #[test]
    fn without_typed_limits_the_mesh_default_copies_every_face_of_a_cube() {
        // The cube's faces are 100, inside the starting 90 to 110: all six are copied, and the cube
        // stays whole.
        let (mut doc, id) = boxed([10.0; 3]);
        run_selected(&mut doc, &[id]);
        assert!(is_in_model(&doc, id), "the cube should stay whole");
        assert_eq!(face_counts(&doc), vec![6, 6]);
    }

    #[test]
    fn two_chosen_meshes_each_copy_their_faces_in_range() {
        let mut doc = Document::default();
        let first = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            [10.0; 3],
            [1, 1, 1],
        )));
        let second = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            [10.0; 3],
            [1, 1, 1],
        )));
        run_selected(&mut doc, &[first, second]);
        assert!(is_in_model(&doc, first), "the first cube should stay whole");
        assert!(
            is_in_model(&doc, second),
            "the second cube should stay whole"
        );
        assert_eq!(face_counts(&doc), vec![6, 6, 6, 6]);
    }

    #[test]
    fn a_remembered_limit_wins_over_the_mesh_default() {
        // Typed 150 is remembered, and the options show it rather than the cube's 90. The cube's
        // faces (100) are then below the least, so nothing goes.
        let (mut doc, id) = boxed([10.0; 3]);
        doc.remember("extractmeshfacesbyarea.selectfaceslargerthan", 150.0);
        doc.select(&[id]);
        let mut processor = run(&mut doc, &["extractmeshfacesbyarea"]);
        assert_eq!(
            processor.prompt().as_deref(),
            Some(
                "Change option or press Enter to accept ( SelectFacesLargerThan=150  SelectFacesSmallerThan=110  MakeCopy=No  BorderOnly=No )"
            ),
        );
        processor.submit(&mut doc, "");
        assert!(is_in_model(&doc, id), "the cube should stay");
        assert_eq!(face_counts(&doc), vec![6]);
    }

    #[test]
    fn the_options_follow_meshes_selected_beforehand_and_enter_runs_them() {
        let (mut doc, id) = boxed([10.0; 3]);
        doc.select(&[id]);
        let mut processor = run(&mut doc, &["extractmeshfacesbyarea"]);
        assert_eq!(
            processor.prompt().as_deref(),
            Some(
                "Change option or press Enter to accept ( SelectFacesLargerThan=90  SelectFacesSmallerThan=110  MakeCopy=No  BorderOnly=No )"
            ),
        );
        assert!(
            is_in_model(&doc, id),
            "nothing is taken before Enter accepts"
        );
        processor.submit(&mut doc, "");
        assert!(is_in_model(&doc, id), "the cube should stay whole");
        assert_eq!(face_counts(&doc), vec![6, 6]);
    }

    #[test]
    fn the_options_follow_meshes_selected_at_the_prompt_and_enter_runs_them() {
        let (mut doc, id) = boxed([10.0; 3]);
        let mut processor = run(&mut doc, &["extractmeshfacesbyarea"]);
        assert_eq!(
            processor.prompt().as_deref(),
            Some("Select meshes, then press Enter"),
        );
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        assert_eq!(
            processor.prompt().as_deref(),
            Some(
                "Change option or press Enter to accept ( SelectFacesLargerThan=90  SelectFacesSmallerThan=110  MakeCopy=No  BorderOnly=No )"
            ),
        );
        assert!(
            is_in_model(&doc, id),
            "nothing is taken before Enter accepts"
        );
        processor.submit(&mut doc, "");
        assert!(is_in_model(&doc, id), "the cube should stay whole");
        assert_eq!(face_counts(&doc), vec![6, 6]);
    }

    #[test]
    fn typed_options_at_the_options_step_show_their_values_and_enter_runs_them() {
        // A 2 × 1 × 1 box: the typed range 1.5 to 3 takes the four sides and leaves the two ends.
        let (mut doc, id) = boxed([2.0, 1.0, 1.0]);
        let mut processor = run(&mut doc, &["extractmeshfacesbyarea"]);
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "SelectFacesLargerThan");
        processor.submit(&mut doc, "1.5");
        processor.submit(&mut doc, "SelectFacesSmallerThan");
        processor.submit(&mut doc, "3");
        assert_eq!(
            processor.prompt().as_deref(),
            Some(
                "Change option or press Enter to accept ( SelectFacesLargerThan=1.5  SelectFacesSmallerThan=3  MakeCopy=No  BorderOnly=No )"
            ),
        );
        processor.submit(&mut doc, "");
        assert_eq!(face_counts(&doc), vec![2, 4]);
    }

    #[test]
    fn typed_limits_take_the_faces_in_range_and_leave_the_rest() {
        // A 2 × 1 × 1 box: two ends of area 1 and four sides of area 2. Typed 1.5 to 3 takes the
        // four sides and leaves the two ends in the original mesh.
        let (mut doc, id) = boxed([2.0, 1.0, 1.0]);
        extract_typed(
            &mut doc,
            &[id],
            &[
                "SelectFacesLargerThan",
                "1.5",
                "SelectFacesSmallerThan",
                "3",
            ],
        );
        assert_eq!(face_counts(&doc), vec![2, 4]);
    }

    #[test]
    fn faces_exactly_at_either_end_of_the_range_are_taken() {
        // The same box: the ends have area 1 and the sides 2, so a range of 1 to 2 copies all six,
        // and the box stays whole.
        let (mut doc, id) = boxed([2.0, 1.0, 1.0]);
        extract_typed(
            &mut doc,
            &[id],
            &["SelectFacesLargerThan", "1", "SelectFacesSmallerThan", "2"],
        );
        assert!(is_in_model(&doc, id), "the box should stay whole");
        assert_eq!(face_counts(&doc), vec![6, 6]);
    }

    #[test]
    fn make_copy_copies_the_faces_and_leaves_the_mesh_whole() {
        let (mut doc, id) = boxed([10.0; 3]);
        extract_typed(&mut doc, &[id], &["MakeCopy"]);
        assert!(is_in_model(&doc, id), "the cube should stay");
        assert_eq!(face_counts(&doc), vec![6, 6]);
    }

    #[test]
    fn border_only_gives_the_border_curves_and_leaves_the_mesh_whole() {
        // Two triangles of area 0.5 sharing an edge, welded, both in range: their border is the
        // square's four edges, one closed curve, and the mesh stays as it was.
        let mut doc = Document::default();
        let square = curva_mesh::Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            &[vec![0, 1, 2], vec![0, 2, 3]],
        )
        .unwrap();
        let id = doc.add_shape(Shape::Mesh(square));
        extract_typed(
            &mut doc,
            &[id],
            &[
                "SelectFacesLargerThan",
                "0.1",
                "SelectFacesSmallerThan",
                "1",
                "BorderOnly",
            ],
        );
        assert!(is_in_model(&doc, id), "the mesh should stay");
        assert_eq!(face_counts(&doc), vec![2]);
        let curves = doc
            .state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Curve(_)))
            .count();
        assert_eq!(curves, 1);
    }

    #[test]
    fn a_cube_with_every_face_in_range_stays_whole_and_gains_a_copy() {
        // Typed 60 to 150 takes in all six faces, of area 100, as in Rhino 8 (14 December).
        let (mut doc, id) = boxed([10.0; 3]);
        extract_typed(
            &mut doc,
            &[id],
            &[
                "SelectFacesLargerThan",
                "60",
                "SelectFacesSmallerThan",
                "150",
            ],
        );
        assert!(is_in_model(&doc, id), "the cube should stay whole");
        assert_eq!(face_counts(&doc), vec![6, 6]);
    }

    #[test]
    fn a_range_with_no_face_in_it_leaves_the_model_as_it_was() {
        let (mut doc, id) = boxed([10.0; 3]);
        doc.remember("extractmeshfacesbyarea.selectfaceslargerthan", 200.0);
        doc.remember("extractmeshfacesbyarea.selectfacessmallerthan", 300.0);
        run_selected(&mut doc, &[id]);
        assert!(is_in_model(&doc, id), "the cube should stay");
        assert_eq!(face_counts(&doc), vec![6]);
    }
}
