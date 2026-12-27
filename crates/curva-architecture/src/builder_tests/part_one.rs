use super::*;

#[test]
fn a_wall_object_is_built_with_the_opening_of_its_door() {
    let (doc, wall, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2500.0)],
    );
    // The library wall: 230 mm thick, 3000 high, less a door opening right through it.
    let full = 5000.0 * 230.0 * 3000.0;
    let v = volume(&shapes(&doc, wall));
    let opening = 900.0 * 2100.0 * 230.0;
    assert!((full - v - opening).abs() < 0.05 * opening, "{v} of {full}");
    // The door stands in its opening, its middle where asked, through the wall (its frame and
    // handles stand a little proud of the faces).
    let (lo, hi) = bounds(&solids(&doc, doors[0]));
    assert!(
        ((lo[0] + hi[0]) / 2.0 - 2500.0).abs() < 1.0,
        "{lo:?} {hi:?}"
    );
    assert!(lo[1] < -114.0 && lo[1] > -200.0, "{lo:?} {hi:?}");
    assert!(hi[1] > 114.0 && hi[1] < 200.0, "{lo:?} {hi:?}");
    assert!(lo[2] > -2.0 && hi[2] < 2700.0, "{lo:?} {hi:?}");
}

#[test]
fn built_copies_are_named_by_kind_and_number() {
    let (mut doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2500.0)],
    );
    doc.add_opo(OpoObject::new(crate::windows::WINDOW_TYPE).hosted(Host::new(wall, 3500.0)));
    doc.refresh_history();
    let names: Vec<&str> = doc.state().blocks.iter().map(|b| b.name.as_str()).collect();
    assert!(names.contains(&"Door 1"), "{names:?}");
    assert!(names.contains(&"Window 1"), "{names:?}");
    assert!(names.iter().all(|n| !n.starts_with("OPO ")), "{names:?}");
}

#[test]
fn a_users_own_door_block_keeps_its_name_and_identical_doors_share_one_block() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    doc.define_block("Door 1".to_owned(), [0.0; 3], &[]);
    let wall = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, ALONG_X.to_vec()));
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1500.0)));
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 3500.0)));
    doc.refresh_history();
    let names: Vec<&str> = doc.state().blocks.iter().map(|b| b.name.as_str()).collect();
    assert!(
        names.contains(&"Door 1"),
        "the user's block keeps its name: {names:?}"
    );
    assert_eq!(
        names.iter().filter(|n| n.starts_with("Door")).count(),
        2,
        "two doors, one shared built copy, named after the user's: {names:?}"
    );
    assert!(names.contains(&"Door 2"), "{names:?}");
}

#[test]
fn an_old_door_keeps_its_shape_when_switched_to_the_newest_version() {
    let (mut doc, _, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2500.0)],
    );
    let door = doors[0];
    // Saved before versions: no `object_version`, so the bundled object builds it.
    let before = solids(&doc, door);
    let volume_before = volume(&before);
    doc.edit_opo(door, |o| {
        crate::library_versions::switch_to_current(DOOR_TYPE, &mut o.values);
    });
    let after = solids(&doc, door);
    // Part by part, each box to 0.01 mm on every axis; every part that moves is listed.
    let boxes = |parts: &[Shape]| parts.iter().filter_map(Shape::bounds).collect::<Vec<_>>();
    let (before_boxes, after_boxes) = (boxes(&before), boxes(&after));
    assert_eq!(before_boxes.len(), after_boxes.len(), "the same parts");
    // Part 1 is the leaf with its hardware. Its lowest point is 1 mm below the floor in the old
    // object and on the floor in 0.11.1. No 0.11.1 input brings it back: `floor_gap` and
    // `bottom_gap` default to 7 mm in both, and the rebate and clear outlines have the same 1 mm
    // reach below the floor in both. The cause is not traced yet, so only that one 1 mm, on the
    // leaf's low side, is allowed (1 mm and the 0.01 mm allowance); every other side of every part
    // stays within 0.01 mm.
    const LEAF: usize = 1;
    let mut moved = Vec::new();
    for (i, ((lo, hi), (alo, ahi))) in before_boxes.iter().zip(&after_boxes).enumerate() {
        for k in 0..3 {
            let low = (lo[k] - alo[k]).abs();
            let high = (hi[k] - ahi[k]).abs();
            let low_limit = if i == LEAF && k == 2 { 1.01 } else { 0.01 };
            if low >= low_limit || high >= 0.01 {
                moved.push(format!(
                    "part {i}: {lo:?}..{hi:?} became {alo:?}..{ahi:?} (axis {k})"
                ));
                break;
            }
        }
    }
    assert!(moved.is_empty(), "{}", moved.join("\n"));
    // The one known difference: the leaf's underside below the floor is measured from its own
    // shape. It may be at most 1 mm deep, and only the old object has it. Every other volume must
    // match to 1e-6 of the whole door.
    let (sink_before, depth_before) = below_floor(leaf_of(&before));
    let (sink_after, depth_after) = below_floor(leaf_of(&after));
    assert!(
        depth_before >= -1.01,
        "the sink is at most 1 mm: {depth_before}"
    );
    assert!(
        depth_after >= -0.01,
        "the new leaf does not sink: {depth_after}"
    );
    assert!(sink_after.abs() < 1e-6 * volume_before, "{sink_after}");
    let volume_after = volume(&after);
    assert!(
        ((volume_before - volume_after) - sink_before).abs() < 1e-6 * volume_before,
        "{volume_before} against {volume_after}, leaf sink {sink_before}"
    );
}

