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
