//! Profiles the designer drew (`ProfileFromCurve`) come back from a `.3dm` file as they were: the
//! same ids, names, curves (a circle stays a circle) and base points, and new ones made after the
//! file is opened get ids past the old ones.

use curva_document::{Document, ProfileCurve, Shape};
use curva_kernel::Curve;

/// A circle of radius 100 mm in the profile's plane: its area is pi x 100^2 mm2.
fn round() -> ProfileCurve {
    ProfileCurve::new(Curve::circle([0.0, 0.0, 0.0], 100.0).expect("a circle"))
        .expect("in the plane")
}

/// The L of the worked example: legs 300 mm long and 50 mm thick, 27 500 mm2 in all.
fn l_shape() -> ProfileCurve {
    ProfileCurve::from_points(
        &[
            [0.0, 0.0],
            [300.0, 0.0],
            [300.0, 50.0],
            [50.0, 50.0],
            [50.0, 300.0],
            [0.0, 300.0],
        ],
        true,
    )
    .expect("an L is a polyline")
}

/// The document as a `.3dm` file, read back as a model.
fn through_a_file(doc: &Document) -> curva_3dm::model::Model {
    let (model, report) = curva_3dm::export::export_document(doc, None);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let bytes = curva_3dm::write::write(&model);
    curva_3dm::read::read(&bytes).expect("the file reads back")
}

#[test]
fn profiles_come_back_from_a_3dm_file_with_their_ids_names_and_curves() {
    let mut doc = Document::default();
    let round_id = doc
        .add_own_profile("Round", round(), Vec::new(), [0.0, 0.0])
        .expect("a name");
    let l_id = doc
        .add_own_profile("L", l_shape(), Vec::new(), [150.0, 150.0])
        .expect("a name");

    let (mut back, _) = curva_3dm::import::open(&through_a_file(&doc));

    assert_eq!(back.own_profiles().len(), 2);
    assert_eq!(back.own_profile(round_id), doc.own_profile(round_id));
    assert_eq!(back.own_profile(l_id), doc.own_profile(l_id));
    let kept = back.own_profile(round_id).expect("the circle is back");
    assert!(
        matches!(kept.outline.curve(), Curve::Circle { .. }),
        "the circle comes back as a circle"
    );
    let area = kept.area_mm2();
    let expected = std::f64::consts::PI * 100.0 * 100.0;
    assert!((area - expected).abs() / expected < 1e-4, "{area}");

    // A profile made after the file is opened gets an id past the ones it brought.
    let next = back
        .add_own_profile("Next", l_shape(), Vec::new(), [0.0, 0.0])
        .expect("a new name");
    assert!(next > l_id && next > round_id, "{next}");
}

#[test]
fn an_import_is_one_undo_step() {
    // The file holds a circle; the import brings it in, and the caller records the import as one
    // change, so a single undo takes the whole import away.
    let mut file = Document::default();
    file.add_shape(Shape::Curve(
        curva_kernel::Curve::circle([0.0, 0.0, 0.0], 100.0).expect("a circle"),
    ));
    let model = through_a_file(&file);

    let mut doc = Document::default();
    let before = doc.state().clone();
    curva_3dm::import::import(&model, &mut doc);
    doc.record_change(before.clone());
    assert!(!doc.state().objects.is_empty(), "the import brought the circle in");

    assert!(doc.undo());
    assert_eq!(doc.state().objects, before.objects, "one undo removes all of it");
}