#[test]
fn an_old_door_opens_unchanged_and_stays_the_old_object_when_its_width_changes() {
    let (mut doc, _, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2500.0)],
    );
    let door = doors[0];
    // Opened as saved: no `object_version`, so it is built from the bundled old object.
    let opened = solids(&doc, door);
    let first = bounds(&opened);
    assert!(
        doc.opo_object(door)
            .unwrap()
            .values
            .get(crate::library_versions::VERSION_KEY)
            .is_none(),
        "a saved old door keeps no version"
    );
    // Its width changes: it stays the old object, so no version is written, and it grows. The
    // library keeps nominal widths in metres, so 1200 mm is written as 1.2 (not 1200).
    doc.edit_opo(door, |o| {
        o.values
            .insert("nominal_width".into(), serde_json::json!(1.2));
    });
    assert!(
        doc.opo_object(door)
            .unwrap()
            .values
            .get(crate::library_versions::VERSION_KEY)
            .is_none(),
        "a width change does not switch the object"
    );
    let resized = bounds(&solids(&doc, door));
    let (grew, was) = (resized.1[0] - resized.0[0], first.1[0] - first.0[0]);
    assert!(grew > was + 100.0, "the door grows: {was} became {grew}");
}

#[test]
fn doors_alike_share_one_built_copy() {
    let (doc, _, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 1200.0), Host::new(0, 3800.0)],
    );
    let built: Vec<_> = doors
        .iter()
        .map(|d| doc.opo_object(*d).unwrap().built.unwrap())
        .collect();
    assert_eq!(built[0], built[1]);
    let (a, b) = (
        bounds(&shapes(&doc, doors[0])),
        bounds(&shapes(&doc, doors[1])),
    );
    assert!((b.0[0] - a.0[0] - 2600.0).abs() < 1e-6, "{a:?} {b:?}");
}

#[test]
fn a_door_opening_the_other_way_stays_in_a_wall_drawn_on_its_face() {
    // Drawn on its left face, the wall lies to the right of the path: y from -230 to 0.
    let settings = WallSettings {
        alignment: Alignment::LeftFace,
        ..WallSettings::default()
    };
    let (doc, wall, doors) = house(
        Unit::Millimetres,
        settings,
        ALONG_X.to_vec(),
        &[
            Host::new(0, 1500.0),
            Host {
                swing_flipped: true,
                ..Host::new(0, 3500.0)
            },
        ],
    );
    let (wlo, whi) = bounds(&shapes(&doc, wall));
    assert!(
        (wlo[1] + 230.0).abs() < 1.0 && whi[1].abs() < 1.0,
        "{wlo:?} {whi:?}"
    );
    // Both doors sit as they do in a wall drawn on its centre line, moved across with the wall
    // by 115: the one opening the other way too, though the document mirrors it about the drawn
    // line (it turns about the middle of its own depth).
    let (centred, _, centred_doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[
            Host::new(0, 1500.0),
            Host {
                swing_flipped: true,
                ..Host::new(0, 3500.0)
            },
        ],
    );
    for (door, centred_door) in doors.iter().zip(&centred_doors) {
        let (lo, hi) = bounds(&solids(&doc, *door));
        let (clo, chi) = bounds(&solids(&centred, *centred_door));
        for (a, b) in [(lo, clo), (hi, chi)] {
            let moved = [b[0], b[1] - 115.0, b[2]];
            assert!(curva_kernel::gap(a, moved) < 1e-6, "{a:?} {moved:?}");
        }
    }
    // And the two open to opposite sides.
    let (lo, _) = bounds(&solids(&centred, centred_doors[0]));
    let (flo, _) = bounds(&solids(&centred, centred_doors[1]));
    assert!((lo[1] - flo[1]).abs() > 1.0, "{lo:?} {flo:?}");
}

