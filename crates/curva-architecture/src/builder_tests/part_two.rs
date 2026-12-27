use super::*;

#[test]
fn a_layers_thickness_changes_the_wall_in_3d() {
    let (mut doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    let before = volume(&shapes(&doc, wall));
    let mut layers = wall_default("layers");
    let thicknesses = |layers: &serde_json::Value| -> Vec<f64> {
        layers
            .as_array()
            .expect("layers")
            .iter()
            .map(|l| l["thickness"].as_f64().expect("a thickness"))
            .collect()
    };
    let default_total: f64 = thicknesses(&layers).iter().sum();
    let first = thicknesses(&layers)[0];
    layers.as_array_mut().expect("layers")[0]["thickness"] = serde_json::json!(first * 2.0);
    doc.edit_opo(wall, |object| {
        object.values.insert("layers".into(), layers.clone());
    });
    let after = volume(&shapes(&doc, wall));
    // The wall is as thick as its layers now: the first one doubled, so the thickness grows by it.
    let want = before * (default_total + first) / default_total;
    assert!((after - want).abs() < 1e-6 * want, "{after} vs {want}");
}

#[test]
fn the_alignment_moves_the_wall_across_the_drawn_line() {
    let (mut doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    let (centre_lo, centre_hi) = wall_extent(&doc, wall);
    doc.edit_opo(wall, |object| {
        object
            .values
            .insert("location_line".into(), serde_json::json!("finish_left"));
    });
    let (lo, hi) = wall_extent(&doc, wall);
    // Same thickness, but it no longer straddles the line.
    assert!(((hi[1] - lo[1]) - (centre_hi[1] - centre_lo[1])).abs() < 1e-6);
    assert!(
        (lo[1] - centre_lo[1]).abs() > 1.0,
        "{lo:?} vs {centre_lo:?}"
    );
}

#[test]
fn a_base_offset_lifts_the_wall() {
    let (mut doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    let (base, _) = wall_extent(&doc, wall);
    doc.edit_opo(wall, |object| {
        object
            .values
            .insert("base_offset".into(), serde_json::json!(0.5));
    });
    let (lifted, _) = wall_extent(&doc, wall);
    assert!(
        (lifted[2] - base[2] - 500.0).abs() < 1e-6,
        "{lifted:?} vs {base:?}"
    );
}

#[test]
fn a_top_offset_raises_the_wall() {
    let (mut doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[],
    );
    // A top offset is for a wall topped by its storey, not by its own height.
    doc.edit_opo(wall, |object| {
        object
            .values
            .insert("top_mode".into(), serde_json::json!("storey"));
    });
    let (_, top) = wall_extent(&doc, wall);
    doc.edit_opo(wall, |object| {
        object
            .values
            .insert("top_offset".into(), serde_json::json!(0.5));
    });
    let (_, raised) = wall_extent(&doc, wall);
    assert!(
        (raised[2] - top[2] - 500.0).abs() < 1e-6,
        "{raised:?} vs {top:?}"
    );
}

#[test]
fn a_door_1000_wide_has_its_opening_jambs_leaf_and_swing_in_the_plan_at_1000() {
    let door_of = |width: Option<f64>| {
        let (mut doc, wall, _) = house(
            Unit::Millimetres,
            WallSettings::default(),
            ALONG_X.to_vec(),
            &[],
        );
        let mut door = OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 2500.0));
        door.values = DoorSize {
            width,
            height: None,
            ..DoorSize::default()
        }
        .values();
        let door = doc.add_opo(door);
        doc.refresh_history();
        (doc, wall, door)
    };
    let (std_doc, std_wall, std_door) = door_of(None);
    let (wide_doc, wide_wall, wide_door) = door_of(Some(1000.0));

    // The opening: 100 mm wider than the standard 900, through the 230 wall, 2100 high.
    let cut = |doc: &Document, wall: u64| 5000.0 * 230.0 * 2700.0 - volume(&shapes(doc, wall));
    let more = cut(&wide_doc, wide_wall) - cut(&std_doc, std_wall);
    assert!(
        (more - 100.0 * 2100.0 * 230.0).abs() < 0.05 * 100.0 * 2100.0 * 230.0,
        "{more}"
    );

    // The plan's parts: each trim solid is 100 mm longer across the door's width.
    let (std_plan, wide_plan) = (plan_of(&std_doc, std_door), plan_of(&wide_doc, wide_door));
    let std_shapes = shapes(&std_doc, std_door);
    let wide_shapes = shapes(&wide_doc, wide_door);
    assert_eq!(std_plan.parts.len(), wide_plan.parts.len());
    let trims: Vec<(usize, usize)> = std_plan
        .parts
        .iter()
        .zip(&wide_plan.parts)
        .filter(|(s, _)| s.name == "Stop" || s.name == "Casing")
        .map(|(s, w)| (s.shape, w.shape))
        .collect();
    assert!(!trims.is_empty());
    for (s, w) in trims {
        let grow = extent(&wide_shapes[w..=w])[0] - extent(&std_shapes[s..=s])[0];
        assert!((grow - 100.0).abs() < 1.0, "a trim grew {grow}");
    }

    // The open leaf in the plan: its loops are 100 mm longer.
    let leaf_extent = |plan: &curva_document::plan::PlanData| {
        let curves: Vec<Shape> = plan.hatches[0]
            .loops
            .iter()
            .map(|c| Shape::Curve(c.clone()))
            .collect();
        let e = extent(&curves);
        e[0].max(e[1])
    };
    let leaf_grow = leaf_extent(&wide_plan) - leaf_extent(&std_plan);
    assert!((leaf_grow - 100.0).abs() < 1.0, "the leaf grew {leaf_grow}");

    // The swing: its arc reaches 100 mm further, the leaf's width.
    let swing_extent = |plan: &curva_document::plan::PlanData| {
        let curves: Vec<Shape> = plan
            .curves
            .iter()
            .filter(|c| c.role == curva_document::plan::PlanRole::Swing)
            .map(|c| Shape::Curve(c.curve.clone()))
            .collect();
        let e = extent(&curves);
        e[0].max(e[1])
    };
    let swing_grow = swing_extent(&wide_plan) - swing_extent(&std_plan);
    assert!(
        (swing_grow - 100.0).abs() < 1.0,
        "the swing grew {swing_grow}"
    );
}

#[test]
fn one_core_and_all_cores_build_the_same_house() {
    // Two walls and two doors, built on one thread and on two. The walls are
    // independent, so the solids, their order, their volumes and their hatches must match.
    let corners: [curva_kernel::Point; 4] = [
        [0.0, 0.0, 0.0],
        [8000.0, 0.0, 0.0],
        [8000.0, 6000.0, 0.0],
        [0.0, 6000.0, 0.0],
    ];
    let runs: Vec<crate::walls::Run> = (0..2)
        .map(|i| {
            (
                vec![corners[i], corners[(i + 1) % 4]],
                crate::walls::WallSettings::default(),
                serde_json::Map::new(),
            )
        })
        .collect();
    let door = |wall, at| crate::doors::DoorPlacement {
        wall,
        at,
        hinge_flipped: false,
        swing_flipped: false,
        size: DoorSize::default(),
    };
    let doors = [door(0, 1500.0), door(1, 3000.0)];
    let one = crate::walls::build_runs_on(&runs, &doors, crate::walls::Detail::Medium, 1)
        .expect("builds on one core");
    let all = crate::walls::build_runs_on(&runs, &doors, crate::walls::Detail::Medium, 2)
        .expect("builds on four cores");
    assert_eq!(one.solids.len(), 2, "one solid per wall");
    assert_eq!(one.solids.len(), all.solids.len(), "solids");
    assert_eq!(one.doors.len(), all.doors.len(), "door bodies");
    assert_eq!(one.symbols.len(), all.symbols.len(), "plan symbols");
    // The report counts work, and identical pieces are reused within one thread's chunk, so its
    // extrusion and reuse counts depend on the thread count. What was built must not: no cut
    // failed on either, and the booleans are the same.
    assert_eq!(one.report.failed, all.report.failed, "cuts that failed");
    assert!(
        one.report.failed.is_empty(),
        "no cut failed: {:?}",
        one.report.failed
    );
    assert_eq!(one.report.booleans, all.report.booleans, "booleans");
    for (a, b) in one
        .solids
        .iter()
        .zip(&all.solids)
        .chain(one.doors.iter().zip(&all.doors))
    {
        let (va, vb) = (a.volume().expect("a volume"), b.volume().expect("a volume"));
        assert!(
            (va - vb).abs() <= 1e-9 * va.abs().max(1.0),
            "volume {va} and {vb}"
        );
        assert_eq!(
            a.bounds().expect("bounds"),
            b.bounds().expect("bounds"),
            "bounds"
        );
    }
    assert_eq!(one.hatches.len(), all.hatches.len(), "hatches");
    for (a, b) in one.hatches.iter().zip(&all.hatches) {
        assert_eq!(
            (a.layer, &a.material, a.loops.len()),
            (b.layer, &b.material, b.loops.len())
        );
    }
    // Solids built on the walls' threads, each on an engine of its own, work on this thread
    // afterwards: a boolean with a door's solid, and meshing.
    let cut = all.solids[0]
        .combined(&all.doors[0], curva_kernel::Combine::Difference)
        .expect("a boolean on a solid built on another thread");
    assert!(cut.is_some(), "the wall with its door cut away");
    let mesh = all.solids[1]
        .mesh()
        .expect("meshes a solid built on another thread");
    assert!(!mesh.triangles.is_empty(), "the mesh has triangles");
    // A document whose walls and doors were built on the threads saves and reopens with the same
    // solids: the same volume and bounds for its wall, as a user sees them.
    let (mut doc, wall, _) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2500.0)],
    );
    let before = shapes(&doc, wall);
    let folder = std::env::temp_dir().join(format!("curva-threads-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let path = folder.join("house.curva");
    doc.save(&path).expect("saves");
    let reopened = Document::open(&path).expect("reopens");
    let after = shapes(&reopened, wall);
    std::fs::remove_dir_all(&folder).expect("removes the folder");
    let (va, vb) = (volume(&before), volume(&after));
    assert!(
        (va - vb).abs() <= 1e-9 * va.abs().max(1.0),
        "volume {va} and {vb}"
    );
    assert_eq!(bounds(&before), bounds(&after), "bounds after reopening");
}

#[test]
fn a_wall_that_cannot_be_rebuilt_is_said_once_until_it_builds_again() {
    use curva_document::log_file;
    let broken = WallSettings {
        height: 0.0,
        ..WallSettings::default()
    };
    let (mut doc, wall, _) = house(Unit::Millimetres, broken, ALONG_X.to_vec(), &[]);
    let said = || log_file::take_said();
    let once = vec![(NOT_REBUILT, Vec::new())];
    assert_eq!(said(), once, "the first failure is said");
    for _ in 0..5 {
        doc.refresh_history();
    }
    assert!(
        said().is_empty(),
        "later refreshes of the same failure say nothing"
    );

    doc.edit_opo(wall, |o| o.values = WallSettings::default().values());
    doc.refresh_history();
    assert!(said().is_empty(), "a wall that builds says nothing");

    doc.edit_opo(wall, |o| o.values = broken.values());
    doc.refresh_history();
    assert_eq!(said(), once, "a new failure, after it built, is said again");
}

#[test]
fn a_second_wall_that_cannot_be_rebuilt_is_said_while_the_first_still_fails() {
    use curva_document::log_file;
    let broken = WallSettings {
        height: 0.0,
        ..WallSettings::default()
    };
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let mut first = OpoObject::new(WALL_TYPE).with_input(PATH, ALONG_X.to_vec());
    first.values = broken.values();
    doc.add_opo(first);
    let mut second = OpoObject::new(WALL_TYPE)
        .with_input(PATH, vec![[0.0, 10000.0, 0.0], [5000.0, 10000.0, 0.0]]);
    second.values = WallSettings::default().values();
    let second = doc.add_opo(second);
    doc.refresh_history();
    let once = vec![(NOT_REBUILT, Vec::new())];
    assert_eq!(log_file::take_said(), once, "the first wall is said");
    doc.edit_opo(second, |o| o.values = broken.values());
    doc.refresh_history();
    assert_eq!(log_file::take_said(), once, "the second wall is said too");
}

#[test]
fn a_failure_is_said_again_after_the_failing_wall_is_deleted() {
    use curva_document::log_file;
    let broken = WallSettings {
        height: 0.0,
        ..WallSettings::default()
    };
    let (mut doc, wall, _) = house(Unit::Millimetres, broken, ALONG_X.to_vec(), &[]);
    let once = vec![(NOT_REBUILT, Vec::new())];
    assert_eq!(log_file::take_said(), once, "the failure is said");
    doc.remove(&[wall]);
    doc.refresh_history();
    assert!(
        log_file::take_said().is_empty(),
        "deleting the wall says nothing"
    );
    let mut next = OpoObject::new(WALL_TYPE)
        .with_input(PATH, vec![[0.0, 10000.0, 0.0], [5000.0, 10000.0, 0.0]]);
    next.values = broken.values();
    doc.add_opo(next);
    doc.refresh_history();
    assert_eq!(
        log_file::take_said(),
        once,
        "a new failure is said after the deletion"
    );
}

#[test]
fn only_a_new_failing_group_is_logged() {
    let failed = vec![(vec![7], "height 0 mm".to_string())];
    assert_eq!(new_failures_log(&[7], &failed), None);
    let both = vec![
        (vec![7], "height 0 mm".to_string()),
        (vec![9], "height -1 mm".to_string()),
    ];
    let line = new_failures_log(&[7], &both).expect("9 is new");
    assert!(
        line.contains("[9]") && line.contains("height -1 mm"),
        "{line}"
    );
    assert!(!line.contains("height 0 mm"), "{line}");
}

#[test]
fn a_wall_with_a_door_has_its_hand_computed_volume_at_5_m_and_50_m() {
    for length in [5000.0, 50000.0] {
        let path = vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]];
        let (doc, wall, _) = house(
            Unit::Millimetres,
            WallSettings::default(),
            path,
            &[Host::new(0, 2500.0)],
        );
        let expected = hand_volume_with_door(length);
        let built = volume(&shapes(&doc, wall));
        assert!(
            (built - expected).abs() <= 1e-9 * expected,
            "{length} mm wall: built {built}, expected {expected}"
        );
    }
}

