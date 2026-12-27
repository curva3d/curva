//! Tests of `Column` and `Beam` (see `member.rs`).

use crate::commands::run;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_architecture::roofs::ROOF_TYPE;
use curva_architecture::slabs;
use curva_architecture::slabs::SLAB_TYPE;
use curva_document::Document;
use curva_document::Unit;
use curva_document::opo::PATH;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_kernel::{Curve, Point};

fn members(doc: &Document, opo_type: &str) -> Vec<OpoObject> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .filter(|o| o.opo_type == opo_type)
        .cloned()
        .collect()
}

#[test]
fn a_column_is_drawn_on_the_current_level_and_moves_with_it() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 0.0).expect("a level");
    let first = doc.add_level("First floor", 3000.0).expect("a level");
    doc.set_current_level(first);
    run(&mut doc, &["column", "2000,1000"]);
    let id = doc.state().objects.last().expect("the column").id;
    let column = members(&doc, "IfcColumn").remove(0);
    assert_eq!(column.level.map(|l| l.id), Some(first));
    assert_eq!(column.inputs["path"][0][2], 3000.0);
    doc.set_level_elevation(first, 3500.0);
    assert_eq!(members(&doc, "IfcColumn")[0].inputs["path"][0][2], 3500.0);
    assert!(doc.put_on_level(id, Some(ground)));
    assert_eq!(members(&doc, "IfcColumn")[0].inputs["path"][0][2], 0.0);
}

#[test]
fn a_beam_is_drawn_on_the_current_level_and_moves_with_it() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 0.0).expect("a level");
    let first = doc.add_level("First floor", 3000.0).expect("a level");
    doc.set_current_level(first);
    run(&mut doc, &["beam", "0,0", "6000,0"]);
    let id = doc.state().objects.last().expect("the beam").id;
    let beam = members(&doc, "IfcBeam").remove(0);
    assert_eq!(beam.level.map(|l| l.id), Some(first));
    assert_eq!(beam.inputs["path"][0][2], 3000.0);
    doc.set_level_elevation(first, 3500.0);
    assert_eq!(members(&doc, "IfcBeam")[0].inputs["path"][0][2], 3500.0);
    assert!(doc.put_on_level(id, Some(ground)));
    assert_eq!(members(&doc, "IfcBeam")[0].inputs["path"][0][2], 0.0);
}

#[test]
fn a_click_makes_a_column_that_stands_on_its_point() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["column", "2000,1000"]);
    assert!(!processor.is_running());
    let columns = members(&doc, "IfcColumn");
    assert_eq!(columns.len(), 1);
    assert_eq!(columns[0].inputs["path"][0], [2000.0, 1000.0, 0.0]);
    assert_eq!(columns[0].inputs["path"][1], [2000.0, 1000.0, 2700.0]);
    assert!(columns[0].built.is_some());
}

#[test]
fn two_clicks_make_a_beam_between_them() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["beam", "0,0", "6000,0"]);
    assert!(!processor.is_running());
    let beams = members(&doc, "IfcBeam");
    assert_eq!(beams.len(), 1);
    assert_eq!(beams[0].inputs["path"][0], [0.0, 0.0, 0.0]);
    assert_eq!(beams[0].inputs["path"][1], [6000.0, 0.0, 0.0]);
    assert!(beams[0].built.is_some());
}

#[test]
fn a_column_keeps_its_profile_and_height() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["column", "profile", "circle", "height", "4000", "0,0"],
    );
    let columns = members(&doc, "IfcColumn");
    assert_eq!(columns.len(), 1);
    assert_eq!(columns[0].values["profile_kind"], "circle");
    assert_eq!(columns[0].inputs["path"][1], [0.0, 0.0, 4000.0]);
}

fn guide(doc: &mut Document, a: Point, b: Point) -> u64 {
    doc.add(Curve::line(a, b).expect("a line"))
}