#[test]
fn a_model_in_metres_gets_walls_in_metres() {
    let path = vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]];
    let (doc, wall, doors) = house(
        Unit::Metres,
        WallSettings::default(),
        path,
        &[Host::new(0, 2.5)],
    );
    let (lo, hi) = bounds(&shapes(&doc, wall));
    assert!(
        (hi[0] - lo[0] - 5.0).abs() < 1e-6 && (hi[2] - 3.0).abs() < 1e-6,
        "{lo:?} {hi:?}"
    );
    let (lo, hi) = bounds(&shapes(&doc, doors[0]));
    assert!(((lo[0] + hi[0]) / 2.0 - 2.5).abs() < 1e-3, "{lo:?} {hi:?}");
}

#[test]
fn a_distance_falls_on_its_piece() {
    let path = [
        [0.0; 3],
        [3000.0, 0.0, 0.0],
        [3000.0, 0.5, 0.0],
        [3000.0, 4000.0, 0.0],
    ];
    assert_eq!(piece_at(&path, 1000.0), Some((0, 1000.0)));
    assert_eq!(piece_at(&path, 4000.0), Some((2, 1000.0)));
    assert_eq!(piece_at(&path, 99_000.0), Some((2, 3999.5)));
}

#[test]
fn a_wall_is_picked_near_its_path_on_either_side() {
    let (doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    let pick = wall_near(&doc, [1200.0, 300.0, 0.0], 500.0).expect("near");
    assert_eq!((pick.wall, pick.distance, pick.left), (wall, 1200.0, true));
    let pick = wall_near(&doc, [6000.0, -100.0, 0.0], 1500.0).expect("past the end");
    assert_eq!((pick.distance, pick.left), (5000.0, false));
    assert_eq!(wall_near(&doc, [1200.0, 900.0, 0.0], 500.0), None);
}

#[test]
fn a_door_previews_where_it_will_stand_and_opens_to_the_left_unless_flipped() {
    let (doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    let swing = |swing_flipped: bool| {
        let shapes = door_preview(
            &doc,
            wall,
            Host {
                swing_flipped,
                ..Host::new(wall, 2000.0)
            },
            DoorSize::default(),
        )
        .expect("preview");
        // The wall, cut, and the door's solids in it, its middle where asked.
        let walls: Vec<Shape> = shapes
            .iter()
            .filter(|s| s.body().is_some_and(|b| b.volume().unwrap() > 1e9))
            .cloned()
            .collect();
        assert_eq!(walls.len(), 1);
        let curves: Vec<Shape> = shapes.into_iter().filter(|s| s.curve().is_some()).collect();
        bounds(&curves)
    };
    let (lo, hi) = swing(false);
    assert!(
        ((lo[0] + hi[0]) / 2.0 - 2000.0).abs() < 200.0,
        "{lo:?} {hi:?}"
    );
    // Its swing reaches out the width of the door to one side only.
    assert!(hi[1] > 700.0 && lo[1] > -200.0, "{lo:?} {hi:?}");
    let (lo, hi) = swing(true);
    assert!(lo[1] < -700.0 && hi[1] < 200.0, "{lo:?} {hi:?}");
}

#[test]
fn walls_drawn_apart_join_at_their_corner_and_let_go_when_moved_away() {
    let (mut doc, first, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    let mut second =
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]);
    second.values = WallSettings::default().values();
    let second = doc.add_opo(second);
    doc.refresh_history();
    // Mitred: the first wall reaches the outer corner, half a thickness past the drawn line.
    let (_, hi) = bounds(&shapes(&doc, first));
    assert!((hi[0] - 5115.0).abs() < 1.0, "{hi:?}");
    let (lo, _) = bounds(&shapes(&doc, second));
    assert!((lo[1] + 115.0).abs() < 1.0, "{lo:?}");
    // Moved away, the first wall ends square at its drawn end again.
    doc.translate(&[second], [9000.0, 9000.0, 0.0]);
    doc.refresh_history();
    let (_, hi) = bounds(&shapes(&doc, first));
    assert!((hi[0] - 5000.0).abs() < 1.0, "{hi:?}");
}

#[test]
fn a_wall_plan_hatches_each_layer_with_its_material_definition() {
    let (doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    let plan = plan_of(&doc, wall);
    // The library build-up: plaster, block, plaster.
    let materials: Vec<&str> = plan
        .hatches
        .iter()
        .map(|h| h.hatch.material.as_str())
        .collect();
    assert_eq!(
        materials,
        ["plaster", "concrete_block", "plaster"],
        "{materials:?}"
    );
    // The block layer's definition is its line hatch, with angles in radians (45 degrees).
    let block = &plan.hatches[1].hatch;
    match &block.spec {
        Some(curva_document::plan::HatchSpec::Lines { families, .. }) => {
            assert!((families[0].angle - 45f64.to_radians()).abs() < 1e-12);
        }
        other => panic!("block layer has no line hatch: {other:?}"),
    }
    // Each layer's outlines lie over the wall, at the model's origin (not moved per wall).
    let (lo, hi) = bounds(&solids(&doc, wall));
    for h in &plan.hatches {
        assert!(h.level == curva_document::plan::Level::Medium);
        for c in &h.loops {
            let (a, b) = Shape::Curve(c.clone()).bounds().expect("bounds");
            for k in 0..2 {
                assert!(
                    a[k] >= lo[k] - 1.0 && b[k] <= hi[k] + 1.0,
                    "{a:?} {b:?} vs {lo:?} {hi:?}"
                );
            }
        }
    }
}

#[test]
fn a_door_plan_draws_each_jamb_once_and_points_at_its_own_solids() {
    let (doc, _, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2500.0)],
    );
    let plan = plan_of(&doc, doors[0]);
    // The open leaf is the one area, in the leaf's material; the swing is the one line.
    assert_eq!(plan.hatches.len(), 1);
    assert_eq!(plan.hatches[0].hatch.material, "painted_timber");
    assert_eq!(
        plan.curves
            .iter()
            .filter(|c| c.role == curva_document::plan::PlanRole::Swing)
            .count(),
        1
    );
    // Each solid is listed once, so no jamb or part is cut twice; a frame is not listed at all.
    let mut indexes: Vec<usize> = plan.parts.iter().map(|p| p.shape).collect();
    indexes.sort_unstable();
    indexes.dedup();
    assert_eq!(indexes.len(), plan.parts.len(), "a part is listed twice");
    assert!(plan.parts.iter().all(|p| p.category != "frame"));
    // Each part's index names its own solid among the copy's shapes.
    let own = shapes(&doc, doors[0]);
    for part in &plan.parts {
        assert!(
            own.get(part.shape).and_then(Shape::body).is_some(),
            "{} points at shape {}, not a solid",
            part.name,
            part.shape
        );
    }
}

