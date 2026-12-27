//! Dimensions as they print on a detail: their lines and text, at the detail's scale.

use super::*;
use curva_document::drawing::Mark;

/// The object a mark was drawn from, for lines and fills.
fn source_of(mark: &Mark) -> Option<u64> {
    match mark {
        Mark::Line { source, .. } | Mark::Fill { source, .. } => *source,
        _ => None,
    }
}

/// A page with a 3000 mm dimension in the model, on a detail at 1:50, and the dimension's id.
fn dimension_on_a_detail() -> (Page, u64) {
    // A model dimension of 3000 mm, from x = 1000 to x = 4000 on the model's X axis, in a
    // millimetre model. On a detail at 1:50 (scale 0.02) that is 3000 * 0.02 = 60 mm on paper.
    let mut doc = Document::default();
    let dimension = doc.add_annotation(curva_document::annotation::Annotation::Dimension(
        curva_document::annotation::Dimension {
            kind: curva_document::annotation::DimensionKind::Aligned,
            first: [1000.0, 0.0, 0.0],
            second: [4000.0, 0.0, 0.0],
            line: [1000.0, 500.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
            text_offset: None,
        },
    ));
    let paper = curva_document::layouts::paper_size("A4").unwrap();
    let sheet = doc.add_layout("Plan".to_owned(), paper, true);
    doc.set_space(Some(sheet));
    // The frame is 200 mm by 100 mm, so its centre is (150, 100): the model's origin.
    let frame = doc.add(
        Curve::polyline(
            vec![
                [50.0, 50.0, 0.0],
                [250.0, 50.0, 0.0],
                [250.0, 150.0, 0.0],
                [50.0, 150.0, 0.0],
            ],
            true,
        )
        .unwrap(),
    );
    doc.add_detail(
        sheet,
        curva_document::layouts::Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 1.0,
            scale: Some(0.02),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    let page = layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
    (page, dimension)
}

#[test]
fn a_dimension_on_a_detail_prints_its_lines_and_text_at_the_detail_scale() {
    let (page, dimension) = dimension_on_a_detail();
    let own: Vec<&Mark> = page
        .marks
        .iter()
        .filter(|m| source_of(m) == Some(dimension))
        .collect();
    // The dimension line: a horizontal line 60 mm long, from x = 170 (1000 mm) to 230 (4000 mm).
    // Its lines print without their object (as a drawn annotation's lines do), so look among
    // all the page's lines.
    let dimension_line = page.marks.iter().any(|m| match m {
        Mark::Line { points, .. } => {
            points.len() == 2
                && (points[0][1] - points[1][1]).abs() < 1e-6
                && ((points[1][0] - points[0][0]).abs() - 60.0).abs() < 1e-6
        }
        _ => false,
    });
    assert!(dimension_line, "the dimension line at 1:50 is 60 mm");
    // Its arrowheads and its value's letters print as fills, centred between the arrows at
    // x = 200 (2500 mm), so the value is over the middle of the dimension line.
    let contours: Vec<&Vec<[f64; 2]>> = own
        .iter()
        .filter_map(|m| match m {
            Mark::Fill { contours, .. } => Some(contours.iter()),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(contours.len() > 2, "two arrowheads and the value's letters");
    let xs = contours.iter().flat_map(|c| c.iter().map(|p| p[0]));
    let (low, high) = xs.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
    // The letters' outlines are not exactly symmetric about the middle, so allow a millimetre.
    assert!(((low + high) / 2.0 - 200.0).abs() < 1.0, "{low} {high}");
}
