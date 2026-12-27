use crate::commands::run;
use curva_architecture::members::{self, BEAM_TYPE, Kind};
use curva_architecture::slabs;
use curva_document::Document;
use curva_document::Unit;
use curva_document::opo::PATH;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_kernel::Point;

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
fn a_second_click_turns_the_column_to_face_it() {
    let mut doc = Document::default();
    run(&mut doc, &["column", "2000,2000", "2000,3000"]);
    let turned = members(&doc, "IfcColumn").remove(0);
    let roll = turned.values["roll"].as_f64().expect("a roll");
    assert!((roll - 90.0).abs() < 1e-6, "{roll}");
}

#[test]
fn the_two_offsets_move_a_column_and_a_beam_across_the_plan() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["column", "offsetx", "500", "offsety", "-300", "2000,2000"],
    );
    run(&mut doc, &["beam", "offsetx", "1000", "0,0", "3000,0"]);
    let column = members(&doc, "IfcColumn").remove(0);
    assert_eq!(column.inputs[PATH][0][0], 2500.0);
    assert_eq!(column.inputs[PATH][0][1], 1700.0);
    let beam = members(&doc, "IfcBeam").remove(0);
    assert_eq!(beam.inputs[PATH][0][0], 1000.0);
    assert_eq!(beam.inputs[PATH][1][0], 4000.0);
}

#[test]
fn every_profile_and_justification_name_is_stored_and_read_back() {
    for name in super::profile_names() {
        let kind = super::profile_kind(&name).expect("a kind");
        assert_eq!(super::profile_name(kind), Some(name.as_str()));
    }
    for name in super::justification_names() {
        let (h, v) = super::justification_pair(&name).expect("a pair");
        assert_eq!(super::justification_name(h, v), Some(name.as_str()));
    }
    assert_eq!(super::profile_kind("IBeam"), Some("i_section"));
    assert_eq!(super::justification_pair("Top left"), Some(("left", "top")));
}

#[test]
fn a_column_size_is_stored_in_metres_in_a_millimetre_model_and_a_metre_model() {
    let mut millimetres = Document::default();
    run(
        &mut millimetres,
        &["column", "width", "300", "depth", "200", "0,0"],
    );
    let mm = members(&millimetres, "IfcColumn").remove(0);
    assert!((mm.values["width"].as_f64().expect("a width") - 0.3).abs() < 1e-9);
    assert!((mm.values["depth"].as_f64().expect("a depth") - 0.2).abs() < 1e-9);

    let mut metres = Document::default();
    metres.set_unit(curva_document::Unit::Metres, false);
    run(
        &mut metres,
        &["column", "width", "0.3", "depth", "0.2", "0,0"],
    );
    let m = members(&metres, "IfcColumn").remove(0);
    assert!((m.values["width"].as_f64().expect("a width") - 0.3).abs() < 1e-9);
    assert!((m.values["depth"].as_f64().expect("a depth") - 0.2).abs() < 1e-9);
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

#[test]
fn a_column_takes_a_named_steel_section() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["column", "section", "IPE 300", "height", "4000", "0,0"],
    );
    let columns = members(&doc, "IfcColumn");
    assert_eq!(columns[0].values["section"], "IPE 300");
    assert_eq!(columns[0].values["profile_kind"], "i_section");
    assert!((columns[0].values["depth"].as_f64().unwrap() - 0.3).abs() < 1e-9);
    assert!((columns[0].values["flange_thickness"].as_f64().unwrap() - 0.0107).abs() < 1e-9);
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

#[test]
fn a_perpendicular_cut_is_square_to_the_beam_axis_at_each_end() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "beam",
            "StartCut",
            "Perpendicular",
            "EndCut",
            "Perpendicular",
            "0,0,0",
            "6000,0,0",
        ],
    );
    let beam = members(&doc, BEAM_TYPE).remove(0);
    assert_eq!(beam.values["start_cut"], "plane");
    assert!((beam.values["start_cut_nx"].as_f64().expect("a normal") + 1.0).abs() < 1e-9);
    assert!((beam.values["end_cut_nx"].as_f64().expect("a normal") - 1.0).abs() < 1e-9);
}