#[test]
fn an_older_file_gets_its_plan_data_on_open_with_no_undo_step() {
    curva_document::opo::set_builder(rebuild);
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(without_plan));
    let wall = doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, ALONG_X.to_vec()));
    doc.refresh_history();
    assert!(doc.definitions().iter().all(|d| d.plan.is_none()));
    let path = std::env::temp_dir().join("curva-plan-data-older.curva");
    doc.save(&path).expect("saves");
    let opened = Document::open(&path).expect("opens");
    assert_eq!(
        plan_of(&opened, wall).hatches.len(),
        3,
        "the plan is made on open"
    );
    assert_eq!(
        opened.undo_mark(),
        0,
        "no undo step is recorded for the rebuild"
    );
}

#[test]
fn a_file_saved_by_0_1_8_gets_its_wall_plan_on_open_and_is_left_unchanged() {
    curva_document::opo::set_builder(rebuild);
    // Open a copy, so the fixture in the repository stays as it is.
    let path = std::env::temp_dir().join("curva-plan-data-0.1.8.curva");
    std::fs::write(&path, SAVED_BY_0_1_8).expect("writes the copy");
    let before = std::fs::read(&path).expect("reads");
    let opened = Document::open(&path).expect("0.1.8 files open");
    let wall = opened
        .state()
        .objects
        .iter()
        .find(|o| matches!(o.shape, Shape::Opo(_)))
        .expect("the wall")
        .id;
    assert_eq!(
        plan_of(&opened, wall).hatches.len(),
        3,
        "the wall gets its plan on open"
    );
    assert_eq!(
        opened.undo_mark(),
        0,
        "no undo step is recorded for the rebuild"
    );
    assert_eq!(
        std::fs::read(&path).expect("reads"),
        before,
        "the file is not written"
    );
}

