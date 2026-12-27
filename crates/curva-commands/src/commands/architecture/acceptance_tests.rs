//! The OPO acceptance plan (spec `docs/specs/opo-walls-and-doors.md` §9): six walls, four doors,
//! 3 m high, drawn with the commands, each straight side its own wall. Volumes are checked
//! against the table within 1e-6 m³, all walls closed, and again after saving and reopening.
//!
//! Layers: the external walls are 287.5 mm (render 10, concrete block 200, insulation 65,
//! plasterboard 12.5 — a split of our own; only the total of 287.5 mm sets the volumes), the
//! internal walls 125 mm in one layer. Both are set as the wall's `layers` value, the way the
//! properties panel sets it.

use crate::commands::run;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::OpoObject;

/// External: 287.5 mm in all (render, block, insulation, plasterboard), material, metres, structure?
const EXTERNAL: &[(&str, f64, bool)] = &[
    ("render", 0.010, false),
    ("concrete_block", 0.200, true),
    ("insulation", 0.065, false),
    ("plasterboard", 0.0125, false),
];
/// Internal: 125 mm in one layer.
const INTERNAL: &[(&str, f64, bool)] = &[("partition", 0.125, true)];

/// Sets a wall's layers to these (material, thickness in metres, structure?): the template
/// layer is copied for each, so the layers keep the template's other values.
fn set_layers(doc: &mut Document, wall: u64, parts: &[(&str, f64, bool)]) {
    let mut layers = curva_architecture::settings::parameters(WALL_TYPE)
        .into_iter()
        .find(|p| p.name == "layers")
        .expect("the wall type has layers")
        .default;
    let template = layers[0].clone();
    let list = layers.as_array_mut().expect("a list of layers");
    list.clear();
    for &(material, thickness, structure) in parts {
        let mut layer = template.clone();
        layer["material"] = material.into();
        layer["thickness"] = thickness.into();
        layer["function"] = if structure { "structure" } else { "finish" }.into();
        layer["core"] = structure.into();
        list.push(layer);
    }
    doc.edit_opo(wall, |o: &mut OpoObject| {
        o.values.insert("layers".into(), layers.clone());
    });
}

/// The wall objects in the order they were made.
fn walls_of(doc: &Document) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .filter(|o| {
            doc.opo_object(o.id)
                .is_some_and(|w| w.opo_type == WALL_TYPE)
        })
        .map(|o| o.id)
        .collect()
}

/// A wall's built volume, in mm³: the sum of its solids.
fn volume(doc: &Document, wall: u64) -> f64 {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == wall)
        .and_then(|o| o.shape.as_instance())
        .map(|i| {
            doc.instance_shapes(&i)
                .iter()
                .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
                .sum()
        })
        .unwrap_or(0.0)
}

/// Whether every solid of a wall closes in a volume.
fn closed(doc: &Document, wall: u64) -> bool {
    let Some(i) = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == wall)
        .and_then(|o| o.shape.as_instance())
    else {
        return false;
    };
    let bodies: Vec<bool> = doc
        .instance_shapes(&i)
        .iter()
        .filter_map(|(s, _)| s.body().map(|b| b.is_solid()))
        .collect();
    !bodies.is_empty() && bodies.iter().all(|&c| c)
}

/// The plan as drawn, in the order the walls are made: the four external sides, then the two
/// internal walls. `walls` lists them in the table's order.
struct Plan {
    doc: Document,
    /// Top, left, bottom, right, internal 1, internal 2: the table's order.
    walls: [u64; 6],
}