#[test]
fn a_base_offset_moves_the_door_and_its_opening_with_the_wall() {
    let (mut doc, wall, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2000.0)],
    );
    let door = doors[0];
    let volume_before = volume(&shapes(&doc, wall));
    let (wall_base, _) = wall_extent(&doc, wall);
    let (door_base, _) = wall_extent(&doc, door);
    for lift in [0.5, -0.3] {
        doc.edit_opo(wall, |object| {
            object
                .values
                .insert("base_offset".into(), serde_json::json!(lift));
        });
        let (wall_now, _) = wall_extent(&doc, wall);
        let (door_now, _) = wall_extent(&doc, door);
        let moved = lift * 1000.0;
        assert!(
            (wall_now[2] - wall_base[2] - moved).abs() < 0.01,
            "wall {wall_now:?}"
        );
        assert!(
            (door_now[2] - door_base[2] - moved).abs() < 0.01,
            "door base {} did not move by {moved} with the wall (base {})",
            door_now[2],
            door_base[2]
        );
        // The opening is cut where the door is, so the wall's volume does not change.
        let volume_now = volume(&shapes(&doc, wall));
        assert!(
            (volume_now - volume_before).abs() < 1e3,
            "volume {volume_now} with base {lift} m, {volume_before} without"
        );
    }
}

