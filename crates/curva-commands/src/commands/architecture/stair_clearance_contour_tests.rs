use crate::commands::run;
use curva_document::Document;
use curva_kernel::Curve;

fn contour_corners(doc: &Document) -> Vec<[f64; 3]> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| o.shape.curve())
        .flat_map(|c| match c {
            Curve::Polyline { points, .. } => points.clone(),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn the_contour_is_where_the_treads_are_within_head_room_of_the_floor_above() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "4500,0", "", ""]);
    let stair = doc.state().objects.last().expect("the stair").id;
    doc.select(&[stair]);
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "stairclearancecontour");
    processor.submit(&mut doc, "");
    let corners = contour_corners(&doc);
    assert!(!corners.is_empty(), "a contour was drawn");
    let (lo, hi) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p[0]), hi.max(p[0]))
    });
    // The floor above is 200 thick at 3 m: its underside is 2800, the head is 2100 over a tread,
    // so treads higher than 700 mm (from the fourth, 964 mm along: 3 of 14 treads of 4500 / 14 mm) need the opening.
    assert!(
        (lo - 964.29).abs() < 1.0 && (hi - 4500.0).abs() < 1.0,
        "{lo} {hi}"
    );
    let (low, high) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p[1]), hi.max(p[1]))
    });
    assert!(
        (low + 500.0).abs() < 1.0 && (high - 500.0).abs() < 1.0,
        "the stair's width"
    );
    assert!(
        corners.iter().all(|p| (p[2] - 3000.0).abs() < 1e-6),
        "at the floor above"
    );
}

#[test]
fn a_clearance_the_stair_never_reaches_draws_nothing() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "4500,0", "", ""]);
    let stair = doc.state().objects.last().expect("the stair").id;
    let before = doc.state().objects.len();
    // The options are set with nothing selected, then the stair is picked and Enter runs the command.
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "stairclearancecontour");
    processor.submit(&mut doc, "clearanceheight");
    processor.submit(&mut doc, "100");
    processor.submit(&mut doc, "slabthickness");
    processor.submit(&mut doc, "50");
    doc.select(&[stair]);
    processor.submit(&mut doc, "");
    assert_eq!(
        doc.state().objects.len(),
        before,
        "no tread is that near the floor"
    );
}
