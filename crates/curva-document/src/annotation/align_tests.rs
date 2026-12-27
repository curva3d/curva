use super::*;
use crate::Document;

fn text_at(origin: Point, height: f64) -> Annotation {
    Annotation::Text(Text {
        content: "Note".to_owned(),
        origin,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height,
        font: None,
        align: TextAlign::Left,
        style: 0,
    })
}

fn origin_of(doc: &Document, id: u64) -> Point {
    match &doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .unwrap()
        .shape
    {
        crate::Shape::Annotation(Annotation::Text(t)) => t.origin,
        _ => panic!("not a text"),
    }
}

#[test]
fn texts_line_up_by_their_left_edges_and_bottoms_and_tops() {
    let mut doc = Document::default();
    let a = doc.add_annotation(text_at([10.0, 0.0, 0.0], 5.0));
    let b = doc.add_annotation(text_at([40.0, 30.0, 0.0], 8.0));
    assert_eq!(doc.align_texts(&[a, b], TextEdge::Left), 1);
    assert!((origin_of(&doc, b)[0] - 10.0).abs() < 1e-9);
    assert_eq!(doc.align_texts(&[a, b], TextEdge::Bottom), 1);
    assert!(origin_of(&doc, a)[1].abs() < 1e-9 && origin_of(&doc, b)[1].abs() < 1e-9);
    assert!(doc.undo());
    assert!(origin_of(&doc, b)[1] > 29.0, "the bottom step is undone");
}

#[test]
fn tops_line_up_by_the_top_of_the_letters() {
    let mut doc = Document::default();
    let a = doc.add_annotation(text_at([0.0, 0.0, 0.0], 5.0));
    let b = doc.add_annotation(text_at([0.0, 20.0, 0.0], 10.0));
    assert_eq!(doc.align_texts(&[a, b], TextEdge::Top), 1);
    assert!(origin_of(&doc, a)[1].abs() < 1e-9, "the lowest top stays");
    assert!(
        (origin_of(&doc, b)[1] + 5.0).abs() < 1e-9,
        "its top is at 5"
    );
}