/// Draws the plan. With `centre_lines` the internal walls run on the centre lines and Curva cuts
/// them at the inside faces; without, they are drawn already cut short by hand (143.75 and
/// 62.5 mm in), with internal 2 at y 2000, where internal 1 has its door.
fn draw_plan(centre_lines: bool) -> Plan {
    let mut doc = Document::default();
    // Each straight side its own wall, two points each, Height 3000 (no levels yet).
    let sides: [(&str, &str); 4] = [
        ("0,0", "6000,0"),       // bottom
        ("6000,0", "6000,4000"), // right
        ("6000,4000", "0,4000"), // top
        ("0,4000", "0,0"),       // left
    ];
    for (a, b) in sides {
        run(&mut doc, &["wall", "height", "3000", a, b, ""]);
    }
    if centre_lines {
        run(
            &mut doc,
            &["wall", "height", "3000", "3000,0", "3000,4000", ""],
        );
        run(
            &mut doc,
            &["wall", "height", "3000", "3000,1000", "6000,1000", ""],
        );
    } else {
        run(
            &mut doc,
            &["wall", "height", "3000", "3000,143.75", "3000,3856.25", ""],
        );
        run(
            &mut doc,
            &["wall", "height", "3000", "3062.5,2000", "5856.25,2000", ""],
        );
    }
    let ids = walls_of(&doc);
    assert_eq!(ids.len(), 6, "six walls");
    let (bottom, right, top, left, int1, int2) = (ids[0], ids[1], ids[2], ids[3], ids[4], ids[5]);
    for w in [top, left, bottom, right] {
        set_layers(&mut doc, w, EXTERNAL);
    }
    for w in [int1, int2] {
        set_layers(&mut doc, w, INTERNAL);
    }
    // Four doors, 900 × 2100, by the walls at the places chosen here.
    let int2_door = if centre_lines {
        "4500,1000"
    } else {
        "4500,2000"
    };
    run(&mut doc, &["door", "1500,0"]);
    run(&mut doc, &["door", "6000,2000"]);
    run(&mut doc, &["door", "3000,2000"]);
    run(&mut doc, &["door", int2_door]);
    Plan {
        doc,
        walls: [top, left, bottom, right, int1, int2],
    }
}

/// The table, in m³: top, left, bottom (one door), right (one door), internal 1 (one door),
/// internal 2 (one door). Set by opo-rs #89 (proposal 0007): walls now join zone by zone, so the
/// corner volume is shared out differently between walls. Walls 0, 2 and 3 move by -3.75 litres,
/// internal 1 by +7.5 and internal 2 by +3.75; the six sum to the same total as before.
const TABLE: [f64; 6] = [5.17125, 3.45, 4.627875, 2.902875, 1.1634375, 0.81515625];

/// The table's total as printed.
const TABLE_TOTAL: f64 = 18.130594;
/// The hand-cut plan's table: the same walls with the internal walls cut short by hand, so they
/// make no T joins along a centre line. Those joins are the only ones #89 changes, so this plan
/// keeps the volumes it had before #89.
const HAND_CUT_TABLE: [f64; 6] = [5.175, 3.45, 4.631625, 2.906625, 1.155937, 0.811406];
/// The hand-cut plan's total as printed.
const HAND_CUT_TOTAL: f64 = 18.130595;
/// Tolerance on each volume, in m³.
const TOL_M3: f64 = 1e-6;

fn check(doc: &Document, walls: &[u64; 6]) {
    check_against(doc, walls, TABLE, TABLE_TOTAL);
}

fn check_against(doc: &Document, walls: &[u64; 6], table: [f64; 6], table_total: f64) {
    let mut total = 0.0;
    for (i, (&wall, want)) in walls.iter().zip(table).enumerate() {
        let got = volume(doc, wall) / 1e9;
        total += got;
        assert!(
            (got - want).abs() < TOL_M3,
            "wall {i} ({wall}): {got} m³, table {want}"
        );
        assert!(closed(doc, wall), "wall {i} is not a closed solid");
    }
    assert!(
        (total - table_total).abs() < 2.0 * TOL_M3,
        "total {total} m³, table {table_total}"
    );
}

#[test]
fn the_acceptance_plan_matches_the_table_and_is_closed() {
    let plan = draw_plan(true);
    check(&plan.doc, &plan.walls);
}

#[test]
fn the_acceptance_plan_matches_the_table_after_saving_and_reopening() {
    let mut plan = draw_plan(true);
    let path = std::env::temp_dir().join(format!(
        "curva-acceptance-plan-{}.curva",
        std::process::id()
    ));
    plan.doc.save(&path).expect("save");
    let reopened = Document::open(&path).expect("open");
    let _ = std::fs::remove_file(&path);
    // The walls keep their ids through the file.
    check(&reopened, &plan.walls);
}