/// Three guides across x at 0, 4000 and 8000 and three along y at 0, 3000 and 6000, in mm.
fn grid_of_guides(doc: &mut Document) -> Vec<u64> {
    let mut ids = Vec::new();
    for x in [0.0, 4000.0, 8000.0] {
        ids.push(guide(doc, [x, -3000.0, 0.0], [x, 9000.0, 0.0]));
    }
    for y in [0.0, 3000.0, 6000.0] {
        ids.push(guide(doc, [-2000.0, y, 0.0], [10000.0, y, 0.0]));
    }
    ids
}

#[test]
fn a_grid_of_guides_gets_one_column_at_each_of_its_nine_crossings() {
    let mut doc = Document::default();
    let ids = grid_of_guides(&mut doc);
    doc.select(&ids);
    run(&mut doc, &["column", "onguides"]);
    let columns = members(&doc, COLUMN_TYPE);
    assert_eq!(columns.len(), 9);
    let mut spots: Vec<[f64; 2]> = columns
        .iter()
        .map(|c| [c.inputs[PATH][0][0], c.inputs[PATH][0][1]])
        .collect();
    spots.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    assert_eq!(spots[0], [0.0, 0.0]);
    assert!(spots.contains(&[4000.0, 3000.0]));
    assert!(spots.contains(&[8000.0, 6000.0]));
    // Each stands on the floor and is 2700 mm tall, as a clicked column is.
    assert!(columns.iter().all(|c| c.inputs[PATH][0][2] == 0.0));
    assert!(columns.iter().all(|c| c.inputs[PATH][1][2] == 2700.0));
}

#[test]
fn two_guides_that_cross_once_give_one_column_at_their_crossing() {
    // The line along x at y = 0 and the one at x = 5000 cross at (5000, 0).
    let mut doc = Document::default();
    let a = guide(&mut doc, [0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]);
    let b = guide(&mut doc, [5000.0, -5000.0, 0.0], [5000.0, 5000.0, 0.0]);
    doc.select(&[a, b]);
    run(&mut doc, &["column", "onguides"]);
    let columns = members(&doc, COLUMN_TYPE);
    assert_eq!(columns.len(), 1);
    assert_eq!(columns[0].inputs[PATH][0], [5000.0, 0.0, 0.0]);
}

#[test]
fn a_crossing_that_already_has_a_column_is_skipped() {
    let mut doc = Document::default();
    let a = guide(&mut doc, [0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]);
    let b = guide(&mut doc, [5000.0, -5000.0, 0.0], [5000.0, 5000.0, 0.0]);
    // A column clicked on the crossing at (5000, 0) is already there.
    run(&mut doc, &["column", "5000,0"]);
    doc.select(&[a, b]);
    run(&mut doc, &["column", "onguides"]);
    assert_eq!(
        members(&doc, COLUMN_TYPE).len(),
        1,
        "the crossing already has one"
    );
}

#[test]
fn a_curved_guide_gives_no_crossing_as_its_chord_would() {
    // A spline bowing up to y = 3000 is not straight, so it gives no guide piece. Its chord would
    // cross the line at x = 5000 at (5000, 0), which must not make a column.
    let mut doc = Document::default();
    let curved = doc.add(
        Curve::interpolated(
            vec![[0.0, 0.0, 0.0], [5000.0, 3000.0, 0.0], [10000.0, 0.0, 0.0]],
            false,
        )
        .expect("a curve"),
    );
    let straight = guide(&mut doc, [5000.0, -5000.0, 0.0], [5000.0, 5000.0, 0.0]);
    doc.select(&[curved, straight]);
    run(&mut doc, &["column", "onguides"]);
    assert!(members(&doc, COLUMN_TYPE).is_empty());
}

