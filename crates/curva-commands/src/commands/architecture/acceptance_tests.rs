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

#[cfg(test)]
mod quantity_tests {
    use super::*;
    use curva_document::opo::PATH;
    use curva_document::quantities::walls::{opening_area_m2, openings_area_m2, wall_figures};

    #[test]
    fn a_walls_net_area_takes_away_its_door_and_its_window() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "6000,0", ""]);
        run(&mut doc, &["door", "1500,0"]);
        run(&mut doc, &["window", "3500,300"]);
        let wall = walls_of(&doc)[0];
        let openings: Vec<f64> = doc
            .hosted_by(wall)
            .into_iter()
            .filter_map(|id| doc.opo_object(id))
            .filter_map(opening_area_m2)
            .collect();
        assert_eq!(openings.len(), 2, "a door and a window, both sized");
        let taken: f64 = openings.iter().sum();
        assert!(taken > 0.0);
        assert!((openings_area_m2(&doc, wall) - taken).abs() < 1e-9);

        let path = doc
            .opo_object(wall)
            .and_then(|o| o.inputs.get(PATH))
            .expect("the wall's path")
            .clone();
        let millimetres = doc.state().unit.millimetres();
        let figures = wall_figures(&path, 3.0, millimetres, openings_area_m2(&doc, wall));
        assert!(
            (figures.gross_m2 - 18.0).abs() < 1e-6,
            "6 m by 3 m, {figures:?}"
        );
        assert!(
            (figures.net_m2 - (18.0 - taken)).abs() < 1e-6,
            "{figures:?}"
        );
        assert!(figures.net_m2 < figures.gross_m2);
    }
}