#[test]
fn the_hand_cut_plan_matches_the_table() {
    // The same six walls and four doors with the internal walls cut short by hand: a second
    // test, so the cut is not the only thing checked.
    let plan = draw_plan(false);
    check_against(&plan.doc, &plan.walls, HAND_CUT_TABLE, HAND_CUT_TOTAL);
}

/// A roof from the walls of the 8000 by 6000 box, with a 500 mm overhang: its outline is the outer face
/// (150 mm beyond the drawn box), and the overhang is left to the roof's own setting, so the eaves
/// reach out 500 mm once, not twice.
#[test]
fn a_roof_from_walls_takes_its_overhang_once_past_the_outer_face() {
    let sides = [
        ("0,0", "8000,0"),
        ("8000,0", "8000,6000"),
        ("8000,6000", "0,6000"),
        ("0,6000", "0,0"),
    ];
    let mut doc = Document::default();
    doc.set_unit(curva_document::Unit::Millimetres, false);
    for (a, b) in sides {
        run(&mut doc, &["wall", "height", "3000", a, b, ""]);
    }
    for wall in walls_of(&doc) {
        set_layers(&mut doc, wall, &[("concrete_block", 0.3, true)]);
        doc.edit_opo(wall, |w| {
            w.values
                .insert("location_line".into(), serde_json::json!("wall_centre"));
        });
    }
    run(&mut doc, &["roof", "FromWalls", "Overhang", "500", ""]);
    let roof = doc
        .state()
        .objects
        .iter()
        .find_map(|o| match &o.shape {
            curva_document::Shape::Opo(x) if x.opo_type == curva_architecture::roofs::ROOF_TYPE => {
                Some(x.clone())
            }
            _ => None,
        })
        .expect("a roof");
    let outline = roof
        .inputs
        .get(curva_document::opo::BOUNDARY)
        .expect("an outline");
    let lo = outline.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let hi = outline.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    assert!(
        (lo + 150.0).abs() < 1e-6 && (hi - 8150.0).abs() < 1e-6,
        "the roof's outline is the outer face, not moved out again: {lo} to {hi}"
    );
    let overhang = roof
        .values
        .get("overhang")
        .and_then(serde_json::Value::as_f64)
        .expect("the overhang is kept on the roof");
    assert!((overhang - 0.5).abs() < 1e-9, "overhang {overhang} m");
}

/// Four walls round an 8000 by 6000 box, 300 mm thick, drawn in the document's unit; the slab from
/// them, at the outer face, is returned with the span of its outline.
fn slab_from_box(unit: curva_document::Unit, sides: [(&str, &str); 4]) -> ([f64; 2], [f64; 2]) {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    for (a, b) in sides {
        run(&mut doc, &["wall", "height", "3000", a, b, ""]);
    }
    for wall in walls_of(&doc) {
        set_layers(&mut doc, wall, &[("concrete_block", 0.3, true)]);
        doc.edit_opo(wall, |w| {
            w.values
                .insert("location_line".into(), serde_json::json!("wall_centre"));
        });
    }
    run(&mut doc, &["slab", "FromWalls", ""]);
    let slab = doc
        .state()
        .objects
        .iter()
        .find_map(|o| match &o.shape {
            curva_document::Shape::Opo(x) if x.opo_type == curva_architecture::slabs::SLAB_TYPE => {
                x.inputs.get(curva_architecture::slabs::BOUNDARY).cloned()
            }
            _ => None,
        })
        .expect("a slab");
    let xs = slab.iter().map(|p| p[0]);
    let ys = slab.iter().map(|p| p[1]);
    (
        [
            xs.clone().fold(f64::MAX, f64::min),
            ys.clone().fold(f64::MAX, f64::min),
        ],
        [xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)],
    )
}