#[test]
fn a_two_point_polyline_guide_gives_its_column_at_its_crossing() {
    // A polyline of two points is one straight segment, which must count as a guide. Its line
    // along x at y = 0 crosses the line at x = 5000 at (5000, 0).
    let mut doc = Document::default();
    let polyline = doc.add(
        Curve::polyline(vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]], false).expect("a polyline"),
    );
    let straight = guide(&mut doc, [5000.0, -5000.0, 0.0], [5000.0, 5000.0, 0.0]);
    doc.select(&[polyline, straight]);
    run(&mut doc, &["column", "onguides"]);
    let columns = members(&doc, COLUMN_TYPE);
    assert_eq!(columns.len(), 1);
    assert_eq!(columns[0].inputs[PATH][0], [5000.0, 0.0, 0.0]);
}

#[test]
fn a_guide_grid_gives_a_column_at_each_of_its_crossings() {
    // A grid of three rows and three columns between two corners makes six lines, each a guide.
    // Its rows run along x at y = -1000, 3000 and 7000, and its columns along y at x = -1000,
    // 4000 and 9000: nine crossings.
    let mut doc = Document::default();
    run(
        &mut doc,
        &["Guide", "Grid", "-1000,-1000", "9000,7000", "3 3", ""],
    );
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    assert_eq!(ids.len(), 6, "three rows and three columns");
    doc.select(&ids);
    run(&mut doc, &["column", "onguides"]);
    let columns = members(&doc, COLUMN_TYPE);
    assert_eq!(columns.len(), 9);
    let spots: Vec<[f64; 2]> = columns
        .iter()
        .map(|c| [c.inputs[PATH][0][0], c.inputs[PATH][0][1]])
        .collect();
    assert!(spots.contains(&[-1000.0, -1000.0]));
    assert!(spots.contains(&[4000.0, 3000.0]));
    assert!(spots.contains(&[9000.0, 7000.0]));
}

/// Each corner is a justification of its own: top left is left across and top down.
#[test]
fn a_column_justified_at_a_corner_keeps_both_its_places() {
    let mut doc = Document::default();
    run(&mut doc, &["column", "justification", "top left", "0,0"]);
    let columns = members(&doc, "IfcColumn");
    assert_eq!(columns[0].values["justification_h"], "left");
    assert_eq!(columns[0].values["justification_v"], "top");
}

#[test]
fn a_beam_keeps_its_justification() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["beam", "justification", "bottom", "0,0", "6000,0"],
    );
    let beams = members(&doc, "IfcBeam");
    assert_eq!(beams[0].values["justification_v"], "bottom");
}

fn beam_path(doc: &Document) -> [Point; 2] {
    let id = doc
        .state()
        .objects
        .iter()
        .map(|o| o.id)
        .find(|id| doc.opo_object(*id).is_some_and(|o| o.opo_type == BEAM_TYPE))
        .expect("a beam");
    let points = doc
        .opo_object(id)
        .and_then(|o| o.inputs.get(PATH))
        .expect("a path");
    [points[0], points[1]]
}

#[test]
fn a_beam_with_an_elevation_stands_that_far_above_its_level() {
    let mut doc = Document::default();
    run(&mut doc, &["beam", "elevation", "2700", "0,0", "6000,0"]);
    let [a, b] = beam_path(&doc);
    assert!((a[2] - 2700.0).abs() < 1e-6);
    assert!((b[2] - 2700.0).abs() < 1e-6);
}

#[test]
fn a_beam_without_an_elevation_is_where_it_was() {
    let mut doc = Document::default();
    run(&mut doc, &["beam", "0,0", "6000,0"]);
    let [a, b] = beam_path(&doc);
    assert!(a[2].abs() < 1e-6 && b[2].abs() < 1e-6);
}

#[test]
fn a_sloped_beam_keeps_its_slope_with_the_elevation_added() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["beam", "elevation", "2700", "0,0,0", "6000,0,600"],
    );
    let [a, b] = beam_path(&doc);
    assert!((a[2] - 2700.0).abs() < 1e-6);
    assert!((b[2] - 3300.0).abs() < 1e-6);
}

