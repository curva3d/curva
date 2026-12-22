use crate::commands::run;
use curva_document::Document;
use curva_document::opo::OpoObject;
use curva_kernel::Curve;

/// A document with one wall along x, 5000 long.
fn with_wall() -> Document {
    let mut doc = Document::default();
    run(&mut doc, &["wall", "0,0", "5000,0", ""]);
    doc
}

fn last(doc: &Document) -> OpoObject {
    let id = doc.state().objects.last().expect("an object").id;
    doc.opo_object(id).expect("an OPO object").clone()
}

fn count_of(doc: &Document, opo_type: &str) -> usize {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .filter(|o| o.opo_type == opo_type)
        .count()
}

#[test]
fn a_click_by_a_wall_puts_an_opening_in_it() {
    let mut doc = with_wall();
    let processor = run(&mut doc, &["opening", "2000,300"]);
    assert!(!processor.is_running());
    let opening = last(&doc);
    assert_eq!(opening.opo_type, "opening-niche");
    assert!(opening.values.is_empty(), "the type's own size");
    assert!(opening.built.is_some());
    assert_eq!(opening.host.expect("in a wall").distance, 2000.0);
}

#[test]
fn the_opening_keeps_its_size_and_sill_and_stays_whole_in_the_wall() {
    let mut doc = with_wall();
    run(
        &mut doc,
        &[
            "opening", "width", "1800", "height", "2000", "sill", "100", "4900,300",
        ],
    );
    let opening = last(&doc);
    assert_eq!(opening.values["width"], 1.8);
    assert_eq!(opening.values["height"], 2.0);
    assert_eq!(opening.values["sill_height"], 0.1);
    assert_eq!(opening.host.expect("in a wall").distance, 4050.0);
}

#[test]
fn vertical_top_takes_the_sill_as_the_height_of_the_top() {
    let mut doc = with_wall();
    run(
        &mut doc,
        &["opening", "vertical", "top", "sill", "2250", "2000,300"],
    );
    let opening = last(&doc);
    // The type's 1350 high, its top at 2250: its bottom is the type's own 900.
    assert!(
        !opening.values.contains_key("sill_height"),
        "{:?}",
        opening.values
    );
    run(
        &mut doc,
        &["opening", "vertical", "top", "sill", "2100", "3000,300"],
    );
    assert_eq!(last(&doc).values["sill_height"], 0.75);
}

#[test]
fn horizontal_holds_the_opening_by_its_left_or_right_edge() {
    let mut doc = with_wall();
    // Pointer on the left of the path: seen from there, the path runs to the viewer's left.
    run(&mut doc, &["opening", "horizontal", "left", "2000,300"]);
    assert_eq!(last(&doc).host.unwrap().distance, 1400.0);
    run(&mut doc, &["opening", "horizontal", "right", "2000,300"]);
    assert_eq!(last(&doc).host.unwrap().distance, 2600.0);
    run(&mut doc, &["opening", "horizontal", "center", "2000,300"]);
    assert_eq!(last(&doc).host.unwrap().distance, 2000.0);
}

#[test]
fn the_opening_preview_shows_it_cut_into_the_wall() {
    let mut doc = with_wall();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "opening");
    let shown = processor.preview(&doc, Some([2000.0, 300.0, 0.0]), "");
    assert!(!shown.is_empty());
    assert_eq!(
        doc.state().objects.len(),
        1,
        "the preview changed the model"
    );
}

#[test]
fn away_from_walls_no_opening_is_placed() {
    let mut doc = with_wall();
    run(&mut doc, &["opening", "2000,3000"]);
    assert_eq!(doc.state().objects.len(), 1);
}

#[test]
fn a_moved_opening_slides_along_its_wall() {
    let mut doc = with_wall();
    run(&mut doc, &["opening", "2000,300"]);
    let id = doc.state().objects.last().expect("the opening").id;
    doc.select(&[id]);
    run(&mut doc, &["move", "0,0", "500,700"]);
    assert_eq!(last(&doc).host.unwrap().distance, 2500.0);
}

/// A closed rectangle standing in the plane y = 0, from x0 to x1 and z0 to z1.
fn standing_rectangle(doc: &mut Document, x: (f64, f64), z: (f64, f64)) -> u64 {
    doc.add(
        Curve::polyline(
            vec![
                [x.0, 0.0, z.0],
                [x.1, 0.0, z.0],
                [x.1, 0.0, z.1],
                [x.0, 0.0, z.1],
            ],
            true,
        )
        .expect("a polyline"),
    )
}