#[test]
fn a_slab_from_walls_follows_the_outer_face_in_millimetres() {
    let sides = [
        ("0,0", "8000,0"),
        ("8000,0", "8000,6000"),
        ("8000,6000", "0,6000"),
        ("0,6000", "0,0"),
    ];
    // Walls on their centre lines, 300 mm thick: the outer face is 150 mm beyond the drawn box.
    let (lo, hi) = slab_from_box(curva_document::Unit::Millimetres, sides);
    assert!(
        (lo[0] + 150.0).abs() < 1e-6 && (lo[1] + 150.0).abs() < 1e-6,
        "lo {lo:?}"
    );
    assert!(
        (hi[0] - 8150.0).abs() < 1e-6 && (hi[1] - 6150.0).abs() < 1e-6,
        "hi {hi:?}"
    );
}

#[test]
fn a_slab_from_walls_follows_the_outer_face_in_metres() {
    let sides = [
        ("0,0", "8,0"),
        ("8,0", "8,6"),
        ("8,6", "0,6"),
        ("0,6", "0,0"),
    ];
    let (lo, hi) = slab_from_box(curva_document::Unit::Metres, sides);
    assert!(
        (lo[0] + 0.15).abs() < 1e-6 && (lo[1] + 0.15).abs() < 1e-6,
        "lo {lo:?}"
    );
    assert!(
        (hi[0] - 8.15).abs() < 1e-6 && (hi[1] - 6.15).abs() < 1e-6,
        "hi {hi:?}"
    );
}

/// The span of a slab's outline, in the model's units.
fn slab_span(doc: &Document) -> ([f64; 2], [f64; 2]) {
    let slab = doc
        .state()
        .objects
        .iter()
        .find_map(|o| match &o.shape {
            curva_document::Shape::Opo(x) if x.opo_type == curva_architecture::slabs::SLAB_TYPE => {
                x.inputs.get(curva_architecture::slabs::BOUNDARY).cloned()
            }
            _ => None,
        })
        .expect("a slab");
    let xs = slab.iter().map(|p| p[0]);
    let ys = slab.iter().map(|p| p[1]);
    (
        [
            xs.clone().fold(f64::MAX, f64::min),
            ys.clone().fold(f64::MAX, f64::min),
        ],
        [xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)],
    )
}

/// A slab from four walls on the centre lines of a box, the right wall moved by `by` in one undo
/// step with the slab's update: the slab follows, and one undo takes both back.
fn move_right_wall(unit: curva_document::Unit, sides: [(&str, &str); 4], by: &str) {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    for (a, b) in sides {
        run(&mut doc, &["wall", "height", "3000", a, b, ""]);
    }
    for wall in walls_of(&doc) {
        set_layers(&mut doc, wall, &[("concrete_block", 0.3, true)]);
        doc.edit_opo(wall, |w| {
            w.values
                .insert("location_line".into(), serde_json::json!("wall_centre"));
        });
    }
    run(&mut doc, &["slab", "FromWalls", ""]);
    let (lo, hi) = slab_span(&doc);
    let right = walls_of(&doc)[1];
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    doc.select(&[right]);
    run(&mut doc, &["move", "0,0", by]);
    let slab = doc
        .state()
        .objects
        .iter()
        .find(|o| matches!(&o.shape, curva_document::Shape::Opo(x) if x.opo_type == curva_architecture::slabs::SLAB_TYPE))
        .map(|o| o.id)
        .expect("a slab");
    curva_architecture::slab_walls::set_outline_from_record(&mut doc, slab)
        .expect("the walls still close");
    doc.squash_undo(mark, before);
    let (_, moved_hi) = slab_span(&doc);
    assert!(
        moved_hi[0] > hi[0],
        "the slab grew with the wall: {moved_hi:?}"
    );
    doc.undo();
    assert_eq!(slab_span(&doc), (lo, hi), "one undo takes the slab back");
}

#[test]
fn moving_a_wall_500_moves_its_slab_and_one_undo_takes_both_back_in_millimetres() {
    move_right_wall(
        curva_document::Unit::Millimetres,
        [
            ("0,0", "8000,0"),
            ("8000,0", "8000,6000"),
            ("8000,6000", "0,6000"),
            ("0,6000", "0,0"),
        ],
        "500,0",
    );
}

