use super::*;
use crate::Document;

fn dimension() -> Dimension {
    Dimension {
        kind: DimensionKind::Horizontal,
        first: [0.0; 3],
        second: [1000.0, 0.0, 0.0],
        line: [0.0, 300.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 0,
        text: None,
        text_offset: None,
    }
}

fn style() -> AnnotationStyle {
    standard_styles(false).into_iter().next().unwrap()
}

#[test]
fn a_far_text_gets_a_leader_and_a_near_one_does_not() {
    let style = style();
    let plain = dimension().parts(&style, 1.0, "1000".to_owned());
    let near = Dimension {
        text_offset: Some([0.0, 2.0]),
        ..dimension()
    }
    .parts(&style, 1.0, "1000".to_owned());
    assert_eq!(
        near.lines.len(),
        plain.lines.len(),
        "a small move keeps no leader"
    );
    let far = Dimension {
        text_offset: Some([0.0, 1000.0]),
        ..dimension()
    }
    .parts(&style, 1.0, "1000".to_owned());
    assert_eq!(
        far.lines.len(),
        plain.lines.len() + 1,
        "a far text is joined by a leader"
    );
    let moved: f64 = (0..3)
        .map(|i| (far.text.origin[i] - plain.text.origin[i]).powi(2))
        .sum::<f64>()
        .sqrt();
    assert!((moved - 1000.0).abs() < 1e-6, "{moved}");
}

#[test]
fn the_text_moves_in_millimetres_and_text_home_puts_it_back() {
    let mut doc = Document::default();
    let id = doc.add_annotation(Annotation::Dimension(dimension()));
    assert_eq!(doc.set_text_offset(&[id], Some([0.0, 500.0])), 1);
    assert_eq!(doc.set_text_offset(&[id], None), 1, "TextHome");
    assert_eq!(doc.set_text_offset(&[id], None), 0, "already home");
    assert!(doc.undo());
    assert!(doc.undo());
    assert!(!doc.undo(), "two moves, two steps");
}
