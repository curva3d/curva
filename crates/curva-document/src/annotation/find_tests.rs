use super::*;
use crate::{Document, Shape};

fn note(content: &str) -> Annotation {
    Annotation::Text(Text {
        content: content.to_owned(),
        origin: [0.0; 3],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 250.0,
        font: None,
        align: TextAlign::default(),
        style: 0,
    })
}

fn dimension(text: Option<&str>) -> Annotation {
    Annotation::Dimension(Dimension {
        kind: DimensionKind::Horizontal,
        first: [0.0; 3],
        second: [1000.0, 0.0, 0.0],
        line: [0.0, 300.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 0,
        text: text.map(str::to_owned),
        text_offset: None,
    })
}

fn texts(doc: &Document) -> Vec<String> {
    doc.state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
            Shape::Annotation(Annotation::Dimension(d)) => d.text.clone(),
            _ => None,
        })
        .collect()
}

#[test]
fn find_and_replace_changes_every_typed_text_as_one_undo_step() {
    let mut doc = Document::default();
    doc.add_annotation(note("Kitchen 1"));
    doc.add_annotation(dimension(Some("Kitchen <>")));
    doc.add_annotation(note("Hall"));
    assert_eq!(
        doc.find_replace(
            "Kitchen",
            "Living",
            crate::find_text::FindOptions::default(),
            None
        ),
        2
    );
    assert_eq!(texts(&doc), ["Living 1", "Living <>", "Hall"]);
    assert!(doc.undo(), "the whole replace is one step");
    assert_eq!(texts(&doc), ["Kitchen 1", "Kitchen <>", "Hall"]);
}

#[test]
fn a_find_with_no_match_or_an_empty_find_changes_nothing_and_adds_no_step() {
    let mut doc = Document::default();
    doc.add_annotation(note("Hall"));
    assert_eq!(
        doc.find_replace(
            "Kitchen",
            "Living",
            crate::find_text::FindOptions::default(),
            None
        ),
        0
    );
    assert_eq!(
        doc.find_replace("", "x", crate::find_text::FindOptions::default(), None),
        0
    );
    assert!(!doc.undo(), "nothing was changed, so nothing to undo");
}

#[test]
fn selected_only_changes_the_selected_texts() {
    let mut doc = Document::default();
    let first = doc.add_annotation(note("Kitchen A"));
    doc.add_annotation(note("Kitchen B"));
    let options = crate::find_text::FindOptions::default();
    assert_eq!(
        doc.find_replace("Kitchen", "Hall", options, Some(&[first])),
        1
    );
    assert_eq!(texts(&doc), ["Hall A", "Kitchen B"]);
}

#[test]
fn a_dimension_without_typed_text_is_left_alone() {
    let mut doc = Document::default();
    doc.add_annotation(dimension(None));
    assert_eq!(
        doc.find_replace("<>", "x", crate::find_text::FindOptions::default(), None),
        0
    );
}
