//! A section line through a small house, end to end: the view it makes is cut at the line, looks
//! the right way, and stays through undo, redo, saving and opening.

use crate::commands::run;
use curva_document::Document;
use curva_kernel::{Body, Curve};

/// Four walls round a 10 m by 8 m plan, 3 m high, 200 mm thick, from the origin.
fn house() -> Document {
    let mut doc = Document::default();
    for (origin, size) in [
        ([0.0, 0.0, 0.0], [10000.0, 200.0, 3000.0]),
        ([0.0, 7800.0, 0.0], [10000.0, 200.0, 3000.0]),
        ([0.0, 0.0, 0.0], [200.0, 8000.0, 3000.0]),
        ([9800.0, 0.0, 0.0], [200.0, 8000.0, 3000.0]),
    ] {
        doc.add_body(Body::cuboid(origin, size).expect("a wall"));
    }
    doc
}

/// The points of a section view's outlines, on the page: the cut faces and the lines behind them.
fn page_points(doc: &Document, cut: &curva_document::section_view::SectionCut) -> Vec<[f64; 3]> {
    doc.section_view_outlines(cut)
        .iter()
        .filter_map(|curve: &Curve| curve.sample().ok())
        .flatten()
        .collect()
}

#[test]
fn a_section_line_through_a_house_makes_a_cut_view_that_looks_right() {
    let mut doc = house();
    run(
        &mut doc,
        &["SectionLine", "-1000,4000", "11000,4000", "", "0,8000"],
    );
    let view = doc
        .saved_view("Section A")
        .expect("the section view")
        .clone();
    let cut = view.section_cut.clone().expect("a cut");
    // The side clicked, north of the line, is the side kept: the viewer looks north.
    assert_eq!(cut.keep, [0.0, 1.0, 0.0]);
    let page = page_points(&doc, &cut);
    assert!(!page.is_empty(), "the cut draws something");
    let min_x = page.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
    let max_x = page.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    let max_height = page.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);
    // Across the page: the west outer face (x = 0) is at the left, the east one (x = 10000) at the
    // right, measured from the line's start at x = -1000.
    assert!(
        (min_x - 1000.0).abs() < 1.0,
        "west wall on the left, got {min_x}"
    );
    assert!(
        (max_x - 11000.0).abs() < 1.0,
        "east wall on the right, got {max_x}"
    );
    // Up the page: the walls' height, 3 m.
    assert!(
        (max_height - 3000.0).abs() < 1.0,
        "height up, got {max_height}"
    );
}

#[test]
fn the_cut_view_is_one_undo_step_and_redo_brings_the_same_cut_back() {
    let mut doc = house();
    run(
        &mut doc,
        &["SectionLine", "-1000,4000", "11000,4000", "", "0,8000"],
    );
    let cut = doc
        .saved_view("Section A")
        .and_then(|view| view.section_cut.clone());
    assert!(doc.undo());
    assert!(doc.saved_view("Section A").is_none());
    assert!(doc.redo());
    assert_eq!(
        doc.saved_view("Section A")
            .and_then(|v| v.section_cut.clone()),
        cut
    );
}

#[test]
fn the_cut_view_keeps_its_cut_through_saving_and_opening() {
    let mut doc = house();
    run(
        &mut doc,
        &["SectionLine", "-1000,4000", "11000,4000", "", "0,8000"],
    );
    let before = doc.saved_view("Section A").expect("the view").clone();
    let folder = std::env::temp_dir().join("curva-section-house-test");
    std::fs::create_dir_all(&folder).expect("a folder");
    let path = folder.join("house.curva");
    doc.save(&path).expect("saved");
    let opened = Document::open(&path).expect("opened");
    let _ = std::fs::remove_dir_all(&folder);
    let after = opened
        .saved_view("Section A")
        .expect("the view after opening");
    assert_eq!(after.section_cut, before.section_cut);
    let cut = before.section_cut.expect("a cut");
    assert_eq!(page_points(&opened, &cut), page_points(&doc, &cut));
}

#[test]
fn a_height_limit_cuts_the_view_below_it() {
    let mut doc = house();
    run(
        &mut doc,
        &["SectionLine", "-1000,4000", "11000,4000", "", "0,8000"],
    );
    let mut cut = doc
        .saved_view("Section A")
        .unwrap()
        .section_cut
        .clone()
        .unwrap();
    assert_eq!(cut.height, None);
    cut.height = Some(1500.0);
    let top = page_points(&doc, &cut)
        .iter()
        .map(|p| p[1])
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (top - 1500.0).abs() < 1.0,
        "the view stops at the limit, got {top}"
    );
}