fn from_curves(doc: &mut Document, command: &str, curves: &[u64], delete: bool) {
    let mut processor = crate::Processor::default();
    processor.submit(doc, command);
    if delete {
        processor.submit(doc, "DeleteInput");
    }
    doc.select(curves);
    processor.submit(doc, "");
}

#[test]
fn closed_curves_in_a_wall_become_openings_of_their_size() {
    let mut doc = with_wall();
    let curve = standing_rectangle(&mut doc, (1000.0, 2500.0), (200.0, 2200.0));
    from_curves(&mut doc, "openingfromcurves", &[curve], false);
    assert_eq!(count_of(&doc, "opening-niche"), 1);
    let opening = last(&doc);
    assert!((opening.values["width"].as_f64().unwrap() - 1.5).abs() < 1e-9);
    assert!((opening.values["height"].as_f64().unwrap() - 2.0).abs() < 1e-9);
    assert!((opening.values["sill_height"].as_f64().unwrap() - 0.2).abs() < 1e-9);
    assert_eq!(opening.host.unwrap().distance, 1750.0);
    assert!(opening.built.is_some());
    assert!(doc.state().objects.iter().any(|o| o.id == curve), "kept");
}

#[test]
fn doors_and_windows_come_from_curves_too_and_the_curves_can_go() {
    let mut doc = with_wall();
    let door = standing_rectangle(&mut doc, (500.0, 1400.0), (0.0, 2100.0));
    let window = standing_rectangle(&mut doc, (3000.0, 4000.0), (900.0, 2100.0));
    from_curves(&mut doc, "doorfromcurves", &[door], true);
    from_curves(&mut doc, "windowfromcurves", &[window], true);
    assert_eq!(count_of(&doc, "door-single-swing"), 1);
    assert_eq!(count_of(&doc, "window-casement"), 1);
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    assert!(!ids.contains(&door) && !ids.contains(&window));
    let window = last(&doc);
    assert!((window.values["width"].as_f64().unwrap() - 1.0).abs() < 1e-9);
    assert!((window.values["sill_height"].as_f64().unwrap() - 0.9).abs() < 1e-9);
    assert!(window.built.is_some());
}

#[test]
fn curves_away_from_walls_or_open_make_nothing() {
    let mut doc = with_wall();
    let open = doc.add(Curve::line([0.0, 0.0, 0.0], [0.0, 0.0, 2000.0]).expect("a line"));
    run(&mut doc, &["openingfromcurves", ""]);
    from_curves(&mut doc, "openingfromcurves", &[open], false);
    assert_eq!(count_of(&doc, "opening-niche"), 0);
}

/// Runs `OpeningArray` on `ids` with the options given, then Enter.
fn array(doc: &mut Document, ids: &[u64], options: &[(&str, &str)]) {
    let mut processor = crate::Processor::default();
    processor.submit(doc, "openingarray");
    for (option, value) in options {
        processor.submit(doc, option);
        processor.submit(doc, value);
    }
    doc.select(ids);
    processor.submit(doc, "");
}