#[test]
fn undo_takes_back_a_base_offset_and_the_door_with_it() {
    let (mut doc, wall, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2000.0)],
    );
    let door = doors[0];
    let (door_before, _) = wall_extent(&doc, door);
    doc.edit_opo(wall, |object| {
        object
            .values
            .insert("base_offset".into(), serde_json::json!(-0.3));
    });
    let (door_lowered, _) = wall_extent(&doc, door);
    assert!((door_lowered[2] - door_before[2] + 300.0).abs() < 0.01);
    assert!(doc.undo(), "the edit is one undo step");
    let (door_after, _) = wall_extent(&doc, door);
    assert!(
        (door_after[2] - door_before[2]).abs() < 0.01,
        "{door_after:?} vs {door_before:?}"
    );
}

#[test]
fn a_base_offset_is_each_walls_own() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let mk = |doc: &mut Document, path: Vec<Point>, lift: Option<f64>| {
        let mut w = OpoObject::new(WALL_TYPE).with_input(PATH, path);
        w.values = WallSettings::default().values();
        if let Some(l) = lift {
            w.values.insert("base_offset".into(), serde_json::json!(l));
        }
        doc.add_opo(w)
    };
    let raised = mk(
        &mut doc,
        vec![[0.0, -3000.0, 0.0], [4000.0, -3000.0, 0.0]],
        Some(0.5),
    );
    let ground = mk(
        &mut doc,
        vec![[0.0, -6000.0, 0.0], [4000.0, -6000.0, 0.0]],
        None,
    );
    doc.refresh_history();
    let (lo_raised, _) = bounds(&solids(&doc, raised));
    let (lo_ground, _) = bounds(&solids(&doc, ground));
    assert!(
        (lo_raised[2] - 500.0).abs() < 0.01,
        "raised {}",
        lo_raised[2]
    );
    assert!(lo_ground[2].abs() < 0.01, "ground {}", lo_ground[2]);
}

