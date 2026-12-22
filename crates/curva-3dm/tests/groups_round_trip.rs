//! Groups are kept by a .3dm file: each group keeps its name, and its objects stay together.

use curva_document::Document;
use curva_kernel::Body;

#[test]
fn groups_and_their_names_come_back_from_a_3dm_file() {
    let mut doc = Document::default();
    let a = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
    let b = doc.add_body(Body::cuboid([3000.0, 0.0, 0.0], [1000.0, 1000.0, 1000.0]).unwrap());
    let _loose = doc.add_body(Body::cuboid([6000.0, 0.0, 0.0], [1000.0, 1000.0, 1000.0]).unwrap());
    doc.add_to_group(&[a, b], "Pair");

    let (model, _report) = curva_3dm::export::export_document(&doc, None);
    let bytes = curva_3dm::write::write(&model);
    let back = curva_3dm::read::read(&bytes).unwrap();
    let mut reopened = Document::default();
    curva_3dm::import::import(&back, &mut reopened);

    let group = reopened
        .state()
        .group_named("Pair")
        .expect("the group keeps its name");
    let in_group = reopened
        .state()
        .objects
        .iter()
        .filter(|o| o.group == Some(group))
        .count();
    let loose = reopened
        .state()
        .objects
        .iter()
        .filter(|o| o.group.is_none())
        .count();
    assert_eq!((in_group, loose), (2, 1));
}
