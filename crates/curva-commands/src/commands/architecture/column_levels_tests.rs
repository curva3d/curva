//! A new column reaches the level above when there is one, and stands its height when there is
//! none. Its Elevation lifts its base, as a beam's path is lifted.

use crate::commands::run;
use curva_architecture::members::COLUMN_TYPE;
use curva_document::Document;
use curva_document::opo::OpoObject;

fn columns(doc: &Document) -> Vec<OpoObject> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .filter(|o| o.opo_type == COLUMN_TYPE)
        .cloned()
        .collect()
}

#[test]
fn a_column_reaches_the_level_above_by_default() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 0.0).expect("a level");
    doc.add_level("First floor", 3000.0).expect("a level");
    doc.set_current_level(ground);
    run(&mut doc, &["column", "2000,1000"]);
    let column = columns(&doc).remove(0);
    assert_eq!(column.inputs["path"][1][2], 3000.0);
}

#[test]
fn a_column_with_no_level_above_is_2700_mm_tall() {
    let mut doc = Document::default();
    let first = doc.add_level("First floor", 3000.0).expect("a level");
    doc.set_current_level(first);
    run(&mut doc, &["column", "2000,1000"]);
    let column = columns(&doc).remove(0);
    let path = &column.inputs["path"];
    assert_eq!(path[1][2] - path[0][2], 2700.0);
}

#[test]
fn an_elevation_lifts_the_base_of_a_column() {
    let mut doc = Document::default();
    run(&mut doc, &["column", "elevation", "500", "2000,1000"]);
    let column = columns(&doc).remove(0);
    assert_eq!(column.inputs["path"][0][2], 500.0);
}