#[test]
fn a_raised_and_a_ground_wall_meet_at_a_corner_as_two_solids() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let mut raised =
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    raised.values = WallSettings::default().values();
    raised
        .values
        .insert("base_offset".into(), serde_json::json!(0.5));
    let raised = doc.add_opo(raised);
    let mut ground =
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[4000.0, 0.0, 0.0], [4000.0, 4000.0, 0.0]]);
    ground.values = WallSettings::default().values();
    let ground = doc.add_opo(ground);
    doc.refresh_history();
    let closed = |id| {
        solids(&doc, id)
            .iter()
            .filter_map(Shape::body)
            .all(|b| b.is_solid())
    };
    assert!(closed(raised) && closed(ground), "both closed solids");
    let (lo_r, hi_r) = bounds(&solids(&doc, raised));
    let (lo_g, hi_g) = bounds(&solids(&doc, ground));
    assert!(
        (lo_r[2] - 500.0).abs() < 0.01 && (hi_r[2] - 3500.0).abs() < 0.01,
        "raised {lo_r:?}..{hi_r:?}"
    );
    assert!(
        lo_g[2].abs() < 0.01 && (hi_g[2] - 3000.0).abs() < 0.01,
        "ground {lo_g:?}..{hi_g:?}"
    );
    // Each runs on to the other's outer face (4115 mm), less the mitre's half of the corner square
    // (230 × 230 / 2) over the 2500 mm the two share: 2 773 225 000 mm³, with no gap at the corner.
    let expect = 4115.0 * 230.0 * 3000.0 - 230.0 * 230.0 / 2.0 * 2500.0;
    assert!((volume(&solids(&doc, raised)) - expect).abs() < 5e5);
    assert!((volume(&solids(&doc, ground)) - expect).abs() < 5e5);
}

