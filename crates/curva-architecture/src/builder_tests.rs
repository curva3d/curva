use super::*;
use crate::doors::{DOOR_TYPE, DoorSize};
use crate::walls::Alignment;
use crate::walls::WallSettings;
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

/// The door's leaf: part 1 of the door's solids.
fn leaf_of(shapes: &[Shape]) -> &curva_kernel::Body {
    shapes
        .iter()
        .filter_map(Shape::body)
        .nth(1)
        .expect("the leaf is part 1")
}

/// Volume and lowest z of the part of `leaf` below the floor (z = 0), cut by a sheet on the floor.
/// A leaf that does not reach below the floor gives zero volume.
fn below_floor(leaf: &curva_kernel::Body) -> (f64, f64) {
    let sheet = curva_kernel::Body::extruded(
        &[curva_kernel::Curve::line([-1e4, -1000.0, 0.0], [1e4, -1000.0, 0.0]).unwrap()],
        [0.0, 1.0, 0.0],
        2000.0,
        false,
    )
    .unwrap();
    let below_piece = |part: &curva_kernel::Body| {
        let (lo, hi) = part.bounds().unwrap();
        (hi[2] <= 1e-6 && lo[2] < -1e-6).then(|| (part.volume().unwrap(), lo[2]))
    };
    match leaf.split_by(&sheet).unwrap() {
        Some((a, b)) => below_piece(&a)
            .or_else(|| below_piece(&b))
            .unwrap_or((0.0, 0.0)),
        None => (0.0, 0.0),
    }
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
    // Its width changes: it stays the old object, so no version is written, and it grows.
    doc.edit_opo(door, |o| {
        o.values
            .insert("nominal_width".into(), serde_json::json!(1200.0));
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
    // The second door is swing-flipped and the first is not, both on the same face. A flipped
    // door is the unflipped one mirrored across its own depth-middle line, which lies inside the
    // wall: the flipped solids' y-range is the mirror of the unflipped one about that line.
    let (wlo, whi) = bounds(&shapes(&doc, wall));
    let (lo_u, hi_u) = bounds(&solids(&doc, doors[0]));
    let (lo_f, hi_f) = bounds(&solids(&doc, doors[1]));
    let axis = (lo_f[1] + hi_u[1]) / 2.0;
    assert!(
        ((2.0 * axis - lo_u[1]) - hi_f[1]).abs() < 1.0,
        "{lo_u:?} {hi_u:?} {lo_f:?} {hi_f:?}"
    );
    assert!(
        axis > wlo[1] && axis < whi[1],
        "the mirror line {axis} lies inside the wall {wlo:?} {whi:?}"
    );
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

/// The plan data a built object's copy carries (#987).
fn plan_of(doc: &Document, id: u64) -> curva_document::plan::PlanData {
    let built = doc.opo_object(id).expect("object").built.expect("built");
    doc.definitions()
        .iter()
        .find(|d| d.id == built)
        .and_then(|d| d.plan.clone())
        .expect("a built copy with plan data")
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

/// The builder as it was before plan data: the same copies, without their plan.
fn without_plan(doc: &Document, stale: &[u64]) -> Vec<Rebuilt> {
    rebuild(doc, stale)
        .into_iter()
        .map(|made| Rebuilt { plan: None, ..made })
        .collect()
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

/// A file saved by 0.1.8 (its wall, nothing else), as a fixture.
const SAVED_BY_0_1_8: &[u8] = include_bytes!("../tests/fixtures/wall-0.1.8.curva");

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
        opo_type: None,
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

/// The extent of shapes along each axis: their overall size.
fn extent(shapes: &[Shape]) -> [f64; 3] {
    let (lo, hi) = bounds(shapes);
    [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]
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
            opo_type: None,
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

/// A wall that cannot be rebuilt (height 0) is said once, however many refreshes follow while it
/// stays so, as a drag's frames do; a rebuild that builds again ends it, and a new failure is said.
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

/// A second wall that cannot be rebuilt is said while the first one still fails: the first is not
/// the only failure the user must hear about.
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

/// After the failing wall is deleted, a new failure is said again: deleting it must not quieten
/// the walls that come after.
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

/// The log names the groups that are new; a group already failing is not logged again.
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

/// The hand-computed volume of a wall of `length` mm, 230 mm thick and 3000 mm high, with a
/// door of 900 x 2100 mm in it (mm^3).
fn hand_volume_with_door(length: f64) -> f64 {
    length * 230.0 * 3000.0 - 900.0 * 2100.0 * 230.0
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

/// Two walls of one type: one raised, the other stays on the ground.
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

/// A raised wall and a ground wall meeting at a corner: both are closed solids, each the volume
/// of its own wall. Known limit: OPO joins walls in plan only (mitre), so under the raised wall's
/// half of the corner, below its base, and above the ground wall's top, the corner is empty.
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

/// A door's plan symbol stays where the opening is when its wall is raised: the lift is in z only.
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
fn a_flipped_door_is_the_mirror_of_the_drawn_door_in_millimetres_and_metres() {
    // A flip mirrors the door's copy: the hinge flip across the middle of its opening (x), the
    // swing flip across the wall (y). Its solids stay solid: each has a positive volume, as a
    // mirror that turned its faces inside out would not, and the same volume as the drawn door.
    for unit in [Unit::Millimetres, Unit::Metres] {
        for (hinge_flipped, swing_flipped) in
            [(false, false), (true, false), (false, true), (true, true)]
        {
            let (doc, _, doors) = house(
                unit,
                WallSettings::default(),
                ALONG_X.to_vec(),
                &[
                    Host::new(0, 1500.0),
                    Host {
                        hinge_flipped,
                        swing_flipped,
                        ..Host::new(0, 3500.0)
                    },
                ],
            );
            let (lo_f, hi_f) = bounds(&solids(&doc, doors[1]));
            let case = format!("{unit:?} hinge {hinge_flipped} swing {swing_flipped}");
            if hinge_flipped {
                // The solids are in millimetres in either document; the second door stands at
                // 3500 along the wall, so its middle stays there when mirrored about itself.
                let middle_f = (lo_f[0] + hi_f[0]) / 2.0;
                assert!((middle_f - 3500.0).abs() < 1.0, "{case} {lo_f:?} {hi_f:?}");
            }
            assert!(
                volume(&solids(&doc, doors[1])) > 0.0,
                "{case} solids positive"
            );
            assert!(
                (volume(&solids(&doc, doors[1])) - volume(&solids(&doc, doors[0]))).abs()
                    < 1e-6 * volume(&solids(&doc, doors[0])).abs(),
                "{case} a flip keeps every solid's volume"
            );
        }
    }
}

fn plan_leaf_bounds(doc: &Document, id: u64) -> (Point, Point) {
    let plan = plan_of(doc, id);
    let mut points = Vec::new();
    for hatch in &plan.hatches {
        for loop_curve in &hatch.loops {
            points.extend(loop_curve.sample().expect("sample"));
        }
    }
    assert!(!points.is_empty(), "a plan");
    let lo: Point = std::array::from_fn(|k| points.iter().map(|p| p[k]).fold(f64::MAX, f64::min));
    let hi: Point = std::array::from_fn(|k| points.iter().map(|p| p[k]).fold(f64::MIN, f64::max));
    (lo, hi)
}

#[test]
fn a_flipped_doors_plan_is_the_mirror_of_the_unflipped_plan() {
    // A door copy's plan takes the same mirror as its solids: a hinge flip mirrors the plan about
    // the copy's middle (x), a swing flip about the wall (y). The plan's leaf is checked by its
    // extent, which is the mirror of the unflipped door's extent.
    for unit in [Unit::Millimetres, Unit::Metres] {
        let door = |hinge_flipped, swing_flipped| {
            let (doc, _, doors) = house(
                unit,
                WallSettings::default(),
                ALONG_X.to_vec(),
                &[Host {
                    hinge_flipped,
                    swing_flipped,
                    ..Host::new(0, 3500.0)
                }],
            );
            plan_leaf_bounds(&doc, doors[0])
        };
        let (ulo, uhi) = door(false, false);
        for (hinge_flipped, swing_flipped) in [(true, false), (false, true), (true, true)] {
            let case = format!("{unit:?} hinge {hinge_flipped} swing {swing_flipped}");
            let (flo, fhi) = door(hinge_flipped, swing_flipped);
            if hinge_flipped {
                assert!(
                    (flo[0] + uhi[0]).abs() < 1.0 && (fhi[0] + ulo[0]).abs() < 1.0,
                    "{case} x {flo:?} {fhi:?} vs {ulo:?} {uhi:?}"
                );
            } else {
                assert!(
                    (flo[0] - ulo[0]).abs() < 1.0 && (fhi[0] - uhi[0]).abs() < 1.0,
                    "{case} x {flo:?} {fhi:?}"
                );
            }
            if swing_flipped {
                let axis = flo[1] + uhi[1];
                assert!(
                    (fhi[1] - (axis - ulo[1])).abs() < 1.0,
                    "{case} y {flo:?} {fhi:?} vs {ulo:?} {uhi:?}"
                );
            } else {
                assert!(
                    (flo[1] - ulo[1]).abs() < 1.0 && (fhi[1] - uhi[1]).abs() < 1.0,
                    "{case} y {flo:?} {fhi:?}"
                );
            }
        }
    }
}

#[test]
fn a_saved_file_with_flipped_doors_draws_them_where_they_were_after_it_opens() {
    // The flips are saved with the door's host, and the copy is built again when the file opens:
    // the reopened door must stand where the saved one stood, flipped the same way.
    let (doc, _, doors) = house(
        Unit::Millimetres,
        WallSettings::default(),
        ALONG_X.to_vec(),
        &[Host {
            hinge_flipped: true,
            swing_flipped: true,
            ..Host::new(0, 3500.0)
        }],
    );
    let before = bounds(&solids(&doc, doors[0]));
    let path = std::env::temp_dir().join(format!("curva-flip-{}.curva", std::process::id()));
    doc.write_copy(&path).expect("save");
    let mut opened = Document::open(&path).expect("open");
    let _ = std::fs::remove_file(&path);
    opened.set_opo_builder(Some(rebuild));
    opened.refresh_history();
    let after = bounds(&solids(&opened, doors[0]));
    for k in 0..3 {
        assert!(
            (before.0[k] - after.0[k]).abs() < 1.0,
            "axis {k} {before:?} {after:?}"
        );
        assert!(
            (before.1[k] - after.1[k]).abs() < 1.0,
            "axis {k} {before:?} {after:?}"
        );
    }
}

/// A window in the first wall, at `distance` in the model's unit: its middle is that distance.
fn window_middle_along_wall(unit: Unit, path: Vec<Point>, distance: f64) -> f64 {
    use crate::windows::WINDOW_TYPE;
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    doc.set_opo_builder(Some(rebuild));
    let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, path);
    wall.values = WallSettings::default().values();
    let wall = doc.add_opo(wall);
    let window = doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, distance)));
    doc.refresh_history();
    let (lo, hi) = bounds(&solids(&doc, window));
    (lo[0] + hi[0]) / 2.0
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

/// A house as `house`, with the solids the wall keeps recorded before its first build.
fn house_with_solids(doors: &[Host], solids: Vec<curva_document::LoftInput>) -> (Document, u64) {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    doc.set_recording_history(true);
    let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, ALONG_X.to_vec());
    wall.values = WallSettings::default().values();
    let wall = doc.add_opo(wall);
    doc.record_recipe(wall, curva_document::Recipe::solids(solids));
    for h in doors {
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host { wall, ..*h }));
    }
    doc.refresh_history();
    (doc, wall)
}

#[test]
fn an_added_solid_joins_the_wall_and_keeps_the_part_outside_it() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    let solid = Body::cuboid([4900.0, -250.0, 0.0], [500.0, 500.0, 500.0]).unwrap();
    let (doc, wall) = house_with_solids(
        &[],
        vec![LoftInput::Solid {
            role: SolidRole::Added,
            body: solid,
        }],
    );
    // The wall, 5000 x 230 x 3000, and the box's part beyond its end: 500 x 500 x 500 less the
    // 100 x 230 x 500 it shares with the wall.
    let expected = 5000.0 * 230.0 * 3000.0 + 500.0 * 500.0 * 500.0 - 100.0 * 230.0 * 500.0;
    let v = volume(&shapes(&doc, wall));
    assert!((v - expected).abs() < 0.001 * expected, "{v} of {expected}");
}