#[test]
fn moving_a_wall_500_moves_its_slab_and_one_undo_takes_both_back_in_metres() {
    move_right_wall(
        curva_document::Unit::Metres,
        [
            ("0,0", "8,0"),
            ("8,0", "8,6"),
            ("8,6", "0,6"),
            ("0,6", "0,0"),
        ],
        "0.5,0",
    );
}

/// A closed rectangle drawn in the document, `w` by `h` from the origin, selected and made a space.
/// Returns the space's label id.
fn space_drawn(doc: &mut Document, w: f64, h: f64) -> u64 {
    let corners = vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]];
    let outline = doc.add(curva_kernel::Curve::polyline(corners, true).expect("a closed room"));
    doc.select(&[outline]);
    run(doc, &["Space"]);
    doc.state()
        .objects
        .iter()
        .find(|o| {
            o.user_text
                .contains_key(curva_document::spaces::OUTLINE_KEY)
        })
        .map(|o| o.id)
        .expect("a space label")
}

#[test]
fn a_slab_from_a_space_is_the_space_outline_in_millimetres() {
    let mut doc = Document::default();
    space_drawn(&mut doc, 7700.0, 5700.0);
    run(&mut doc, &["slab", "FromSpaces", ""]);
    assert_eq!(slab_span(&doc), ([0.0, 0.0], [7700.0, 5700.0]));
}

#[test]
fn a_slab_from_a_space_is_the_space_outline_in_metres() {
    let mut doc = Document::default();
    doc.set_unit(curva_document::Unit::Metres, false);
    space_drawn(&mut doc, 7.7, 5.7);
    run(&mut doc, &["slab", "FromSpaces", ""]);
    assert_eq!(slab_span(&doc), ([0.0, 0.0], [7.7, 5.7]));
}

#[test]
fn a_deleted_space_keeps_its_slab_and_ends_the_link_with_a_line() {
    let mut doc = Document::default();
    let label = space_drawn(&mut doc, 7700.0, 5700.0);
    run(&mut doc, &["slab", "FromSpaces", ""]);
    let slab = doc
        .state()
        .objects
        .iter()
        .find(|o| matches!(&o.shape, curva_document::Shape::Opo(x) if x.opo_type == curva_architecture::slabs::SLAB_TYPE))
        .map(|o| o.id)
        .expect("a slab");
    let before = slab_span(&doc);
    doc.remove(&[label]);
    let result = curva_architecture::slab_spaces::set_outline_from_space(&mut doc, slab);
    assert!(result.is_err(), "the gap is named");
    assert_eq!(slab_span(&doc), before, "the slab keeps its last outline");
    assert!(
        doc.opo_object(slab).is_some_and(|o| !o
            .values
            .contains_key(curva_architecture::slab_spaces::FOLLOWS_SPACE)),
        "the link ends"
    );
}

/// A box of four walls, a room point inside, a slab made from that space, then the right wall
/// moved by `by`: the slab's outline grows with the room, and one undo takes both back.
fn space_slab_follows_moved_wall(
    unit: curva_document::Unit,
    sides: [(&str, &str); 4],
    point: &str,
    by: &str,
) {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    for (a, b) in sides {
        run(&mut doc, &["wall", "height", "3000", a, b, ""]);
    }
    for wall in walls_of(&doc) {
        set_layers(&mut doc, wall, &[("concrete_block", 0.3, true)]);
        doc.edit_opo(wall, |w| {
            w.values
                .insert("location_line".into(), serde_json::json!("wall_centre"));
        });
    }
    run(&mut doc, &["Space", "Point", point, ""]);
    run(&mut doc, &["slab", "FromSpaces", ""]);
    let slab = doc
        .state()
        .objects
        .iter()
        .find(|o| matches!(&o.shape, curva_document::Shape::Opo(x) if x.opo_type == curva_architecture::slabs::SLAB_TYPE))
        .map(|o| o.id)
        .expect("a slab");
    let (lo, hi) = slab_span(&doc);
    let right = walls_of(&doc)[1];
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    doc.select(&[right]);
    run(&mut doc, &["move", "0,0", by]);
    curva_architecture::slab_spaces::update(&mut doc, &[right]);
    assert!(
        curva_architecture::slab_spaces::space_of(&doc.opo_object(slab).expect("the slab").values)
            .is_some(),
        "the slab still follows its space"
    );
    doc.squash_undo(mark, before);
    let (_, moved_hi) = slab_span(&doc);
    assert!(
        moved_hi[0] > hi[0],
        "the slab grew with the room: {moved_hi:?}"
    );
    doc.undo();
    assert_eq!(slab_span(&doc), (lo, hi), "one undo takes the slab back");
}

