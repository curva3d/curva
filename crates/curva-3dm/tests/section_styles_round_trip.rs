//! An object's own section style (its cut fill) comes back from a .3dm file.

use curva_document::Document;
use curva_document::clipping::SectionFill;
use curva_document::section::SectionStyle;
use curva_kernel::Body;

#[test]
fn an_object_section_style_comes_back_from_a_3dm_file() {
    let mut doc = Document::default();
    let a = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
    let own = SectionStyle {
        // .3dm stores colours as 8-bit values, so the colour is one that fits them exactly.
        fill: SectionFill::Solid([128.0 / 255.0, 64.0 / 255.0, 0.0]),
        hatch: None,
    };
    doc.set_section_style(&[a], Some(own.clone()));

    let (model, _report) = curva_3dm::export::export_document(&doc, None);
    let bytes = curva_3dm::write::write(&model);
    let back = curva_3dm::read::read(&bytes).unwrap();
    let mut reopened = Document::default();
    curva_3dm::import::import(&back, &mut reopened);

    let object = reopened
        .state()
        .objects
        .first()
        .expect("the object comes back");
    assert_eq!(object.section, Some(own));
}
