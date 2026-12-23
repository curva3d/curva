//! The plain edits of a roof, as of any object: move and copy. A roof is an object of its own
//! type, so each keeps it a roof (parity `14-roofs.md`, the rows for move and copy).

use crate::commands::run;
use curva_architecture::roofs::ROOF_TYPE;
use curva_document::Document;

/// The ids of the roofs in the document.
fn roofs(doc: &Document) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .filter(|o| {
            doc.opo_object(o.id)
                .is_some_and(|r| r.opo_type == ROOF_TYPE)
        })
        .map(|o| o.id)
        .collect()
}

/// A roof made from four corners, as the roof tests make one.
fn a_roof(doc: &mut Document) -> u64 {
    run(doc, &["roof", "0,0", "6000,0", "6000,4000", "0,4000", ""]);
    roofs(doc)[0]
}

#[test]
fn a_roof_moves_and_is_still_one_roof() {
    let mut doc = Document::default();
    let id = a_roof(&mut doc);
    doc.select(&[id]);
    run(&mut doc, &["move", "0,0", "1000,0"]);
    assert_eq!(roofs(&doc).len(), 1, "still one roof after the move");
}

#[test]
fn a_roof_copies_into_a_second_roof() {
    let mut doc = Document::default();
    let id = a_roof(&mut doc);
    doc.select(&[id]);
    run(&mut doc, &["copy", "0,0", "0,8000", ""]);
    assert_eq!(roofs(&doc).len(), 2, "the copy is a roof too");
}

/// The slope and overhang values of a roof, as the object keeps them.
fn shape_of(doc: &Document, id: u64) -> (Option<serde_json::Value>, Option<serde_json::Value>) {
    let values = &doc.opo_object(id).expect("a roof").values;
    (
        values.get("slope").cloned(),
        values.get("overhang").cloned(),
    )
}

#[test]
fn a_mirrored_roof_stays_a_roof_with_the_same_slope_and_overhang() {
    let mut doc = Document::default();
    let id = a_roof(&mut doc);
    doc.select(&[id]);
    run(&mut doc, &["mirror", "0,0", "0,10"]);
    let found = roofs(&doc);
    assert_eq!(
        found.len(),
        2,
        "the mirror image is a roof, and the original stays"
    );
    assert_eq!(shape_of(&doc, found[0]), shape_of(&doc, found[1]));
}

#[test]
fn a_rotated_roof_stays_one_roof_with_the_same_slope() {
    let mut doc = Document::default();
    let id = a_roof(&mut doc);
    let before = shape_of(&doc, id);
    doc.select(&[id]);
    run(&mut doc, &["rotate", "0,0", "90"]);
    let found = roofs(&doc);
    assert_eq!(found.len(), 1, "still one roof after the rotation");
    assert_eq!(shape_of(&doc, found[0]), before);
}

#[test]
fn a_roof_moves_to_another_layer_and_is_listed_there() {
    let mut doc = Document::default();
    let id = a_roof(&mut doc);
    let layer = doc.add_layer("Roofs".to_owned());
    doc.move_to_layer(&[id], layer);
    assert_eq!(doc.layer_of(id), Some(layer));
    assert!(doc.objects_on_layer(layer, false).contains(&id));
}
