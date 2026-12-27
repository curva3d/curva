//! House day, the sheets: the house drawn at 1:100 on A4 sheets, printed by the page builder. The
//! plan prints the south wall 80 mm long for 8000 mm; the front elevation prints it 30 mm high for
//! 3000 mm. It lives in the app because the test needs the commands and the print path.

use curva_commands::Processor;
use curva_document::Document;
use curva_document::drawing::{Mark, with_strokes};
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_document::opo::PATH;
use curva_kernel::Curve;
use curva_viewport::print::{PrintColour, layout_page};

fn submit_all(doc: &mut Document, lines: &[&str]) {
    let mut processor = Processor::default();
    for line in lines {
        processor.submit(doc, line);
    }
}

/// The wall that runs from (0, 0) to (8000, 0): the house's south wall, found by its path.
fn south_wall(doc: &Document) -> u64 {
    doc.state()
        .objects
        .iter()
        .map(|o| o.id)
        .find(|&id| {
            doc.opo_object(id)
                .and_then(|w| w.inputs.get(PATH))
                .is_some_and(|p| {
                    p.len() >= 2
                        && p[0][0].abs() < 1e-6
                        && p[0][1].abs() < 1e-6
                        && (p[p.len() - 1][0] - 8000.0).abs() < 1e-6
                        && p[p.len() - 1][1].abs() < 1e-6
                })
        })
        .expect("the south wall")
}

/// A sheet on A4 with one detail of the house, `projection` seen at 1:100 in a 200 mm frame.
fn sheet_with_view(doc: &mut Document, name: &str, projection: &str) -> u64 {
    let paper = curva_document::layouts::paper_size("A4").expect("A4 paper");
    let sheet = doc.add_layout(name.to_owned(), paper, true);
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
            projection: projection.to_owned(),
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
    sheet
}

/// The extent, in page millimetres, of the lines `object` prints on `sheet`, along `axis` (0 is
/// across the page, 1 is up it).
fn printed_extent(doc: &Document, sheet: u64, object: u64, axis: usize) -> f64 {
    let page = layout_page(doc, sheet, &FieldContext::default(), PrintColour::Display)
        .expect("the sheet prints");
    let values: Vec<f64> = with_strokes(&page.marks)
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line {
                points,
                source: Some(s),
                ..
            } if *s == object => Some(points.iter().map(|p| p[axis]).collect::<Vec<f64>>()),
            _ => None,
        })
        .flatten()
        .collect();
    let (lo, hi) = values
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
            (lo.min(v), hi.max(v))
        });
    hi - lo
}

#[test]
fn the_south_wall_prints_80_mm_long_and_30_mm_high_at_1_to_100() {
    let mut doc = Document::default();
    submit_all(&mut doc, &["level", "Ground", ""]);
    submit_all(
        &mut doc,
        &["wallrectangle", "Thickness", "300", "8000,6000", "0,0"],
    );
    let south = south_wall(&doc);
    let plan = sheet_with_view(&mut doc, "Plan", "Top");
    let elevation = sheet_with_view(&mut doc, "Elevation", "Front");
    // 8000 mm at 1:100 is 80 mm across the plan; 3000 mm at 1:100 is 30 mm up the elevation.
    let across = printed_extent(&doc, plan, south, 0);
    assert!((across - 80.0).abs() < 1e-6, "plan: {across} mm");
    let up = printed_extent(&doc, elevation, south, 1);
    assert!((up - 30.0).abs() < 1e-6, "elevation: {up} mm");
}
