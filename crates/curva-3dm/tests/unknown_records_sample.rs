//! Writes a sample file with records of a class Rhino does not know, for checking by hand in
//! Rhino 8 (the owner's plan for Curva's own data in .3dm). Runs only when
//! `CURVA_RECORD_SAMPLE_DIR` names a folder; otherwise it does nothing.

use curva_3dm::write::{UnknownRecords, write_with_unknown_records};
use curva_document::Document;
use curva_kernel::Body;

/// The class ID of the sample records (not a class Rhino or any plug-in knows).
const CLASS: &str = "c4a1e7d2-3b9f-4e6a-8d10-7f2b5c9e1a63";

#[test]
fn writes_the_unknown_record_sample_when_asked() {
    let Ok(dir) = std::env::var("CURVA_RECORD_SAMPLE_DIR") else {
        return;
    };
    let mut doc = Document::default();
    doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
    let (model, _report) = curva_3dm::export::export_document(&doc, None);
    let class = curva_3dm::archive::Uuid::parse(CLASS);
    let records = UnknownRecords {
        object: Some((class, b"CURVA SAMPLE OBJECT RECORD v1".to_vec())),
        document: Some((class, b"CURVA SAMPLE DOCUMENT RECORD v1".to_vec())),
    };
    let bytes = write_with_unknown_records(&model, &records);
    std::fs::write(format!("{dir}/unknown-records-sample.3dm"), bytes).unwrap();
}
