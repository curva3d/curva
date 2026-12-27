//! Checks run over every sheet command at once: each one, done and undone once, leaves the
//! document as it was, and a locked detail keeps its size and scale with the reason said.

use crate::commands::run;
use curva_document::Document;

/// Each sheet command with the lines that set up a sheet for it, and the command's own lines.
const SHEET_COMMANDS: &[(&str, &[&str], &[&str])] = &[
    ("Layout", &[], &["Layout", "", "0", ""]),
    ("CopyLayout", &["Layout", "", "0", ""], &["CopyLayout"]),
    (
        "DuplicateLayout",
        &["Layout", "", "0", ""],
        &["DuplicateLayout"],
    ),
    (
        "UseAsTemplate",
        &["Layout", "", "0", ""],
        &["UseAsTemplate"],
    ),
    (
        "NumberSheets",
        &["Layout", "", "0", "", "Layout", "", "0", ""],
        &["NumberSheets", "S-", "10"],
    ),
    (
        "NorthArrow",
        &["Layout", "", "0", ""],
        &["NorthArrow", "30,30"],
    ),
    (
        "SheetIndex",
        &["Layout", "", "0", ""],
        &["SheetIndex", "0,0"],
    ),
    (
        "TitleBlock",
        &["Layout", "", "0", ""],
        &["TitleBlock", "20,20"],
    ),
    (
        "Revision",
        &["Layout", "", "0", ""],
        &["Revision", "", "Doors moved", "AB"],
    ),
    (
        "Detail",
        &["Circle", "0,0", "50", "Layout", "", "0", ""],
        &["Detail", "20,20", "220,170"],
    ),
    (
        "ScaleBar",
        &[
            "Circle", "0,0", "50", "Layout", "", "0", "", "Detail", "20,20", "220,170",
        ],
        &["ScaleBar", "Length", "5", "Divisions", "5", "240,20"],
    ),
];

#[test]
fn each_sheet_command_is_one_undo_step_that_brings_the_document_back() {
    for (name, setup, command) in SHEET_COMMANDS {
        let mut doc = Document::default();
        run(&mut doc, setup);
        let before = doc.state().clone();
        run(&mut doc, command);
        assert_ne!(doc.state(), &before, "{name} changed nothing");
        assert!(doc.undo(), "{name} recorded no undo step");
        assert!(
            doc.state() == &before,
            "{name}: one undo does not bring back the document as it was"
        );
    }
}

#[test]
fn a_locked_detail_keeps_its_size_and_scale_and_says_why() {
    let mut doc = Document::default();
    run(&mut doc, &["Circle", "0,0", "50"]);
    run(&mut doc, &["Layout", "", "0", ""]);
    run(&mut doc, &["Detail", "20,20", "220,170"]);
    let frame = doc.state().objects.last().unwrap().id;
    doc.select(&[frame]);
    run(&mut doc, &["Detail", "Scale", "", "1:50"]);
    doc.select(&[frame]);
    run(&mut doc, &["Detail", "Lock", ""]);
    let sheet = doc.space().expect("a sheet is open");
    let locked = doc.details_on(sheet).remove(0);

    doc.select(&[frame]);
    let size = run(&mut doc, &["Detail", "Size", "", "150", "90"]);
    assert!(size.log().iter().any(|line| line.contains("locked")));
    doc.select(&[frame]);
    let scale = run(&mut doc, &["Detail", "Scale", "", "1:20"]);
    assert!(scale.log().iter().any(|line| line.contains("locked")));

    assert_eq!(
        doc.details_on(sheet).remove(0),
        locked,
        "the locked detail did not change"
    );
}

#[test]
fn a_locked_detail_frame_is_not_deleted() {
    let mut doc = Document::default();
    run(&mut doc, &["Circle", "0,0", "50"]);
    run(&mut doc, &["Layout", "", "0", ""]);
    run(&mut doc, &["Detail", "20,20", "220,170"]);
    let frame = doc.state().objects.last().unwrap().id;
    doc.select(&[frame]);
    run(&mut doc, &["Detail", "Lock", ""]);
    doc.select(&[frame]);
    let processor = run(&mut doc, &["Delete"]);
    assert!(processor.log().iter().any(|line| line.contains("locked")));
    assert!(doc.state().objects.iter().any(|o| o.id == frame));
}

#[test]
fn an_object_on_a_locked_layer_is_not_deleted() {
    let mut doc = Document::default();
    run(&mut doc, &["Circle", "0,0", "50"]);
    let circle = doc.state().objects[0].id;
    let layer = doc.state().objects[0].layer;
    doc.set_layer_locked(layer, true);
    doc.select(&[circle]);
    let processor = run(&mut doc, &["Delete"]);
    assert!(processor.log().iter().any(|line| line.contains("locked")));
    assert!(doc.state().objects.iter().any(|o| o.id == circle));
}

#[test]
fn a_locked_detail_refuses_a_change_of_view_and_takes_a_change_of_display() {
    let mut doc = Document::default();
    run(&mut doc, &["Circle", "0,0", "50"]);
    run(&mut doc, &["Layout", "", "0", ""]);
    run(&mut doc, &["Detail", "20,20", "220,170"]);
    let frame = doc.state().objects.last().unwrap().id;
    doc.select(&[frame]);
    run(&mut doc, &["Detail", "Lock", ""]);
    let sheet = doc.space().expect("a sheet is open");
    let before = doc.details_on(sheet).remove(0).0;
    assert!(!doc.change_detail(frame, |d| d.distance += 25.0), "refused");
    assert!(
        !doc.change_detail(frame, |d| d.target[0] += 10.0),
        "refused"
    );
    assert_eq!(
        doc.details_on(sheet).remove(0).0,
        before,
        "the view did not change"
    );
    assert!(doc.change_detail(frame, |d| d.display = "Shaded".to_owned()));
    assert_eq!(doc.details_on(sheet).remove(0).0.display, "Shaded");
}

#[test]
fn enter_with_too_little_says_why_and_makes_nothing() {
    let mut doc = Document::default();
    run(&mut doc, &["Circle", "0,0", "50"]);
    run(&mut doc, &["Layout", "", "0", ""]);
    let before = doc.state().clone();
    let processor = run(&mut doc, &["Detail", "20,20", ""]);
    assert!(
        processor
            .log()
            .iter()
            .any(|line| line.contains("second corner")),
        "{:?}",
        processor.log()
    );
    assert!(doc.state() == &before, "nothing was made");
}