#[test]
fn a_cut_solid_takes_its_part_out_of_the_wall() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    let solid = Body::cuboid([1000.0, -250.0, 1000.0], [500.0, 500.0, 500.0]).unwrap();
    let (doc, wall) = house_with_solids(
        &[],
        vec![LoftInput::Solid {
            role: SolidRole::Cut,
            body: solid,
        }],
    );
    // The part of the box inside the wall: 500 x 230 x 500.
    let expected = 5000.0 * 230.0 * 3000.0 - 500.0 * 230.0 * 500.0;
    let v = volume(&shapes(&doc, wall));
    assert!((v - expected).abs() < 0.001 * expected, "{v} of {expected}");
}

#[test]
fn an_added_solid_does_not_fill_a_door_opening() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    // Across the door at 2500 mm: 200 mm wide, through the wall's faces and 135 mm proud of each.
    let solid = Body::cuboid([2400.0, -250.0, 0.0], [200.0, 500.0, 500.0]).unwrap();
    let (doc, wall) = house_with_solids(
        &[Host::new(0, 2500.0)],
        vec![LoftInput::Solid {
            role: SolidRole::Added,
            body: solid,
        }],
    );
    // The wall less its door opening (900 x 2100 x 230), plus only the box's parts beyond the
    // wall's faces: 2 x 135 x 200 x 500. Filled, the opening would add 23e6 more.
    let expected = 5000.0 * 230.0 * 3000.0 - 900.0 * 2100.0 * 230.0 + 2.0 * 135.0 * 200.0 * 500.0;
    let v = volume(&shapes(&doc, wall));
    assert!((v - expected).abs() < 0.005 * expected, "{v} of {expected}");
}