#[test]
fn a_slab_from_a_space_follows_its_wall_moved_500_in_millimetres() {
    space_slab_follows_moved_wall(
        curva_document::Unit::Millimetres,
        [
            ("0,0", "7700,0"),
            ("7700,0", "7700,5700"),
            ("7700,5700", "0,5700"),
            ("0,5700", "0,0"),
        ],
        "3850,2850",
        "500,0",
    );
}

#[test]
fn a_slab_from_a_space_follows_its_wall_moved_500_in_metres() {
    space_slab_follows_moved_wall(
        curva_document::Unit::Metres,
        [
            ("0,0", "7.7,0"),
            ("7.7,0", "7.7,5.7"),
            ("7.7,5.7", "0,5.7"),
            ("0,5.7", "0,0"),
        ],
        "3.85,2.85",
        "0.5,0",
    );
}

/// A wall 300 mm thick and the given length, with one door, then lowered to 2 m: returns its
/// built volume in m³ and how many of its openings are taller than it.
fn lowered_wall(unit: curva_document::Unit, end: &str, door: &str) -> (f64, usize) {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    run(&mut doc, &["wall", "0,0", end, ""]);
    let wall = walls_of(&doc)[0];
    set_layers(&mut doc, wall, &[("concrete_block", 0.3, true)]);
    run(&mut doc, &["door", door]);
    doc.edit_opo(wall, |w| {
        w.values
            .insert("unconnected_height".into(), serde_json::json!(2.0));
    });
    let taller = curva_architecture::wall_openings::warn_taller_openings(&doc, &[wall]);
    (volume(&doc, wall) / 1e9, taller)
}

#[test]
fn a_wall_lowered_below_its_door_keeps_the_hole_through_its_top_edge_in_millimetres() {
    // (4000 - 900) x 300 x 2000 mm³ = 1.86 m³: the door's hole runs through the top edge.
    let (m3, taller) = lowered_wall(curva_document::Unit::Millimetres, "4000,0", "1500,0");
    assert!((m3 - 1.86).abs() < 1e-6, "volume {m3} m³");
    assert_eq!(taller, 1, "one opening is taller than the lowered wall");
}

#[test]
fn a_wall_lowered_below_its_door_keeps_the_hole_through_its_top_edge_in_metres() {
    let (m3, taller) = lowered_wall(curva_document::Unit::Metres, "4,0", "1.5,0");
    assert!((m3 - 1.86).abs() < 1e-6, "volume {m3} m³");
    assert_eq!(taller, 1, "one opening is taller than the lowered wall");
}

#[test]
fn a_wall_changed_to_a_thicker_type_keeps_its_location_line_and_its_door_distance_and_closes() {
    // Thickness changes through the wall's layers; the location line, the door's distance along
    // the wall and the wall's closed solids must all stay as they were.
    let mut doc = Document::default();
    run(&mut doc, &["wall", "0,0", "4000,0", ""]);
    let wall = walls_of(&doc)[0];
    set_layers(&mut doc, wall, &[("concrete_block", 0.125, true)]);
    doc.edit_opo(wall, |w| {
        w.values
            .insert("location_line".into(), serde_json::json!("finish_left"));
    });
    run(&mut doc, &["door", "1500,0"]);
    let door = doc.hosted_by(wall)[0];
    let distance = doc
        .opo_object(door)
        .and_then(|d| d.host.clone())
        .map(|h| h.distance);
    set_layers(&mut doc, wall, &[("concrete_block", 0.3, true)]);
    let after = doc.opo_object(wall).expect("the wall");
    assert_eq!(
        after.values.get("location_line").and_then(|v| v.as_str()),
        Some("finish_left"),
        "the location line stays"
    );
    assert_eq!(
        doc.opo_object(door)
            .and_then(|d| d.host.clone())
            .map(|h| h.distance),
        distance,
        "the door keeps its distance along the wall"
    );
    assert!(closed(&doc, wall), "the thicker wall still closes");
}

