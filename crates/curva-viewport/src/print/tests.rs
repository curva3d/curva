use super::*;
use curva_document::drawing::Mark;

fn lines(page: &Page) -> Vec<&Vec<[f64; 2]>> {
    page.marks
        .iter()
        .filter_map(|m| match m {
            Mark::Line { points, .. } => Some(points),
            Mark::Fill { .. } | Mark::Hatch { .. } => None,
            Mark::Text { .. } => None,
        })
        .collect()
}

#[test]
fn a_layout_prints_its_sheet_objects_at_paper_size() {
    let mut doc = Document::default();
    let paper = curva_document::layouts::paper_size("A4").unwrap();
    let sheet = doc.add_layout("Plan".to_owned(), paper, true);
    doc.set_space(Some(sheet));
    doc.add(Curve::line([10.0, 10.0, 0.0], [110.0, 10.0, 0.0]).unwrap());
    // A model line does not print where no detail shows it.
    doc.set_space(None);
    doc.add(Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
    let page = layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
    assert_eq!(page.name, "Plan");
    assert!((page.size[0] - 297.0).abs() < 1e-9 && (page.size[1] - 210.0).abs() < 1e-9);
    let found = lines(&page);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].first(), Some(&[10.0, 10.0]));
    // White on screen prints black.
    let Mark::Line { colour, .. } = &page.marks[0] else {
        panic!();
    };
    assert_eq!(*colour, [0.0; 3]);
}

