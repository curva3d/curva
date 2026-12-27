use super::*;
use crate::Document;

fn typed(text: &str, second: f64) -> Annotation {
    Annotation::Dimension(Dimension {
        kind: DimensionKind::Horizontal,
        first: [0.0; 3],
        second: [second, 0.0, 0.0],
        line: [0.0, 300.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 0,
        text: Some(text.to_owned()),
        text_offset: None,
    })
}

/// The number drawn for a dimension: what its text shows after `<>` and the words around it.
fn drawn(doc: &Document, annotation: &Annotation) -> String {
    let parts = crate::shape::annotation_parts(annotation, doc.state(), None)
        .expect("a dimension has parts");
    parts.text.content
}

#[test]
fn the_measured_number_goes_where_the_placeholder_is_in_millimetres() {
    let doc = Document::default();
    let shown = drawn(&doc, &typed("Hall <>", 1000.0));
    let number: f64 = shown
        .strip_prefix("Hall ")
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(f64::NAN);
    assert!((number - 1000.0).abs() < 1e-6, "{shown}");
}

#[test]
fn the_number_follows_the_object_when_it_is_measured_again() {
    let doc = Document::default();
    let moved = drawn(&doc, &typed("Hall <>", 2000.0));
    assert!(
        moved.starts_with("Hall ") && moved.contains("2000"),
        "{moved}"
    );
}

#[test]
fn the_placeholder_takes_the_metres_of_a_metre_model() {
    let mut doc = Document::default();
    doc.set_unit(crate::Unit::Metres, false);
    let shown = drawn(&doc, &typed("Hall <>", 5.0));
    let number: f64 = shown
        .strip_prefix("Hall ")
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(f64::NAN);
    assert!((number - 5.0).abs() < 1e-6, "{shown}");
}

#[test]
fn a_prefix_and_a_tolerance_go_around_the_measured_number() {
    let doc = Document::default();
    let shown = drawn(&doc, &typed("Ø<> ±0.5", 900.0));
    assert!(
        shown.starts_with('Ø') && shown.ends_with(" ±0.5"),
        "{shown}"
    );
    assert!(shown.contains("900"), "{shown}");
}

#[test]
fn an_equal_spacing_text_shows_the_count_and_the_spacing() {
    let doc = Document::default();
    let shown = drawn(&doc, &typed("3 x <>", 900.0));
    assert!(
        shown.starts_with("3 x ") && shown.contains("900"),
        "{shown}"
    );
    assert_eq!(drawn(&doc, &typed("EQ", 900.0)), "EQ");
}