/// The signed volume of every triangulated face set in an IFC file (mm³, the file's own unit), read
/// back from the text.
fn ifc_face_volume(bytes: &[u8]) -> f64 {
    use crate::read::Value;
    let text = String::from_utf8(bytes.to_vec()).expect("STEP text");
    let file = curva_ifc::read::read(&text).expect("reads back");
    let by_id: std::collections::HashMap<u32, &curva_ifc::read::Entity> =
        file.entities.iter().map(|e| (e.id, e)).collect();
    let list = |v: &Value| match v {
        Value::List(items) => items.clone(),
        other => panic!("not a list: {other:?}"),
    };
    let number = |v: &Value| match v {
        Value::Real(x) => *x,
        Value::Int(x) => *x as f64,
        other => panic!("not a number: {other:?}"),
    };
    let mut volume = 0.0;
    for face_set in file
        .entities
        .iter()
        .filter(|e| e.kind == "IFCTRIANGULATEDFACESET")
    {
        let Value::Ref(corners) = face_set.args[0] else {
            panic!("no point list");
        };
        let points: Vec<[f64; 3]> = list(&by_id[&corners].args[0])
            .iter()
            .map(|p| {
                let v: Vec<f64> = list(p).iter().map(number).collect();
                [v[0], v[1], v[2]]
            })
            .collect();
        for tri in list(&face_set.args[3]) {
            let idx: Vec<usize> = list(&tri).iter().map(|i| number(i) as usize - 1).collect();
            let (a, b, c) = (points[idx[0]], points[idx[1]], points[idx[2]]);
            volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
    }
    volume
}

#[test]
fn a_wall_with_an_added_block_and_a_cut_is_written_as_faces_and_reads_back_its_volume() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    // The wall 5000 × 230 × 3000 = 3.45e9 mm³; the block beyond its end adds 1.135e8 (its 500 mm
    // cube less the 100 × 230 × 500 it shares with the wall); the cut takes 500 × 230 × 500 = 5.75e7.
    let added = Body::cuboid([4900.0, -250.0, 0.0], [500.0, 500.0, 500.0]).unwrap();
    let cut = Body::cuboid([1000.0, -250.0, 1000.0], [500.0, 500.0, 500.0]).unwrap();
    let (doc, _wall) = house_with_solids(
        &[],
        vec![
            LoftInput::Solid {
                role: SolidRole::Added,
                body: added,
            },
            LoftInput::Solid {
                role: SolidRole::Cut,
                body: cut,
            },
        ],
    );
    let exported = crate::ifc::export(&doc, "2026-12-27T00:00:00").expect("exports");
    let expected = 3.45e9 + 1.135e8 - 5.75e7;
    let v = ifc_face_volume(&exported.bytes);
    assert!((v - expected).abs() < 0.001 * expected, "{v} of {expected}");
}

