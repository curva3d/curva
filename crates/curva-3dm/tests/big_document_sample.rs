//! Writes a sample .3dm with about 1 MB of Curva's own record in the document's user text, for the
//! Rhino 8 check. Runs only when `CURVA_RECORD_SAMPLE_DIR` names a folder.

use curva_document::Document;
use curva_kernel::Body;

#[test]
fn writes_the_big_document_record_sample_when_asked() {
    let Ok(dir) = std::env::var("CURVA_RECORD_SAMPLE_DIR") else {
        return;
    };
    let mut doc = Document::default();
    doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
    let (mut model, _report) = curva_3dm::export::export_document(&doc, None);
    // About 1 MB of record: a body with a repeating pattern, so the bytes are not all alike.
    let body: Vec<u8> = (0..500_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let record = curva_3dm::own_record::encode(1, &body);
    model
        .document_text
        .extend(curva_3dm::own_record::document_text(&record));
    let bytes = curva_3dm::write::write(&model);
    std::fs::write(format!("{dir}/document-record-1mb.3dm"), bytes).unwrap();
}