#[test]
fn a_raised_wall_keeps_its_doors_plan_symbol_where_the_opening_is() {
    let (mut doc, wall, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2000.0)],
    );
    let door = doors[0];
    let plan = |doc: &Document| {
        let s = shapes(doc, door);
        let (lo, hi) = bounds(&s);
        ([lo[0], lo[1]], [hi[0], hi[1]])
    };
    let before = plan(&doc);
    doc.edit_opo(wall, |o| {
        o.values
            .insert("base_offset".into(), serde_json::json!(0.5));
    });
    let after = plan(&doc);
    assert!(
        (before.0[0] - after.0[0]).abs() < 0.01
            && (before.0[1] - after.0[1]).abs() < 0.01
            && (before.1[0] - after.1[0]).abs() < 0.01
            && (before.1[1] - after.1[1]).abs() < 0.01,
        "{before:?} vs {after:?}"
    );
}

#[test]
fn a_window_in_a_millimetre_model_has_its_middle_at_the_host_distance() {
    let path = vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
    let middle = window_middle_along_wall(Unit::Millimetres, path, 2500.0);
    assert!((middle - 2500.0).abs() < 1.0, "{middle}");
}

#[test]
fn a_window_in_a_metre_model_has_its_middle_at_the_host_distance() {
    let path = vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]];
    let middle = window_middle_along_wall(Unit::Metres, path, 2.5);
    assert!((middle - 2.5).abs() < 1e-3, "{middle}");
}