/// Four 300 mm walls round an 8000 by 6000 mm plan, drawn by typed lines as the tests above do, in millimetres.
fn drawn_house(doc: &mut Document) {
    doc.set_unit(curva_document::Unit::Millimetres, false);
    for (a, b) in [
        ("0,0", "8000,0"),
        ("8000,0", "8000,6000"),
        ("8000,6000", "0,6000"),
        ("0,6000", "0,0"),
    ] {
        run(doc, &["wall", "height", "3000", a, b, ""]);
    }
    prepare_walls(doc);
}

/// Four 300 mm walls round the square from `corners` (typed points), drawn by typed lines.
fn drawn_court(doc: &mut Document, corners: [&str; 4]) {
    for i in 0..4 {
        run(
            doc,
            &[
                "wall",
                "height",
                "3000",
                corners[i],
                corners[(i + 1) % 4],
                "",
            ],
        );
    }
    prepare_walls(doc);
}

/// Every wall gets the 300 mm layer and the centre location line the outlines are measured from.
fn prepare_walls(doc: &mut Document) {
    for wall in walls_of(doc) {
        set_layers(doc, wall, &[("concrete_block", 0.3, true)]);
        doc.edit_opo(wall, |w| {
            w.values
                .insert("location_line".into(), serde_json::json!("wall_centre"));
        });
    }
}

/// The objects of one OPO type, as their objects.
fn objects_of(doc: &Document, kind: &str) -> Vec<OpoObject> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            curva_document::Shape::Opo(x) if x.opo_type == kind => Some(x.clone()),
            _ => None,
        })
        .collect()
}

/// The outline's width and the area of a loop, in millimetres.
fn width_and_area(loop_: &[[f64; 3]]) -> (f64, f64) {
    let xs = loop_.iter().map(|p| p[0]);
    let width = xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min);
    (width, curva_document::follows_walls::loop_area(loop_))
}

#[test]
fn a_slab_with_one_courtyard_keeps_the_house_outline_and_leaves_the_courtyard_open() {
    let mut doc = Document::default();
    drawn_house(&mut doc);
    drawn_court(
        &mut doc,
        ["3000,2000", "5000,2000", "5000,4000", "3000,4000"],
    );
    // The Courtyard option, a point inside the courtyard, then Enter ends the points.
    run(
        &mut doc,
        &["slab", "FromWalls", "Courtyard", "", "4000,3000", ""],
    );
    let slabs = objects_of(&doc, curva_architecture::slabs::SLAB_TYPE);
    assert_eq!(slabs.len(), 1, "one slab");
    let slab = &slabs[0];
    let outline = slab
        .inputs
        .get(curva_architecture::slabs::BOUNDARY)
        .expect("an outline");
    let (width, _) = width_and_area(outline);
    assert!(
        (width - 8300.0).abs() < 1e-3,
        "the house's outer face, {width}"
    );
    let hole = slab
        .inputs
        .get(&curva_architecture::slabs::hole(0))
        .expect("the courtyard's hole");
    // The courtyard's inner face: 3000 to 5000 on the centre lines, less 150 mm each side, 1700 mm square.
    assert!(
        (width_and_area(hole).1 - 2.89e6).abs() < 1.0,
        "{}",
        width_and_area(hole).1
    );
    assert!(
        slab.inputs
            .get(&curva_architecture::slabs::hole(1))
            .is_none()
    );
}

