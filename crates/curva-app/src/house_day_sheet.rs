//! House day, the sheet: the house drawn at 1:100 on an A4 sheet prints its south wall 80 mm long,
//! for an 8000 mm wall. It lives in the app because the test needs the commands and the print path.

use curva_commands::Processor;
use curva_document::Document;
use curva_document::drawing::{Mark, with_strokes};
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_kernel::Curve;
use curva_viewport::print::{PrintColour, layout_page};

fn submit_all(doc: &mut Document, lines: &[&str]) {
    let mut processor = Processor::default();
    for line in lines {
        processor.submit(doc, line);
    }
}

#[test]
fn the_south_wall_prints_80_mm_long_on_a_sheet_at_1_to_100() {
    let mut doc = Document::default();
    submit_all(&mut doc, &["level", "Ground", ""]);
    submit_all(
        &mut doc,
        &["wallrectangle", "Thickness", "300", "8000,6000", "0,0"],
    );
    // The four walls are the only objects, in the order wallrectangle made them: south first.
    let south = doc.state().objects[0].id;
    let paper = curva_document::layouts::paper_size("A4").expect("A4 paper");
    let sheet = doc.add_layout("House".to_owned(), paper, true);
    doc.set_space(Some(sheet));
    let frame = doc.add(
        Curve::polyline(
            vec![
                [50.0, 50.0, 0.0],
                [250.0, 50.0, 0.0],
                [250.0, 250.0, 0.0],
                [50.0, 250.0, 0.0],
            ],
            true,
        )
        .expect("a frame"),
    );
    doc.add_detail(
        sheet,
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 4000.0,
            scale: Some(0.01),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    doc.set_space(None);
    let page = layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display)
        .expect("the sheet prints");
    let xs: Vec<f64> = with_strokes(&page.marks)
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line {
                points,
                source: Some(s),
                ..
            } if *s == south => Some(points.iter().map(|p| p[0]).collect::<Vec<f64>>()),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(!xs.is_empty(), "the south wall prints lines");
    let (lo, hi) = xs
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &x| {
            (lo.min(x), hi.max(x))
        });
    // 8000 mm at 1:100 is 80 mm on the page.
    assert!((hi - lo - 80.0).abs() < 1e-6, "{} mm", hi - lo);
}