#[test]
fn a_perpendicular_cut_on_a_sloped_beam_is_along_its_slope() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["beam", "EndCut", "Perpendicular", "0,0,0", "6000,0,600"],
    );
    let beam = members(&doc, BEAM_TYPE).remove(0);
    let length = (6000.0f64 * 6000.0 + 600.0 * 600.0).sqrt();
    assert!((beam.values["end_cut_nx"].as_f64().expect("nx") - 6000.0 / length).abs() < 1e-9);
    assert!((beam.values["end_cut_nz"].as_f64().expect("nz") - 600.0 / length).abs() < 1e-9);
}

#[test]
fn a_vertical_cut_is_plumb_and_square_in_plan_on_a_sloped_beam() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "beam",
            "StartCut",
            "Vertical",
            "EndCut",
            "Vertical",
            "0,0,0",
            "6000,0,600",
        ],
    );
    let beam = members(&doc, BEAM_TYPE).remove(0);
    assert!((beam.values["end_cut_nx"].as_f64().expect("nx") - 1.0).abs() < 1e-9);
    assert!(beam.values["end_cut_nz"].as_f64().expect("nz").abs() < 1e-9);
    assert!((beam.values["start_cut_nx"].as_f64().expect("nx") + 1.0).abs() < 1e-9);
}

#[test]
fn a_horizontal_cut_points_straight_up_on_a_sloped_beam() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["beam", "EndCut", "Horizontal", "0,0,0", "6000,0,600"],
    );
    let beam = members(&doc, BEAM_TYPE).remove(0);
    assert!((beam.values["end_cut_nz"].as_f64().expect("nz") - 1.0).abs() < 1e-9);
    assert!(beam.values["end_cut_nx"].as_f64().expect("nx").abs() < 1e-9);
}

fn volume_of(path: [Point; 2], values: &serde_json::Map<String, serde_json::Value>) -> f64 {
    members::solids(Kind::Beam, path, values, 1.0)
        .map_err(|e| e.to_string())
        .expect("the beam's solids")
        .iter()
        .map(|body| body.volume().expect("a volume"))
        .sum()
}

#[test]
fn each_end_cut_keeps_most_of_the_beam_and_takes_away_a_little() {
    for kind in ["Vertical", "Perpendicular", "Horizontal"] {
        for option in ["StartCut", "EndCut"] {
            let mut doc = Document::default();
            run(&mut doc, &["beam", option, kind, "0,0,0", "6000,0,600"]);
            let beam = members(&doc, BEAM_TYPE).remove(0);
            let path = beam_path(&doc);
            let cut = volume_of(path, &beam.values);
            let mut uncut = beam.values.clone();
            uncut.retain(|key, _| !key.starts_with("start_cut") && !key.starts_with("end_cut"));
            let whole = volume_of(path, &uncut);
            assert!(
                cut < whole,
                "{kind} at {option}: {cut} is not less than {whole}"
            );
            assert!(
                cut > 0.9 * whole,
                "{kind} at {option}: the cut keeps {cut} of {whole}"
            );
        }
    }
}

#[test]
fn a_horizontal_cut_is_refused_on_a_level_beam() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["beam", "EndCut", "Horizontal", "0,0,0", "6000,0,0"],
    );
    assert!(members(&doc, BEAM_TYPE).is_empty());
}

#[test]
fn auto_leaves_the_ends_without_a_cut_of_their_own() {
    let mut doc = Document::default();
    run(&mut doc, &["beam", "0,0", "6000,0"]);
    let beam = members(&doc, BEAM_TYPE).remove(0);
    assert!(!beam.values.contains_key("start_cut"));
    assert!(!beam.values.contains_key("end_cut"));
}
