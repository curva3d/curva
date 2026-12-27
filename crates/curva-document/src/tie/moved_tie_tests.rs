//! Tests of ties to a point that was moved by hand, and the ties that stay with it.

use super::{Place, Tie};
use crate::Document;
use crate::Shape;
use crate::annotation::{Annotation, Dimension, DimensionKind};

fn dimension(first: [f64; 3], style: u64) -> Annotation {
    Annotation::Dimension(Dimension {
        kind: DimensionKind::Horizontal,
        first,
        second: [30.0, 0.0, 0.0],
        line: [15.0, 10.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style,
        text: None,
        text_offset: None,
    })
}

#[test]
fn a_tied_point_moved_by_hand_loses_its_tie_and_the_other_keeps_it() {
    let mut doc = Document::default();
    let style = doc.current_annotation_style();
    let id = doc.add_annotation(dimension([0.0, 0.0, 0.0], style));
    let tie = Tie {
        object: 99,
        part: None,
        place: Place::Start,
        at: [0.0, 0.0, 0.0],
        face: None,
    };
    doc.set_ties(id, vec![Some(tie), Some(tie)]);
    doc.replace_moved_shape(id, Shape::Annotation(dimension([0.0, 5.0, 0.0], style)));
    let ties = doc.ties_of(id);
    assert!(ties[0].is_none(), "the moved point must lose its tie");
    assert!(ties[1].is_some(), "the unmoved point keeps its tie");
}
