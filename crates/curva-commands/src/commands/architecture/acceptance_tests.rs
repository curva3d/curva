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

// Solids a wall keeps (AddSolids, SubtractSolids): hand-worked in mm. The wall is 8000 long, 300 thick
// on its centre line (y from -150 to 150) and 3000 high, so 7.2e9 mm³.

/// A wall of 8000 mm on the x axis from `start`, 300 thick and 3000 high, drawn by typed lines.
fn plain_wall_at(doc: &mut Document, start: f64) -> u64 {
    doc.set_unit(curva_document::Unit::Millimetres, false);
    let from = format!("{},0", start);
    let to = format!("{},0", start + 8000.0);
    run(
        doc,
        &["wall", "Thickness", "300", "height", "3000", &from, &to, ""],
    );
    walls_of(doc)[0]
}

/// The bodies a wall's built shapes are made of.
fn built_bodies(doc: &Document, wall: u64) -> Vec<curva_kernel::Body> {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == wall)
        .and_then(|o| o.shape.as_instance())
        .map(|i| {
            doc.instance_shapes(&i)
                .iter()
                .filter_map(|(s, _)| s.body().cloned())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn an_added_solid_that_sticks_out_of_the_wall_top_adds_its_part_above_it() {
    let mut doc = Document::default();
    let wall = plain_wall_at(&mut doc, 0.0);
    // 1000 × 100 × 600 starting 100 below the top: 500 mm of it sticks out, 1000 × 100 × 500 = 5e7 mm³.
    let block =
        curva_kernel::Body::cuboid([1000.0, -50.0, 2900.0], [1000.0, 100.0, 600.0]).unwrap();
    doc.set_solids(
        wall,
        curva_document::Recipe::solids(vec![curva_document::LoftInput::Solid {
            role: curva_document::SolidRole::Added,
            body: block,
        }]),
    );
    assert!(
        (volume(&doc, wall) - 7.25e9).abs() < 5e5,
        "{}",
        volume(&doc, wall)
    );
}

#[test]
fn a_cut_right_through_the_wall_leaves_two_pieces_with_the_hole_taken_out() {
    let mut doc = Document::default();
    let wall = plain_wall_at(&mut doc, 0.0);
    // 500 mm wide in x, through the whole thickness and height: 500 × 300 × 3000 = 4.5e8 mm³ out.
    let slot =
        curva_kernel::Body::cuboid([3000.0, -500.0, -100.0], [500.0, 1000.0, 3200.0]).unwrap();
    doc.set_solids(
        wall,
        curva_document::Recipe::solids(vec![curva_document::LoftInput::Solid {
            role: curva_document::SolidRole::Cut,
            body: slot,
        }]),
    );
    assert!(
        (volume(&doc, wall) - 6.75e9).abs() < 5e5,
        "{}",
        volume(&doc, wall)
    );
    assert_eq!(built_bodies(&doc, wall).len(), 2, "the wall is two pieces");
}

#[test]
fn a_wall_moved_after_a_solid_was_added_takes_the_solid_with_it() {
    let mut doc = Document::default();
    let wall = plain_wall_at(&mut doc, 0.0);
    let block =
        curva_kernel::Body::cuboid([1000.0, -50.0, 2900.0], [1000.0, 100.0, 600.0]).unwrap();
    doc.set_solids(
        wall,
        curva_document::Recipe::solids(vec![curva_document::LoftInput::Solid {
            role: curva_document::SolidRole::Added,
            body: block,
        }]),
    );
    doc.translate(&[wall], [2000.0, 0.0, 0.0]);
    assert!(
        (volume(&doc, wall) - 7.25e9).abs() < 5e5,
        "{}",
        volume(&doc, wall)
    );
    // The kept solid moved 2000 mm: its least x is now 3000.
    let kept = doc.recipe_of(wall).expect("a record");
    let curva_document::LoftInput::Solid { body, .. } = &kept.inputs()[0] else {
        panic!("a solid is kept");
    };
    let (least, _) = body.bounds().unwrap();
    assert!((least[0] - 3000.0).abs() < 1e-6, "{}", least[0]);
}

#[test]
fn a_far_wall_keeps_its_solid_volume_as_a_near_one_does() {
    let mut doc = Document::default();
    let wall = plain_wall_at(&mut doc, 1_000_000.0);
    let block =
        curva_kernel::Body::cuboid([1_001_000.0, -50.0, 2900.0], [1000.0, 100.0, 600.0]).unwrap();
    doc.set_solids(
        wall,
        curva_document::Recipe::solids(vec![curva_document::LoftInput::Solid {
            role: curva_document::SolidRole::Added,
            body: block,
        }]),
    );
    assert!(
        (volume(&doc, wall) - 7.25e9).abs() < 5e5,
        "{}",
        volume(&doc, wall)
    );
}

#[test]
fn a_solid_kept_by_a_wall_survives_save_and_reopen() {
    let mut doc = Document::default();
    let wall = plain_wall_at(&mut doc, 0.0);
    let slot =
        curva_kernel::Body::cuboid([3000.0, -500.0, -100.0], [500.0, 1000.0, 3200.0]).unwrap();
    doc.set_solids(
        wall,
        curva_document::Recipe::solids(vec![curva_document::LoftInput::Solid {
            role: curva_document::SolidRole::Cut,
            body: slot,
        }]),
    );
    let folder = std::env::temp_dir().join(format!("curva-solids-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("solids.curva");
    doc.save(&file).unwrap();
    let reopened = Document::open(&file).unwrap();
    let back = walls_of(&reopened)[0];
    assert!(
        (volume(&reopened, back) - 6.75e9).abs() < 5e5,
        "{}",
        volume(&reopened, back)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn undoing_the_solid_brings_the_plain_wall_back() {
    let mut doc = Document::default();
    let wall = plain_wall_at(&mut doc, 0.0);
    let block =
        curva_kernel::Body::cuboid([1000.0, -50.0, 2900.0], [1000.0, 100.0, 600.0]).unwrap();
    doc.set_solids(
        wall,
        curva_document::Recipe::solids(vec![curva_document::LoftInput::Solid {
            role: curva_document::SolidRole::Added,
            body: block,
        }]),
    );
    assert!(doc.undo());
    assert!(
        (volume(&doc, wall) - 7.2e9).abs() < 5e5,
        "{}",
        volume(&doc, wall)
    );
}