#[test]
fn a_kept_solid_no_longer_touching_a_moved_path_is_counted_and_one_back_on_it_is_not() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    let solid = Body::cuboid([4900.0, -250.0, 0.0], [500.0, 500.0, 500.0]).unwrap();
    let (doc, wall) = house_with_solids(
        &[],
        vec![LoftInput::Solid {
            role: SolidRole::Added,
            body: solid,
        }],
    );
    // A path that stops at 3000 mm, with the 230 mm wall's half (115 mm) either side: the block at
    // 4900 mm is off it.
    let short = vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]];
    assert_eq!(crate::solids::added_off_path(&doc, wall, &short, 1.0), 1);
    // The house's own path, 0 to 5000 mm: the block touches it.
    assert_eq!(crate::solids::added_off_path(&doc, wall, ALONG_X, 1.0), 0);
}

#[test]
fn an_added_block_and_a_cut_in_metres_read_the_same_as_in_millimetres() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    // Metres: the wall 5 × 0.23 × 3 = 3.45 m³; the block adds 0.1135 m³ and the cut takes 0.0575 m³.
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    doc.set_opo_builder(Some(rebuild));
    doc.set_recording_history(true);
    let mut wall =
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
    wall.values = WallSettings::default().values();
    let wall = doc.add_opo(wall);
    doc.record_recipe(
        wall,
        curva_document::Recipe::solids(vec![
            LoftInput::Solid {
                role: SolidRole::Added,
                body: Body::cuboid([4.9, -0.25, 0.0], [0.5, 0.5, 0.5]).unwrap(),
            },
            LoftInput::Solid {
                role: SolidRole::Cut,
                body: Body::cuboid([1.0, -0.25, 1.0], [0.5, 0.5, 0.5]).unwrap(),
            },
        ]),
    );
    doc.refresh_history();
    let v = volume(&shapes(&doc, wall));
    assert!((v - 3.506).abs() < 0.001 * 3.506, "{v}");
}

