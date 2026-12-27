use super::*;
use curva_document::PrintWidth;

/// The width a line prints at, with no layer width to follow.
fn width_of(doc: &Document, id: u64) -> f64 {
    let object = doc.state().object(id).unwrap();
    style_of(doc.state(), object, None, PrintColour::Display).width
}

#[test]
fn a_line_with_no_print_width_prints_at_the_default_and_a_hairline_stays_a_hairline() {
    let mut doc = Document::default();
    let id = doc.add(Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap());
    doc.set_print_width(&[id], PrintWidth::Default);
    assert_eq!(width_of(&doc, id), DEFAULT_PRINT_WIDTH);
    doc.set_print_width(&[id], PrintWidth::Millimetres(0.0));
    assert_eq!(width_of(&doc, id), 0.0);
}
