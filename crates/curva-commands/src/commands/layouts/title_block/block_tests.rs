//! Tests of the title block's placing and its fields, kept apart from the block's own code.

use super::texts;
use crate::commands::run;
use curva_document::Document;
use curva_document::annotation::{Annotation, Text, TextAlign};

/// A sheet with one block named Frame: a line of text with three fields in it.
pub(crate) fn sheet_with_frame() -> (Document, u64) {
    let mut doc = Document::default();
    run(&mut doc, &["Layout", "", "0", ""]);
    let sheet = doc.layouts()[0].id;
    doc.set_space(Some(sheet));
    let style = doc.current_annotation_style();
    let id = doc.add_annotation(Annotation::Text(Text {
        content: "{ProjectName} | {SheetNumber} | {Scale}".to_owned(),
        origin: [0.0, 0.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 3.0,
        font: None,
        align: TextAlign::Left,
        style,
    }));
    doc.define_block("Frame".to_owned(), [0.0, 0.0, 0.0], &[id]);
    (doc, sheet)
}

#[test]
fn a_model_block_is_placed_at_the_point_with_its_fields_filled_for_the_sheet() {
    let (mut doc, _sheet) = sheet_with_frame();
    run(&mut doc, &["TitleBlock", "Block", "Frame", "20,20"]);
    let shown = texts(&doc);
    assert!(shown.contains(
        &"%<DocumentText(\"Project\")>% | %<LayoutUserText(\"Number\")>% | -".to_owned()
    ));
}

#[test]
fn a_block_name_that_is_not_in_the_model_places_nothing() {
    let (mut doc, _sheet) = sheet_with_frame();
    let before = texts(&doc).len();
    run(&mut doc, &["TitleBlock", "Block", "Nope"]);
    assert_eq!(texts(&doc).len(), before);
}