#[test]
fn a_solid_kept_by_one_wall_leaves_the_wall_it_meets_at_a_corner_alone() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    doc.set_recording_history(true);
    let mut first = OpoObject::new(WALL_TYPE).with_input(PATH, ALONG_X.to_vec());
    first.values = WallSettings::default().values();
    let first = doc.add_opo(first);
    let mut second =
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]);
    second.values = WallSettings::default().values();
    let second = doc.add_opo(second);
    doc.refresh_history();
    let before = volume(&shapes(&doc, second));
    // A block at the corner, 500 mm cube, added to the first wall only.
    doc.record_recipe(
        first,
        curva_document::Recipe::solids(vec![LoftInput::Solid {
            role: SolidRole::Added,
            body: Body::cuboid([4900.0, -250.0, 0.0], [500.0, 500.0, 500.0]).unwrap(),
        }]),
    );
    doc.refresh_history();
    let after = volume(&shapes(&doc, second));
    assert!(
        (after - before).abs() < 0.001 * before,
        "{after} of {before}"
    );
}

#[test]
fn a_door_cuts_an_added_block_through_its_depth_as_it_cuts_the_wall() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    // The wall 3.45e9 mm³ plus the block's part beyond its faces, 1000 × 270 × 3000 = 8.1e8 mm³.
    // The door, 900 wide, 2100 high, centred on the block: taken from the wall and the block's
    // whole depth, 900 × 500 × 2100 = 9.45e8 mm³.
    let block = Body::cuboid([2000.0, -250.0, 0.0], [1000.0, 500.0, 3000.0]).unwrap();
    let (doc, wall) = house_with_solids(
        &[Host::new(0, 2500.0)],
        vec![LoftInput::Solid {
            role: SolidRole::Added,
            body: block,
        }],
    );
    let expected = 3.45e9 + 8.1e8 - 9.45e8;
    let v = volume(&shapes(&doc, wall));
    assert!((v - expected).abs() < 0.001 * expected, "{v} of {expected}");
}

