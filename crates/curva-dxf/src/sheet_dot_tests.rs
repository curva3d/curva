//! Dots are left out of a layout's DXF; texts are not.

use crate::sheet::left_out_of_sheet;

use curva_document::Document;
use curva_document::annotation::{Annotation, Dot, Text, TextAlign};

#[test]
fn a_dot_is_left_out_of_a_layout_and_a_text_is_not() {
    let mut doc = Document::default();
    let dot = doc.add_annotation(Annotation::Dot(Dot {
        at: [0.0; 3],
        content: "P1".to_owned(),
        secondary: String::new(),
        height: Dot::usual_height(),
        font: None,
    }));
    let text = doc.add_annotation(Annotation::Text(Text {
        content: "Kitchen".to_owned(),
        origin: [0.0; 3],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 3.5,
        font: None,
        align: TextAlign::Left,
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
        style: 0,
    }));
    let object = |id: u64| {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("the object")
    };
    assert!(left_out_of_sheet(object(dot)));
    assert!(!left_out_of_sheet(object(text)));
}