/// A square cover of `side` at height `z` (a slab or a roof), built as the document builds it.
fn cover(doc: &mut Document, kind: &str, side: f64, z: f64) -> u64 {
    curva_document::opo::set_builder(curva_architecture::builder::rebuild);
    let square = vec![
        [-side, -side, z],
        [side, -side, z],
        [side, side, z],
        [-side, side, z],
    ];
    let id = doc.add_opo(OpoObject::new(kind).with_input(BOUNDARY, square));
    doc.refresh_history();
    id
}

fn column_id(doc: &Document) -> u64 {
    doc.state()
        .objects
        .iter()
        .map(|o| o.id)
        .find(|&id| {
            doc.opo_object(id)
                .is_some_and(|o| o.opo_type == COLUMN_TYPE)
        })
        .expect("a column")
}

fn column_top(doc: &Document) -> f64 {
    members(doc, COLUMN_TYPE).remove(0).inputs[PATH][1][2]
}

/// The top of a column covered at `x` by a roof of side 1000 at height 3000.
fn top_under_roof(x: f64) -> f64 {
    let mut doc = Document::default();
    let roof = cover(&mut doc, ROOF_TYPE, 1000.0, 3000.0);
    doc.select(&[roof]);
    let at = format!("{x},0");
    run(&mut doc, &["column", "covered", at.as_str()]);
    column_top(&doc)
}

#[test]
fn a_column_under_a_slab_stops_at_the_slabs_underside_on_its_axis() {
    let mut doc = Document::default();
    let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
    doc.select(&[plate]);
    run(&mut doc, &["column", "covered", "0,0"]);
    let low = doc
        .cover_underside(plate, 0.0, 0.0)
        .expect("the slab is built under the axis");
    assert!(low < 3000.0 && low > 2500.0, "underside {low}");
    assert!((column_top(&doc) - low).abs() < 1e-6);
    let column = members(&doc, COLUMN_TYPE).remove(0);
    assert_eq!(column.cover.map(|c| c.object), Some(plate));
}

#[test]
fn a_column_covered_by_something_that_is_not_a_slab_or_roof_is_not_made() {
    let mut doc = Document::default();
    run(&mut doc, &["column", "0,0"]);
    let id = column_id(&doc);
    doc.select(&[id]);
    run(&mut doc, &["column", "covered", "0,3000"]);
    assert_eq!(members(&doc, COLUMN_TYPE).len(), 1);
}

#[test]
fn an_axis_that_misses_the_cover_keeps_the_columns_height() {
    let mut plain = Document::default();
    run(&mut plain, &["column", "5000,5000"]);
    let height = column_top(&plain);
    let mut doc = Document::default();
    let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
    doc.select(&[plate]);
    run(&mut doc, &["column", "covered", "5000,5000"]);
    assert!((column_top(&doc) - height).abs() < 1e-6);
    let column = members(&doc, COLUMN_TYPE).remove(0);
    assert_eq!(column.cover.map(|c| c.object), Some(plate));
}

#[test]
fn in_a_metre_model_a_column_stops_under_its_cover_plus_the_extension() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    let plate = cover(&mut doc, SLAB_TYPE, 1.0, 2.6);
    doc.select(&[plate]);
    run(&mut doc, &["column", "covered", "extension", "0.05", "0,0"]);
    let low = doc
        .cover_underside(plate, 0.0, 0.0)
        .expect("the slab is built under the axis");
    assert!(low < 2.6 && low > 2.3, "underside {low}");
    let cover = members(&doc, COLUMN_TYPE).remove(0).cover.expect("covered");
    assert!((cover.extension - 0.05).abs() < 1e-9);
    assert!((column_top(&doc) - (low + 0.05)).abs() < 1e-9);
}

