use super::*;
use crate::Document;
use crate::layouts::paper_size;

fn place(height: f64) -> Text {
    Text {
        content: String::new(),
        origin: [10.0, 20.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height,
        font: None,
        align: TextAlign::Left,
        style: 0,
    }
}

/// The extent along x of everything drawn.
fn span(drawing: &AnnotationDrawing) -> (f64, f64) {
    drawing
        .lines
        .iter()
        .filter_map(|c| c.sample().ok())
        .flatten()
        .fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(p[0]), hi.max(p[0]))
        })
}

#[test]
fn round_lengths_are_one_two_or_five_of_a_power_of_ten() {
    assert_eq!(round_length(3.2), (2.0, 4));
    assert_eq!(round_length(0.07), (0.05, 5));
    assert_eq!(round_length(1250.0), (1000.0, 5));
}

#[test]
fn a_scale_bar_follows_its_details_scale() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
    let frame = 7;
    doc.add_detail(
        sheet,
        crate::layouts::Detail {
            crop: None,
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 100.0,
            scale: Some(1.0 / 50.0),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    let bar = ScaleBar {
        at: place(2.5),
        detail: frame,
        length: None,
        divisions: 0,
    };
    // The bar's blocks are 2 mm tall (0.8 text heights) from its point; labels sit above
    // them and the scale below.
    let bar_end = |drawing: &AnnotationDrawing| {
        drawing
            .lines
            .iter()
            .filter_map(|c| c.sample().ok())
            .filter(|p| p.iter().all(|q| (19.99..=22.01).contains(&q[1])))
            .flatten()
            .map(|q| q[0])
            .fold(f64::MIN, f64::max)
    };
    // 25 text heights is 62.5 mm on paper, 3.125 m at 1:50: a 2 m bar, 40 mm long.
    let drawing = scale_bar_drawing(&bar, doc.state(), Some(sheet));
    let (lo, _) = span(&drawing);
    assert!((lo - 10.0).abs() < 1.0, "starts at its point: {lo}");
    assert!(drawing.fills.len() >= 2 + 3, "two filled blocks, and words");
    let end = bar_end(&drawing);
    assert!((end - 50.0).abs() < 1e-6, "2 m at 1:50 is 40 mm: {end}");
    doc.change_detail(frame, |d| d.scale = Some(1.0 / 100.0));
    let drawing = scale_bar_drawing(&bar, doc.state(), Some(sheet));
    let end = bar_end(&drawing);
    // 62.5 mm is 6.25 m at 1:100: a 5 m bar, 50 mm long.
    assert!((end - 60.0).abs() < 1e-6, "5 m at 1:100 is 50 mm: {end}");
    let fixed = ScaleBar {
        length: Some(10_000.0),
        divisions: 2,
        ..bar
    };
    let end = bar_end(&scale_bar_drawing(&fixed, doc.state(), Some(sheet)));
    assert!(
        (end - 110.0).abs() < 1e-6,
        "a typed 10 m at 1:100 is 100 mm: {end}"
    );
}

#[test]
fn a_scale_bar_without_a_scaled_detail_shows_hashes() {
    let doc = Document::default();
    let bar = ScaleBar {
        at: place(2.5),
        detail: 99,
        length: None,
        divisions: 0,
    };
    let drawing = scale_bar_drawing(&bar, doc.state(), None);
    assert!(!drawing.fills.is_empty(), "#### is drawn");
    assert!(
        drawing
            .lines
            .iter()
            .all(|c| !matches!(c, Curve::Line { .. })),
        "no bar"
    );
}

/// A detail of `scale` on `sheet`, framed from `low` along the sheet.
fn detail_at(doc: &mut Document, sheet: u64, low: f64, scale: f64) {
    let space = doc.space();
    doc.set_space(Some(sheet));
    let outline = Curve::polyline(
        vec![
            [low, 20.0, 0.0],
            [low + 50.0, 20.0, 0.0],
            [low + 50.0, 60.0, 0.0],
            [low, 60.0, 0.0],
        ],
        true,
    )
    .unwrap();
    let frame = doc.add(outline);
    doc.set_space(space);
    doc.add_detail(
        sheet,
        crate::layouts::Detail {
            crop: None,
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 4000.0,
            scale: Some(scale),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
}

#[test]
fn the_sheet_index_gives_a_sheets_scale_and_its_latest_date() {
    let mut doc = Document::default();
    let paper = paper_size("A3").unwrap();
    let plans = doc.add_layout("Plans".to_owned(), paper, true);
    detail_at(&mut doc, plans, 20.0, 0.01);
    detail_at(&mut doc, plans, 90.0, 0.01);
    let sections = doc.add_layout("Sections".to_owned(), paper, true);
    detail_at(&mut doc, sections, 20.0, 0.01);
    detail_at(&mut doc, sections, 90.0, 0.02);
    let details = doc.add_layout("Details".to_owned(), paper, true);
    for (low, scale) in [(20.0, 0.01), (90.0, 0.02), (160.0, 0.05), (230.0, 0.1)] {
        detail_at(&mut doc, details, low, scale);
    }
    let revision = |date: &str| crate::sheet::Revision {
        mark: "A".to_owned(),
        date: date.to_owned(),
        description: "Issued".to_owned(),
        by: String::new(),
    };
    doc.add_revision(plans, revision("01.12.2026"));
    doc.add_revision(plans, revision("14.12.2026"));
    let table = Table {
        at: place(2.5),
        kind: TableKind::SheetIndex,
        headings: Vec::new(),
        title: None,
        width: None,
        unnamed: None,
        sheet_list: false,
    };
    let rows = table_rows(&table, doc.state());
    assert_eq!(rows[0][3], "1:100", "the details share a scale");
    assert_eq!(rows[0][4], "14.12.2026", "the latest revision's date");
    assert_eq!(rows[1][3], "1:100, 1:50", "two scales are both written");
    assert_eq!(rows[1][4], "", "no revision, no date");
    assert_eq!(rows[2][3], "As shown", "more than three scales");
}

#[test]
fn the_sheet_index_follows_the_layouts() {
    let mut doc = Document::default();
    let paper = paper_size("A3").unwrap();
    let first = doc.add_layout("Plans".to_owned(), paper, true);
    doc.add_layout("Sections".to_owned(), paper, true);
    doc.set_layout_text(first, "Title", "Ground floor");
    let table = Table {
        at: place(2.5),
        kind: TableKind::SheetIndex,
        headings: vec![
            "No.".into(),
            "Sheet".into(),
            "Title".into(),
            "Scale".into(),
            "Date".into(),
        ],
        title: Some("Sheet index".into()),
        width: None,
        unnamed: None,
        sheet_list: false,
    };
    assert_eq!(
        table_rows(&table, doc.state()),
        vec![
            vec![
                "1".to_owned(),
                "Plans".into(),
                "Ground floor".into(),
                String::new(),
                String::new()
            ],
            vec![
                "2".to_owned(),
                "Sections".into(),
                String::new(),
                String::new(),
                String::new()
            ],
        ]
    );
    let before = table_drawing(&table, doc.state());
    doc.rename_layout(first, "General arrangement".to_owned());
    assert_eq!(table_rows(&table, doc.state())[0][1], "General arrangement");
    let after = table_drawing(&table, doc.state());
    assert!(
        span(&after).1 > span(&before).1,
        "wider for the longer name"
    );
}

#[test]
fn a_revision_table_stretches_to_its_width_and_grows_upwards() {
    let mut doc = Document::default();
    let sheet = doc.add_layout("Plans".to_owned(), paper_size("A3").unwrap(), true);
    let table = Table {
        at: place(2.5),
        kind: TableKind::Revisions(sheet),
        headings: vec![
            "Rev".into(),
            "Date".into(),
            "Description".into(),
            "By".into(),
        ],
        title: None,
        width: Some(180.0),
        unnamed: None,
        sheet_list: false,
    };
    let empty = table_drawing(&table, doc.state());
    let (lo, hi) = span(&empty);
    assert!(
        (lo - 10.0).abs() < 1e-6 && (hi - 190.0).abs() < 1e-6,
        "{lo} {hi}"
    );
    doc.add_revision(
        sheet,
        Revision {
            mark: "A".into(),
            date: "2026-11-15".into(),
            description: "Issued for planning".into(),
            by: "LV".into(),
        },
    );
    let top = |d: &AnnotationDrawing| {
        d.lines
            .iter()
            .filter_map(|c| c.sample().ok())
            .flatten()
            .map(|p| p[1])
            .fold(f64::MIN, f64::max)
    };
    let one = table_drawing(&table, doc.state());
    assert!((top(&one) - (20.0 + 10.0)).abs() < 1e-6, "two rows of 5 mm");
    assert!(top(&empty) < top(&one));
}

#[test]
fn a_sheet_list_has_six_columns_and_its_scale_lists_the_scales_its_details_have() {
    let mut doc = Document::default();
    let paper = paper_size("A3").unwrap();
    let sheet = doc.add_layout("Plans".to_owned(), paper, true);
    detail_at(&mut doc, sheet, 10.0, 0.01);
    detail_at(&mut doc, sheet, 120.0, 0.02);
    let table = Table {
        at: place(2.5),
        kind: TableKind::SheetIndex,
        headings: Vec::new(),
        title: None,
        width: None,
        unnamed: None,
        sheet_list: true,
    };
    let rows = table_rows(&table, doc.state());
    assert_eq!(
        rows[0].len(),
        6,
        "number, name, scale, paper, revision, date"
    );
    assert_eq!(rows[0][2], "1:100, 1:50");
    assert_eq!(rows[0][3], "A3");
    let old = Table {
        sheet_list: false,
        ..table
    };
    assert_eq!(
        table_rows(&old, doc.state())[0].len(),
        5,
        "an older index keeps its five"
    );
}
