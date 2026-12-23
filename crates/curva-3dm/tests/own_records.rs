//! Curva's own records come back from a .3dm file: on an object, as the records Rhino keeps, and
//! on the document, as pieces of its user text (`own_record`).

use curva_3dm::own_record::{self, Decoded};
use curva_document::Document;
use curva_kernel::Body;

#[test]
fn an_object_record_and_the_document_record_come_back_from_a_3dm_file() {
    let mut doc = Document::default();
    doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
    let (mut model, _report) = curva_3dm::export::export_document(&doc, None);
    let class = curva_3dm::archive::Uuid::parse("c4a1e7d2-3b9f-4e6a-8d10-7f2b5c9e1a63");
    let object_bytes = own_record::encode(7, b"walls and doors");
    model.objects[0]
        .attributes
        .records
        .push((class, object_bytes.clone()));
    // `export_document` writes the levels record here; this test puts its own record in its place.
    let document_bytes = own_record::encode(0, b"levels and groups");
    model.document_text.clear();
    model
        .document_text
        .extend(own_record::document_text(&document_bytes));

    let bytes = curva_3dm::write::write(&model);
    let back = curva_3dm::read::read(&bytes).unwrap();

    assert_eq!(
        back.objects[0].attributes.records,
        vec![(class, object_bytes.clone())]
    );
    assert_eq!(
        own_record::decode(&object_bytes),
        Decoded::Current {
            fingerprint: 7,
            body: b"walls and doors".to_vec()
        }
    );
    assert_eq!(
        own_record::from_document_text(&back.document_text),
        Some(own_record::decode(&document_bytes))
    );
}