#[test]
fn a_detail_prints_the_model_at_its_scale_clipped_to_its_frame() {
    let mut doc = Document::default();
    // A model line 10 m long, in millimetres, through the origin.
    doc.add(Curve::line([-5000.0, 0.0, 0.0], [5000.0, 0.0, 0.0]).unwrap());
    let paper = curva_document::layouts::paper_size("A4").unwrap();
    let sheet = doc.add_layout("Plan".to_owned(), paper, true);
    doc.set_space(Some(sheet));
    let frame = doc.add(
        Curve::polyline(
            vec![
                [50.0, 50.0, 0.0],
                [150.0, 50.0, 0.0],
                [150.0, 150.0, 0.0],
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
            scale: Some(0.01),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    let page = layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
    // At 1:100 the 10 m line is 100 mm on paper, exactly the frame's width: it runs across
    // the frame's middle, from edge to edge.
    let found = lines(&page);
    let across = found
        .iter()
        .find(|run| run.len() == 2 && (run[0][1] - 100.0).abs() < 1e-6)
        .expect("the model line across the detail");
    let xs = [
        across[0][0].min(across[1][0]),
        across[0][0].max(across[1][0]),
    ];
    assert!(
        (xs[0] - 50.0).abs() < 1e-6 && (xs[1] - 150.0).abs() < 1e-6,
        "{xs:?}"
    );
}

#[test]
fn text_prints_filled() {
    let mut doc = Document::default();
    let paper = curva_document::layouts::paper_size("A4").unwrap();
    let sheet = doc.add_layout("Plan".to_owned(), paper, true);
    doc.set_space(Some(sheet));
    doc.add_annotation(curva_document::annotation::Annotation::Text(
        curva_document::annotation::Text {
            content: "AB".to_owned(),
            origin: [20.0, 20.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 5.0,
            font: None,
            align: curva_document::annotation::TextAlign::Left,
            style: 0,
        },
    ));
    let page = layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
    // The letters print as filled outlines, and the words also go down once as searchable text
    // over them (the text layer), so a reader can find "AB".
    let fills = page
        .marks
        .iter()
        .filter(|m| matches!(m, Mark::Fill { .. }))
        .count();
    let words: Vec<&str> = page
        .marks
        .iter()
        .filter_map(|m| match m {
            Mark::Text { content, .. } => Some(content.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(fills, 2, "the letters print as filled outlines");
    assert_eq!(words, ["AB"], "and the words are searchable text");
}

/// Twice the model and shifted: a projection that keeps circles round.
fn scaled(p: Point) -> Option<[f64; 2]> {
    Some([2.0 * p[0] + 5.0, 2.0 * p[1] - 3.0])
}

/// The same, mirrored in x: the projected arc turns the other way.
fn mirrored(p: Point) -> Option<[f64; 2]> {
    Some([-2.0 * p[0] + 5.0, 2.0 * p[1] - 3.0])
}

/// Every projected point lies on the paper arc `carried` describes, within its sweep.
fn lies_on(carried: &PageArc, points: &[Point], project: &dyn Fn(Point) -> Option<[f64; 2]>) {
    let PageArc::Arc {
        centre,
        radius,
        start_deg,
        sweep_deg,
    } = carried
    else {
        panic!("an arc, not {carried:?}");
    };
    for p in points {
        let [x, y] = project(*p).unwrap();
        let distance = (x - centre[0]).hypot(y - centre[1]);
        assert!((distance - radius).abs() < 1e-6, "radius {distance}");
        let angle = (y - centre[1]).atan2(x - centre[0]).to_degrees();
        let turned = (angle - start_deg).rem_euclid(360.0);
        assert!(
            turned <= sweep_deg + 1e-6 || turned >= 360.0 - 1e-6,
            "turned {turned} of {sweep_deg}"
        );
    }
}

#[test]
fn an_arc_the_projection_keeps_round_is_carried_as_its_paper_arc() {
    let arc = Curve::Arc {
        centre: [10.0, 0.0, 0.0],
        radius: 3.0,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        sweep: std::f64::consts::FRAC_PI_2,
    };
    let placing = Placing {
        denominator: None,
        project: &scaled,
        frame: None,
        cuts: &[],
    };
    let points = arc.sample().unwrap();
    let carried = placing
        .arc_of(Some(&arc), &points)
        .expect("a circle on paper");
    let PageArc::Arc {
        centre,
        radius,
        start_deg,
        sweep_deg,
    } = &carried
    else {
        panic!("an arc, not {carried:?}");
    };
    assert!((centre[0] - 25.0).abs() < 1e-9 && (centre[1] + 3.0).abs() < 1e-9);
    assert!((radius - 6.0).abs() < 1e-9);
    assert!(start_deg.abs() < 1e-6 && (sweep_deg - 90.0).abs() < 1e-6);
    lies_on(&carried, &points, &scaled);
}

#[test]
fn a_mirrored_arc_is_carried_turning_counter_clockwise_from_its_start() {
    let arc = Curve::Arc {
        centre: [10.0, 0.0, 0.0],
        radius: 3.0,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        sweep: std::f64::consts::FRAC_PI_2,
    };
    let placing = Placing {
        denominator: None,
        project: &mirrored,
        frame: None,
        cuts: &[],
    };
    let points = arc.sample().unwrap();
    let carried = placing
        .arc_of(Some(&arc), &points)
        .expect("a circle on paper");
    let PageArc::Arc {
        start_deg,
        sweep_deg,
        ..
    } = &carried
    else {
        panic!("an arc, not {carried:?}");
    };
    assert!((start_deg - 90.0).abs() < 1e-6 && (sweep_deg - 90.0).abs() < 1e-6);
    lies_on(&carried, &points, &mirrored);
}

#[test]
fn a_circle_keeps_its_centre_and_radius_and_a_squashed_one_is_not_carried() {
    let circle = Curve::Circle {
        centre: [10.0, 0.0, 0.0],
        radius: 3.0,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
    };
    let placing = Placing {
        denominator: None,
        project: &scaled,
        frame: None,
        cuts: &[],
    };
    let points = circle.sample().unwrap();
    let Some(PageArc::Circle { centre, radius }) = placing.arc_of(Some(&circle), &points) else {
        panic!("a circle on paper");
    };
    assert!((centre[0] - 25.0).abs() < 1e-9 && (centre[1] + 3.0).abs() < 1e-9);
    assert!((radius - 6.0).abs() < 1e-9);
    let skewed = |p: Point| Some([2.0 * p[0] + p[1], 2.0 * p[1]]);
    let skew = Placing {
        denominator: None,
        project: &skewed,
        frame: None,
        cuts: &[],
    };
    assert!(skew.arc_of(Some(&circle), &points).is_none());
}

#[test]
fn an_arc_cut_by_the_frame_is_not_carried() {
    let arc = Curve::Circle {
        centre: [10.0, 0.0, 0.0],
        radius: 3.0,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
    };
    let points = arc.sample().unwrap();
    let outside = Placing {
        denominator: None,
        project: &scaled,
        frame: Some([[0.0, 0.0], [100.0, 100.0]]),
        cuts: &[],
    };
    assert!(outside.arc_of(Some(&arc), &points).is_none());
    let inside = Placing {
        denominator: None,
        project: &scaled,
        frame: Some([[-10.0, -10.0], [100.0, 100.0]]),
        cuts: &[],
    };
    assert!(inside.arc_of(Some(&arc), &points).is_some());
}