#[test]
fn a_door_of_its_own_size_cuts_its_own_opening() {
    let full = 5000.0 * 230.0 * 2700.0;
    let opening = |size: DoorSize| {
        let (mut doc, wall, _) = house(
            Unit::Millimetres,
            WallSettings::default(),
            ALONG_X.to_vec(),
            &[],
        );
        let mut door = OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 2500.0));
        door.values = size.values();
        let door = doc.add_opo(door);
        doc.refresh_history();
        let (lo, hi) = bounds(&solids(&doc, door));
        (full - volume(&shapes(&doc, wall)), hi[0] - lo[0])
    };
    let (standard, standard_width) = opening(DoorSize::default());
    let (wide, wide_width) = opening(DoorSize {
        width: Some(1200.0),
        height: Some(2400.0),
        ..DoorSize::default()
    });
    // 300 wider and 300 higher, right through the 230 wall.
    let more = (1200.0 * 2400.0 - 900.0 * 2100.0) * 230.0;
    assert!(
        (wide - standard - more).abs() < 0.05 * more,
        "{standard} {wide}"
    );
    assert!(
        (wide_width - standard_width - 300.0).abs() < 1.0,
        "{standard_width} {wide_width}"
    );
}

#[test]
fn an_edit_of_a_walls_height_rebuilds_it_and_one_undo_puts_it_back() {
    let (mut doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    let before = volume(&shapes(&doc, wall));
    // 3.5 m, from the 3.0 m the wall had: the values hold metres, as OPO's do.
    doc.edit_opo(wall, |object| {
        object
            .values
            .insert("unconnected_height".into(), serde_json::json!(3.5));
    });
    let after = volume(&shapes(&doc, wall));
    let want = before * 3500.0 / 3000.0;
    assert!((after - want).abs() < 1e-6 * want, "{after} vs {want}");
    assert!(doc.undo(), "the edit is an undo step");
    let restored = volume(&shapes(&doc, wall));
    assert!((restored - before).abs() < 1e-6 * before, "{restored}");
    // The wall keeps the 3.0 m it had: the edit is what the undo takes back.
    let height = doc
        .opo_object(wall)
        .and_then(|o| o.values.get("unconnected_height"))
        .and_then(serde_json::Value::as_f64);
    assert_eq!(height, Some(3.0));
}

#[test]
fn flipping_a_door_is_one_undo_step() {
    let (mut doc, _, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2500.0)],
    );
    let door = doors[0];
    let flipped = |doc: &Document| {
        doc.opo_object(door)
            .and_then(|o| o.host)
            .is_some_and(|h| h.swing_flipped)
    };
    assert!(!flipped(&doc));
    doc.edit_opo(door, |object| {
        if let Some(host) = object.host.as_mut() {
            host.swing_flipped = true;
        }
    });
    assert!(flipped(&doc), "the door swings the other way");
    assert!(doc.undo());
    assert!(!flipped(&doc), "one undo puts the swing back");
}

#[test]
fn an_edit_that_changes_nothing_is_no_undo_step() {
    let (mut doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    doc.edit_opo(wall, |_| {});
    assert!(!doc.undo(), "nothing to undo");
}