#[test]
fn under_a_sloped_roof_the_column_at_the_ridge_is_higher_than_at_the_eave() {
    let ridge = top_under_roof(0.0);
    let eave = top_under_roof(900.0);
    assert!(ridge > eave + 1.0, "ridge {ridge}, eave {eave}");
}

#[test]
fn a_copied_column_keeps_its_cover_only_when_the_cover_is_copied_too() {
    let mut doc = Document::default();
    let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
    doc.select(&[plate]);
    run(&mut doc, &["column", "covered", "0,0"]);
    let column = column_id(&doc);
    let copies = doc.copy(&[column, plate], [5000.0, 0.0, 0.0]);
    let new_column = copies
        .iter()
        .copied()
        .find(|&id| {
            doc.opo_object(id)
                .is_some_and(|o| o.opo_type == COLUMN_TYPE)
        })
        .expect("the copied column");
    let new_plate = copies
        .iter()
        .copied()
        .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == SLAB_TYPE))
        .expect("the copied slab");
    let linked = doc.opo_object(new_column).and_then(|o| o.cover);
    assert_eq!(linked.map(|c| c.object), Some(new_plate));
    let alone = doc.copy(&[column], [9000.0, 0.0, 0.0]);
    let unlinked = doc.opo_object(alone[0]).and_then(|o| o.cover);
    assert_eq!(unlinked, None);
}

#[test]
fn a_deleted_cover_unlinks_its_column_which_keeps_its_top_until_undo() {
    let mut doc = Document::default();
    let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
    doc.select(&[plate]);
    run(&mut doc, &["column", "covered", "extension", "50", "0,0"]);
    let column = column_id(&doc);
    let top = column_top(&doc);
    let before = doc.state().clone();
    doc.remove(&[plate]);
    doc.refresh_history();
    doc.record_change(before);
    let gone = doc.opo_object(column).expect("the column stays");
    assert_eq!(gone.cover, None);
    assert!((column_top(&doc) - top).abs() < 1e-6);
    assert!(doc.undo());
    let back = doc.opo_object(column).and_then(|o| o.cover);
    assert_eq!(back.map(|c| c.object), Some(plate));
}

#[test]
fn raising_the_slab_moves_its_column_and_one_undo_puts_it_back() {
    let mut doc = Document::default();
    let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
    doc.select(&[plate]);
    run(&mut doc, &["column", "covered", "0,0"]);
    let before_top = column_top(&doc);
    let before = doc.state().clone();
    doc.edit_opo(plate, |o| o.values = slabs::values("top", 500.0));
    doc.refresh_history();
    doc.record_change(before);
    assert!((column_top(&doc) - before_top - 500.0).abs() < 1e-6);
    assert!(doc.undo());
    assert!((column_top(&doc) - before_top).abs() < 1e-6);
}

#[test]
fn a_200_mm_slab_with_its_top_at_3000_stops_the_column_at_2800() {
    let mut doc = Document::default();
    let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
    doc.edit_opo(plate, |o| o.values = slabs::bare_concrete("top", 0.0, 0.2));
    doc.refresh_history();
    doc.select(&[plate]);
    run(&mut doc, &["column", "covered", "0,0"]);
    assert!(
        (column_top(&doc) - 2800.0).abs() < 1e-6,
        "top {}",
        column_top(&doc)
    );
}

#[test]
fn a_slab_aligned_by_its_bottom_at_3000_stops_the_column_at_3000() {
    let mut doc = Document::default();
    let plate = cover(&mut doc, SLAB_TYPE, 1000.0, 3000.0);
    doc.edit_opo(plate, |o| {
        o.values = slabs::bare_concrete("bottom", 0.0, 0.2)
    });
    doc.refresh_history();
    doc.select(&[plate]);
    run(&mut doc, &["column", "covered", "0,0"]);
    assert!(
        (column_top(&doc) - 3000.0).abs() < 1e-6,
        "top {}",
        column_top(&doc)
    );
}
