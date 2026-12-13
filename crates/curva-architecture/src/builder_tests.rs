use super::*;
use crate::doors::DoorSize;
use crate::walls::Alignment;
use curva_document::Unit;
use curva_document::opo::{Host, OpoObject};

/// A document that builds with this builder, with walls along `paths` (millimetres unless the
/// model's unit says) set as `settings`, and doors in the first wall at these distances.
fn house(
    unit: Unit,
    settings: WallSettings,
    path: Vec<Point>,
    doors: &[Host],
) -> (Document, u64, Vec<u64>) {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    doc.set_opo_builder(Some(rebuild));
    let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, path);
    wall.values = settings.values();
    let wall = doc.add_opo(wall);
    let doors = doors
        .iter()
        .map(|h| doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host { wall, ..*h })))
        .collect();
    doc.refresh_history();
    (doc, wall, doors)
}

fn shapes(doc: &Document, id: u64) -> Vec<Shape> {
    let instance = doc
        .opo_object(id)
        .expect("object")
        .instance()
        .expect("built");
    doc.instance_shapes(&instance)
        .into_iter()
        .map(|(s, _)| s)
        .collect()
}

fn solids(doc: &Document, id: u64) -> Vec<Shape> {
    shapes(doc, id)
        .into_iter()
        .filter(|s| s.body().is_some())
        .collect()
}

fn volume(shapes: &[Shape]) -> f64 {
    shapes
        .iter()
        .filter_map(Shape::body)
        .map(|b| b.volume().expect("volume"))
        .sum()
}

fn bounds(shapes: &[Shape]) -> (Point, Point) {
    shapes
        .iter()
        .filter_map(Shape::bounds)
        .reduce(|(lo, hi), (a, b)| {
            (
                std::array::from_fn(|k| lo[k].min(a[k])),
                std::array::from_fn(|k| hi[k].max(b[k])),
            )
        })
        .expect("bounds")
}

const ALONG_X: [Point; 2] = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];

#[test]
fn a_wall_object_is_built_with_the_opening_of_its_door() {
    let (doc, wall, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host::new(0, 2500.0)],
    );
    // The library wall: 230 mm thick, 2700 high, less a door opening right through it.
    let full = 5000.0 * 230.0 * 2700.0;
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
        (hi[0] - lo[0] - 5.0).abs() < 1e-6 && (hi[2] - 2.7).abs() < 1e-6,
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
    // 3.0 m, from the 2.7 m the wall had: the values hold metres, as OPO's do.
    doc.edit_opo(wall, |object| {
        object
            .values
            .insert("unconnected_height".into(), serde_json::json!(3.0));
    });
    let after = volume(&shapes(&doc, wall));
    let want = before * 3000.0 / 2700.0;
    assert!((after - want).abs() < 1e-6 * want, "{after} vs {want}");
    assert!(doc.undo(), "the edit is an undo step");
    let restored = volume(&shapes(&doc, wall));
    assert!((restored - before).abs() < 1e-6 * before, "{restored}");
    // The wall keeps the 2.7 m it had: the edit is what the undo takes back.
    let height = doc
        .opo_object(wall)
        .and_then(|o| o.values.get("unconnected_height"))
        .and_then(serde_json::Value::as_f64);
    assert_eq!(height, Some(2.7));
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

/// A wall's default value for one OPO parameter.
fn wall_default(name: &str) -> serde_json::Value {
    crate::settings::parameters(WALL_TYPE)
        .into_iter()
        .find(|p| p.name == name)
        .expect("a wall parameter")
        .default
}

/// The lowest and highest point of a wall's solids, in the document's unit (millimetres here).
fn wall_extent(doc: &Document, wall: u64) -> (Point, Point) {
    bounds(&solids(doc, wall))
}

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
}
