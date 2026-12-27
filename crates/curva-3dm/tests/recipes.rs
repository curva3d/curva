//! An object's recipe (how it was made from other objects) comes back from a file, with its inputs
//! linked to the objects they are now, and it follows its inputs as before.

use curva_3dm::model::Model;
use curva_document::{Document, LoftInput, Recipe, Shape};
use curva_kernel::{Curve, Similarity};

/// Two curves and a loft-like object made from them, with its recipe.
fn loft_of_two_curves() -> (Document, u64, u64, u64) {
    let mut doc = Document::default();
    doc.set_recording_history(true);
    let lower = doc.add_shape(Shape::Curve(
        Curve::polyline(
            vec![[0.0; 3], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]],
            false,
        )
        .unwrap(),
    ));
    let upper = doc.add_shape(Shape::Curve(
        Curve::polyline(
            vec![
                [0.0, 0.0, 3000.0],
                [1000.0, 0.0, 3000.0],
                [1000.0, 1000.0, 3000.0],
            ],
            false,
        )
        .unwrap(),
    ));
    let made = doc.add_shape(Shape::Curve(
        Curve::polyline(
            vec![[0.0; 3], [1000.0, 0.0, 1500.0], [1000.0, 1000.0, 3000.0]],
            false,
        )
        .unwrap(),
    ));
    doc.record_recipe(
        made,
        Recipe::loft(vec![LoftInput::Linked(lower), LoftInput::Linked(upper)]),
    );
    (doc, lower, upper, made)
}

fn through_a_file(doc: &Document, change: impl FnOnce(&mut Model)) -> Document {
    let (mut model, _) = curva_3dm::export::export_document(doc, None);
    change(&mut model);
    let bytes = curva_3dm::write::write(&model);
    curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap()).0
}

#[test]
fn a_recipe_comes_back_with_its_inputs_linked_to_the_objects_they_are_now() {
    let (doc, _, _, _) = loft_of_two_curves();
    let back = through_a_file(&doc, |_| {});
    let with_recipe: Vec<_> = back
        .state()
        .objects
        .iter()
        .filter(|o| o.recipe.is_some())
        .collect();
    assert_eq!(with_recipe.len(), 1, "the loft keeps its recipe");
    let inputs = with_recipe[0].recipe.as_ref().unwrap().inputs();
    assert_eq!(inputs.len(), 2);
    for input in inputs {
        let LoftInput::Linked(id) = input else {
            panic!("an input is linked, not copied");
        };
        assert!(
            back.state().objects.iter().any(|o| o.id == *id),
            "the link names an object in the file"
        );
    }
}

#[test]
fn a_recipe_whose_input_was_moved_in_another_program_is_kept_as_drawn_and_said_so() {
    let (doc, _, _, _) = loft_of_two_curves();
    let (mut model, _) = curva_3dm::export::export_document(&doc, None);
    // Moved in Rhino: the input's shape changes, the loft's does not.
    let first = model
        .objects
        .iter_mut()
        .find(|o| matches!(o.geometry, curva_3dm::model::Geometry::Curve(_)))
        .unwrap();
    if let curva_3dm::model::Geometry::Curve(_) = &first.geometry {
        first.geometry = curva_3dm::model::Geometry::Point([9.0, 9.0, 9.0]);
    }
    let bytes = curva_3dm::write::write(&model);
    let (back, report) = curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap());
    assert!(back.state().objects.iter().all(|o| o.recipe.is_none()));
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.contains("remade from its inputs")),
        "{:?}",
        report.notes
    );
}

#[test]
fn an_input_edited_after_the_round_trip_makes_the_object_follow() {
    let (doc, _, _, _) = loft_of_two_curves();
    let mut back = through_a_file(&doc, |_| {});
    let made = back
        .state()
        .objects
        .iter()
        .find(|o| o.recipe.is_some())
        .unwrap()
        .clone();
    let first = match made.recipe.as_ref().unwrap().inputs()[0] {
        LoftInput::Linked(id) => id,
        LoftInput::Copied(_) => panic!("linked"),
        LoftInput::Solid { .. } => panic!("linked"),
    };
    let before = back
        .state()
        .objects
        .iter()
        .find(|o| o.id == made.id)
        .unwrap()
        .shape
        .clone();
    back.transform(&[first], &Similarity::scaling([0.0; 3], 2.0));
    back.refresh_history();
    let after = back
        .state()
        .objects
        .iter()
        .find(|o| o.id == made.id)
        .unwrap()
        .shape
        .clone();
    assert_ne!(
        format!("{before:?}"),
        format!("{after:?}"),
        "the loft follows its input"
    );
}

#[test]
fn a_shape_written_with_rounding_noise_keeps_its_fingerprint() {
    use curva_3dm::model::Geometry;
    let a = Geometry::Point([1000.0, 2000.0, 3000.0]);
    let b = Geometry::Point([1000.0 + 1e-9, 2000.0 - 2e-9, 3000.0 + 3e-9]);
    let moved = Geometry::Point([1000.0, 2000.0, 3001.0]);
    assert_eq!(
        curva_3dm::export::geometry_fingerprint([&a]),
        curva_3dm::export::geometry_fingerprint([&b])
    );
    assert_ne!(
        curva_3dm::export::geometry_fingerprint([&a]),
        curva_3dm::export::geometry_fingerprint([&moved])
    );
}

#[test]
fn the_solids_an_object_keeps_come_back_from_a_file_unchanged() {
    use curva_document::SolidRole;
    use curva_kernel::Body;
    let mut doc = Document::default();
    doc.set_recording_history(true);
    let wall = doc.add_body(Body::cuboid([0.0; 3], [4000.0, 300.0, 3000.0]).unwrap());
    let cut = Body::cuboid([3500.0, -100.0, 1000.0], [500.0, 500.0, 500.0]).unwrap();
    doc.record_recipe(
        wall,
        Recipe::solids(vec![LoftInput::Solid {
            role: SolidRole::Cut,
            body: cut.clone(),
        }]),
    );
    let back = through_a_file(&doc, |_| {});
    let kept: Vec<_> = back
        .state()
        .objects
        .iter()
        .filter_map(|o| o.recipe.as_ref())
        .filter(|r| r.is_solids())
        .collect();
    assert_eq!(kept.len(), 1, "the wall keeps its solids record");
    assert_eq!(
        kept[0].inputs(),
        &[LoftInput::Solid {
            role: SolidRole::Cut,
            body: cut,
        }][..]
    );
}
