//! Writes a sample file with a record of a class Rhino does not know on one object, and the
//! document's record as Curva's own record in the document's user text, for checking by hand in
//! Rhino 8. Runs only when `CURVA_RECORD_SAMPLE_DIR` names a folder.

use curva_document::Document;
use curva_kernel::Body;

/// The class ID of the sample object record (not a class Rhino or any plug-in knows).
const CLASS: &str = "c4a1e7d2-3b9f-4e6a-8d10-7f2b5c9e1a63";

#[test]
fn writes_the_unknown_record_sample_when_asked() {
    let Ok(dir) = std::env::var("CURVA_RECORD_SAMPLE_DIR") else {
        return;
    };
    let mut doc = Document::default();
    doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
    let (mut model, _report) = curva_3dm::export::export_document(&doc, None);
    let class = curva_3dm::archive::Uuid::parse(CLASS);
    if let Some(first) = model.objects.first_mut() {
        first
            .attributes
            .records
            .push((class, b"CURVA SAMPLE OBJECT RECORD v1".to_vec()));
    }
    let document = curva_3dm::own_record::encode(0, b"CURVA SAMPLE DOCUMENT RECORD v1");
    model
        .document_text
        .extend(curva_3dm::own_record::document_text(&document));
    let bytes = curva_3dm::write::write(&model);
    std::fs::write(format!("{dir}/unknown-records-sample-v2.3dm"), bytes).unwrap();
}