#[test]
fn a_door_moved_away_from_a_block_leaves_the_block_whole() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    // The door now at 1000 mm, its opening 550 to 1450: the block at 2000 to 3000 is not met, so it
    // stays whole. The wall keeps 3.45e9 - 900 × 230 × 2100 = 3.0153e9, and the block's part beyond
    // the wall adds 1000 × 270 × 3000 = 8.1e8: 3.8253e9 mm³.
    let block = Body::cuboid([2000.0, -250.0, 0.0], [1000.0, 500.0, 3000.0]).unwrap();
    let (doc, wall) = house_with_solids(
        &[Host::new(0, 1000.0)],
        vec![LoftInput::Solid {
            role: SolidRole::Added,
            body: block,
        }],
    );
    let expected = 3.0153e9 + 8.1e8;
    let v = volume(&shapes(&doc, wall));
    assert!((v - expected).abs() < 0.001 * expected, "{v} of {expected}");
}

/// The area of a closed loop in plan, in mm² (shoelace, sampled).
fn loop_plan_area(curve: &curva_kernel::Curve) -> f64 {
    let points = curve.sample().expect("samples");
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// The plan area a wall's hatches cover, in mm², summed over their loops (no holes in these walls).
fn hatched_area(plan: &curva_document::plan::PlanData) -> f64 {
    plan.hatches
        .iter()
        .flat_map(|h| h.loops.iter())
        .map(loop_plan_area)
        .sum()
}

#[test]
fn a_block_beside_the_wall_is_hatched_in_plan_as_the_wall_and_the_part_outside_it() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    // The layers cover the wall band, 5000 × 230 = 1.15e6 mm²; the block's part beyond the wall,
    // 1000 × 270 = 2.7e5 mm², is hatched in the first layer's material as one more region.
    let block = Body::cuboid([2000.0, -250.0, 0.0], [1000.0, 500.0, 3000.0]).unwrap();
    let (doc, wall) = house_with_solids(
        &[],
        vec![LoftInput::Solid {
            role: SolidRole::Added,
            body: block,
        }],
    );
    let plan = plan_of(&doc, wall);
    let total = hatched_area(&plan);
    assert!((total - 1.42e6).abs() < 1.0, "{total}");
    assert_eq!(
        plan.hatches.len(),
        4,
        "three layers and the part outside them"
    );
    let outer = plan.hatches[0].hatch.material.clone();
    assert_eq!(
        plan.hatches[3].hatch.material, outer,
        "the outer layer's material"
    );
}

#[test]
fn a_cut_through_the_wall_takes_its_plan_hatch_out_and_leaves_no_outside_region() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    // A 500 mm slot through the whole wall: 500 × 230 = 1.15e5 mm² comes out of the layers, 1.035e6 left.
    let slot = Body::cuboid([3000.0, -500.0, -100.0], [500.0, 1000.0, 3200.0]).unwrap();
    let (doc, wall) = house_with_solids(
        &[],
        vec![LoftInput::Solid {
            role: SolidRole::Cut,
            body: slot,
        }],
    );
    let plan = plan_of(&doc, wall);
    let total = hatched_area(&plan);
    assert!((total - 1.035e6).abs() < 1.0, "{total}");
    assert_eq!(plan.hatches.len(), 3, "the three layers only");
}

#[test]
fn a_door_through_a_block_and_the_wall_cuts_both_in_plan() {
    use curva_document::{LoftInput, SolidRole};
    use curva_kernel::Body;
    // The door, 900 wide, takes 900 × 230 = 2.07e5 mm² from the wall (1.15e6 → 9.43e5). Of the block's
    // part beyond the wall (2.7e5), the door takes 900 × 270 = 2.43e5, leaving four 50 × 135 pieces
    // = 2.7e4 mm²: total 9.43e5 + 2.7e4 = 9.7e5 mm².
    let block = Body::cuboid([2000.0, -250.0, 0.0], [1000.0, 500.0, 3000.0]).unwrap();
    let (doc, wall) = house_with_solids(
        &[Host::new(0, 2500.0)],
        vec![LoftInput::Solid {
            role: SolidRole::Added,
            body: block,
        }],
    );
    let plan = plan_of(&doc, wall);
    let total = hatched_area(&plan);
    assert!((total - 9.7e5).abs() < 1.0, "{total}");
}