#[test]
fn a_slab_with_two_courtyards_has_two_holes_and_a_second_click_in_a_loop_takes_it_away() {
    let mut doc = Document::default();
    drawn_house(&mut doc);
    drawn_court(
        &mut doc,
        ["3000,2000", "5000,2000", "5000,4000", "3000,4000"],
    );
    drawn_court(
        &mut doc,
        ["6000,1000", "7000,1000", "7000,2000", "6000,2000"],
    );
    run(
        &mut doc,
        &[
            "slab",
            "FromWalls",
            "Courtyard",
            "",
            "4000,3000",
            "6500,1500",
            "",
        ],
    );
    let slab = &objects_of(&doc, curva_architecture::slabs::SLAB_TYPE)[0];
    let holes: Vec<f64> = (0usize..)
        .map_while(|n| slab.inputs.get(&curva_architecture::slabs::hole(n)))
        .map(|h| width_and_area(h).1)
        .collect();
    assert_eq!(holes.len(), 2, "two courtyards, two holes");
    assert!((holes[0] - 2.89e6).abs() < 1.0, "{holes:?}");
    assert!((holes[1] - 0.49e6).abs() < 1.0, "{holes:?}");

    // A second typed point in the first courtyard takes it away again.
    let mut again = Document::default();
    drawn_house(&mut again);
    drawn_court(
        &mut again,
        ["3000,2000", "5000,2000", "5000,4000", "3000,4000"],
    );
    run(
        &mut again,
        &[
            "slab",
            "FromWalls",
            "Courtyard",
            "",
            "4000,3000",
            "4000,3000",
            "",
        ],
    );
    let slab = &objects_of(&again, curva_architecture::slabs::SLAB_TYPE)[0];
    assert!(
        slab.inputs
            .get(&curva_architecture::slabs::hole(0))
            .is_none()
    );
}

#[test]
fn a_roof_with_one_courtyard_keeps_its_hole_for_the_eaves_to_shrink_when_built() {
    let mut doc = Document::default();
    drawn_house(&mut doc);
    drawn_court(
        &mut doc,
        ["3000,2000", "5000,2000", "5000,4000", "3000,4000"],
    );
    run(
        &mut doc,
        &[
            "roof",
            "FromWalls",
            "Overhang",
            "500",
            "Courtyard",
            "",
            "4000,3000",
            "",
        ],
    );
    let roofs = objects_of(&doc, curva_architecture::roofs::ROOF_TYPE);
    assert_eq!(roofs.len(), 1, "one roof");
    let hole = roofs[0]
        .inputs
        .get(&curva_architecture::slabs::hole(0))
        .expect("the courtyard's hole");
    // Stored as the walls give it; the 500 mm eaves shrink it to a 700 mm opening when the roof is built.
    assert!(
        (width_and_area(hole).1 - 2.89e6).abs() < 1.0,
        "{}",
        width_and_area(hole).1
    );
}

#[test]
fn a_wall_split_after_a_courtyard_keeps_the_slab_outline_and_the_hole_and_takes_the_piece_into_the_record()
 {
    let mut doc = Document::default();
    drawn_house(&mut doc);
    drawn_court(
        &mut doc,
        ["3000,2000", "5000,2000", "5000,4000", "3000,4000"],
    );
    run(
        &mut doc,
        &["slab", "FromWalls", "Courtyard", "", "4000,3000", ""],
    );
    let east = walls_of(&doc)
        .into_iter()
        .find(|&w| {
            doc.opo_object(w)
                .and_then(|o| o.inputs.get(curva_document::opo::PATH))
                .and_then(|p| p.first().copied())
                == Some([8000.0, 0.0, 0.0])
        })
        .expect("the east wall");
    doc.select(&[east]);
    run(&mut doc, &["wallsplit", "8000,3000"]);
    let slab = &objects_of(&doc, curva_architecture::slabs::SLAB_TYPE)[0];
    let (width, _) = width_and_area(
        slab.inputs
            .get(curva_architecture::slabs::BOUNDARY)
            .expect("an outline"),
    );
    assert!((width - 8300.0).abs() < 1e-3, "{width}");
    let hole = slab
        .inputs
        .get(&curva_architecture::slabs::hole(0))
        .expect("the hole stays");
    assert!((width_and_area(hole).1 - 2.89e6).abs() < 1.0);
    let record = curva_architecture::slab_walls::record_of(&slab.values).expect("a record");
    assert_eq!(
        record.walls.len(),
        5,
        "the far half joins the four walls the slab follows"
    );
}