#[test]
fn a_widened_door_moves_the_dimension_tied_to_its_edges() {
    // The door sits 2500 mm along a wall from 0 to 5000 mm, 0.9 m wide (900 mm, nominal width in
    // metres): its edges are 2500 - 450 = 2050 mm and 2500 + 450 = 2950 mm, on the centre line.
    let (mut doc, _, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2500.0)],
    );
    let door = doors[0];
    doc.edit_opo(door, |o| {
        o.values
            .insert("nominal_width".into(), serde_json::json!(0.9));
    });
    let edge = |doc: &curva_document::Document, right: bool| {
        let tie = curva_document::tie::Tie {
            object: door,
            part: None,
            place: curva_document::tie::Place::OpeningEdge { right },
            at: [0.0; 3],
            face: None,
        };
        doc.tie_point(&tie).expect("the door's edge")
    };
    let (left, right) = (edge(&doc, false), edge(&doc, true));
    assert!((left[0] - 2050.0).abs() < 1e-6, "{left:?}");
    assert!((right[0] - 2950.0).abs() < 1e-6, "{right:?}");
    // A dimension of the two edges, 900 mm, its line 500 mm above them, tied to the edges.
    let id = doc.add_annotation(curva_document::annotation::Annotation::Dimension(
        curva_document::annotation::Dimension {
            kind: curva_document::annotation::DimensionKind::Aligned,
            first: left,
            second: right,
            line: [left[0], 500.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
            text_offset: None,
        },
    ));
    let tie_to = |right: bool, at: Point| {
        Some(curva_document::tie::Tie {
            object: door,
            part: None,
            place: curva_document::tie::Place::OpeningEdge { right },
            at,
            face: None,
        })
    };
    doc.set_ties(id, vec![tie_to(false, left), tie_to(true, right)]);
    // Widened to 1.2 m: 600 mm either side of 2500 mm, so the edges go to 1900 mm and 3100 mm.
    doc.edit_opo(door, |o| {
        o.values
            .insert("nominal_width".into(), serde_json::json!(1.2));
    });
    let shape = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .map(|o| o.shape.clone())
        .expect("the dimension");
    let curva_document::Shape::Annotation(curva_document::annotation::Annotation::Dimension(d)) =
        shape
    else {
        panic!("not a dimension");
    };
    assert!((d.first[0] - 1900.0).abs() < 1e-6, "{:?}", d.first);
    assert!((d.second[0] - 3100.0).abs() < 1e-6, "{:?}", d.second);
    // Its value is now 3100 - 1900 = 1200 mm, where it was 900 mm.
    assert!((d.value() - 1200.0).abs() < 1e-6, "{}", d.value());
}
