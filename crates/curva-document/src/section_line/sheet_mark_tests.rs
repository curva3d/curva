//! The sheet number on a section line's mark, and the view that carries it.
use crate::annotation::Annotation;
use crate::layouts::PaperUnit;
use crate::{Document, Shape};

/// The texts of a section line's marks, in the order they were drawn.
fn mark_texts(doc: &Document, object: u64) -> Vec<String> {
    let Some(line) = doc.section_line(object) else {
        return Vec::new();
    };
    line.marks
        .iter()
        .filter_map(|id| doc.state().objects.iter().find(|o| o.id == *id))
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
            _ => None,
        })
        .collect()
}

/// A section line with its view, and a sheet numbered A-101.
fn line_and_sheet() -> (Document, u64, u64, u64) {
    let mut doc = Document::default();
    let line = doc
        .add_section_line(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], 3000.0, "A")
        .unwrap();
    let view = doc.make_view_from_section(line).unwrap();
    let sheet = doc.add_layout_sized("Plan".to_owned(), [420.0, 297.0], PaperUnit::Millimetres);
    doc.set_sheet_number(sheet, "A-101").unwrap();
    (doc, line, view, sheet)
}

#[test]
fn a_view_dragged_onto_a_sheet_shows_the_sheet_number_on_its_mark() {
    let (mut doc, line, view, sheet) = line_and_sheet();
    assert!(!mark_texts(&doc, line).contains(&"1 / A-101".to_owned()));
    doc.place_view_in_free_space(view, sheet, None, None)
        .unwrap();
    assert!(mark_texts(&doc, line).contains(&"1 / A-101".to_owned()));
    assert!(mark_texts(&doc, line).contains(&"A".to_owned()));
}

#[test]
fn removing_a_view_from_its_sheet_clears_the_sheet_number_from_its_mark() {
    let (mut doc, line, view, sheet) = line_and_sheet();
    doc.place_view_in_free_space(view, sheet, None, None)
        .unwrap();
    assert!(mark_texts(&doc, line).contains(&"1 / A-101".to_owned()));
    let frame = doc.layout(sheet).unwrap().details[0].frame;
    doc.remove(&[frame]);
    assert!(!mark_texts(&doc, line).contains(&"1 / A-101".to_owned()));
    assert!(mark_texts(&doc, line).contains(&"A".to_owned()));
}