#[test]
fn an_array_copies_a_window_along_the_wall_and_up_it() {
    let mut doc = with_wall();
    run(&mut doc, &["window", "1000,300"]);
    let source = doc.state().objects.last().expect("the window").id;
    array(
        &mut doc,
        &[source],
        &[
            ("CountAlongPath", "3"),
            ("SpacingAlongPath", "1500"),
            ("CountAlongElevation", "2"),
            ("SpacingAlongElevation", "1600"),
        ],
    );
    // Three along and two up, the first being the window itself.
    assert_eq!(count_of(&doc, "window-casement"), 6);
    let mut places: Vec<(f64, f64)> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .filter(|o| o.opo_type == "window-casement")
        .map(|o| {
            let sill = o.values.get("sill_height").and_then(|v| v.as_f64());
            (o.host.unwrap().distance, sill.unwrap_or(0.9))
        })
        .collect();
    places.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let want = [
        (1000.0, 0.9),
        (1000.0, 2.5),
        (2500.0, 0.9),
        (2500.0, 2.5),
        (4000.0, 0.9),
        (4000.0, 2.5),
    ];
    for (got, want) in places.iter().zip(want) {
        assert!(
            (got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-9,
            "{places:?}"
        );
    }
    assert!(last(&doc).built.is_some());
}

#[test]
fn an_array_leaves_out_copies_that_would_not_fit_and_keeps_doors_on_the_floor() {
    let mut doc = with_wall();
    run(&mut doc, &["door", "3000,300"]);
    let source = doc.state().objects.last().expect("the door").id;
    array(
        &mut doc,
        &[source],
        &[
            ("CountAlongPath", "4"),
            ("SpacingAlongPath", "1000"),
            ("CountAlongElevation", "3"),
        ],
    );
    // 3000, 4000 fit; 5000 and 6000 are past the end. No row above the floor for doors.
    assert_eq!(count_of(&doc, "door-single-swing"), 2);
}

#[test]
fn an_array_of_openings_from_two_walls_is_refused() {
    let mut doc = with_wall();
    run(&mut doc, &["wall", "0,5000", "5000,5000", ""]);
    run(&mut doc, &["opening", "1000,300"]);
    let first = doc.state().objects.last().expect("an opening").id;
    run(&mut doc, &["opening", "1000,4700"]);
    let second = doc.state().objects.last().expect("an opening").id;
    let before = doc.state().objects.len();
    array(&mut doc, &[first, second], &[("CountAlongPath", "2")]);
    assert_eq!(doc.state().objects.len(), before);
}

#[test]
fn alignment_sets_the_window_frame_flush_with_a_face_of_the_wall() {
    let mut doc = with_wall();
    run(&mut doc, &["window", "alignment", "exterior", "2000,300"]);
    // The default wall is 230 thick and the frame 80 deep: 75 each way.
    assert_eq!(last(&doc).values["reveal_offset"], 0.075);
    run(&mut doc, &["window", "alignment", "interior", "3000,300"]);
    assert_eq!(last(&doc).values["reveal_offset"], -0.075);
    run(
        &mut doc,
        &["window", "alignment", "center", "offset", "20", "4000,300"],
    );
    assert_eq!(last(&doc).values["reveal_offset"], 0.02);
    // Options are remembered between runs, as in Rhino: the last alignment and offset still hold.
    run(&mut doc, &["window", "1000,300"]);
    assert_eq!(last(&doc).values["reveal_offset"], 0.02);
    assert!(last(&doc).built.is_some());
    // An explicit offset of 0 at the centre resets the frame to the wall's middle.
    run(
        &mut doc,
        &["window", "alignment", "center", "offset", "0", "5000,300"],
    );
    assert!(!last(&doc).values.contains_key("reveal_offset"));
    assert!(last(&doc).built.is_some());
}

#[test]
fn a_window_can_slide_hang_from_the_top_or_tilt_in() {
    for (opens, first) in [
        ("sliding", "sliding_left"),
        ("awning", "top_hung"),
        ("hopper", "tilt"),
    ] {
        let mut doc = with_wall();
        run(&mut doc, &["window", "opens", opens, "2000,300"]);
        let window = last(&doc);
        assert_eq!(window.values["panel_1_operation"], first);
        assert!(window.built.is_some(), "{opens}");
    }
}

#[test]
fn a_door_keeps_its_cut_depth_and_is_held_by_its_edge() {
    let mut doc = with_wall();
    run(
        &mut doc,
        &["door", "cutdepth", "115", "horizontal", "left", "2000,300"],
    );
    let door = last(&doc);
    assert_eq!(door.values["cut_depth"], 0.115);
    // 900 wide, pointer on the left of the path: its middle is 450 along the path.
    assert_eq!(door.host.unwrap().distance, 1550.0);
    assert!(door.built.is_some());
}

#[test]
fn a_window_held_by_its_top_has_its_sill_below_the_given_height() {
    let mut doc = with_wall();
    run(
        &mut doc,
        &["window", "vertical", "top", "sill", "2100", "2000,300"],
    );
    assert_eq!(last(&doc).values["sill_height"], 0.75);
}

#[test]
fn a_cut_depth_is_kept_and_auto_leaves_it_out() {
    let mut doc = with_wall();
    run(&mut doc, &["opening", "cutdepth", "100", "2000,300"]);
    assert!(last(&doc).values.contains_key("cut_depth"));

    let mut auto = with_wall();
    run(&mut auto, &["opening", "2000,300"]);
    assert!(!last(&auto).values.contains_key("cut_depth"));
}

#[test]
fn alignment_and_offset_move_the_opening_across_the_wall() {
    let mut doc = with_wall();
    run(&mut doc, &["opening", "alignment", "interior", "2000,300"]);
    let interior = last(&doc);
    assert!(
        interior.values.contains_key("reveal_offset"),
        "{:?}",
        interior.values
    );
    assert!(interior.values["reveal_offset"].as_f64().expect("a number") < 0.0);
}
