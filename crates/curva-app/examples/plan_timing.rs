//! Timing runs of the kept plan, by hand. Not part of the test suite: they print times and check
//! each kept plan against the full one. The correctness of the kept plan is checked by an ordinary
//! test in curva-app (`a_small_house_keeps_what_a_full_run_gives`).
//!
//! Run: `cargo run --release -p curva-app --example plan_timing`

use curva_document::Document;

fn main() {
    time_building(5, 25, 10);
    time_building(1, 10, 10);
}

/// Times the full plan and the kept plan of `doc`, checks they are the same object by object,
/// and returns how many objects have a plan.
fn time_plans(
    doc: &Document,
    keeper: &mut curva_document::shape_store::ShapeKeeper<(
        u128,
        Option<curva_viewport::print::plan::Placed>,
    )>,
    label: &str,
) -> usize {
    use curva_document::shape_store::Viewpoint;
    use curva_viewport::print::plan::{
        placed_sheet, placed_sheet_kept, record_phases, take_phases,
    };
    let state = doc.state();
    let objects: Vec<&curva_document::Object> = state
        .objects
        .iter()
        .filter(|o| o.space.is_none())
        .map(|o| o.as_ref())
        .collect();
    let keep = |_: &[[f64; 3]]| true;
    let started = std::time::Instant::now();
    let full = placed_sheet(state, None, &objects, &keep);
    let full_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!("{label}: full run done in {full_ms:.0} ms");
    let started = std::time::Instant::now();
    record_phases(true);
    let kept = placed_sheet_kept(keeper, Viewpoint::plan(0.0), state, &objects, &keep);
    let kept_ms = started.elapsed().as_secs_f64() * 1000.0;
    for (name, ms) in take_phases() {
        println!("{label}:   {name}: {ms:.1}");
    }
    record_phases(false);
    for (index, (a, b)) in kept.iter().zip(&full).enumerate() {
        assert_eq!(
            format!("{a:?}"),
            format!("{b:?}"),
            "{label}: object {index} differs"
        );
    }
    println!("{label}: full {full_ms:.0} ms, kept {kept_ms:.0} ms");
    full.iter().filter(|plan| plan.is_some()).count()
}

/// A building of about 5,000 walls, with doors, windows and slabs over five levels, as 1,250 separate rooms of four walls, timed for
/// the kept plan. Prints the full plan and the kept plan at each step: fresh, read again with
/// nothing changed, after one wall moves, and after one door moves. Each step is checked
/// against the full plan; there are no time limits. Estimates the store's memory at the end.
/// Run: `cargo test --release -p curva-app kept_plan_timing -- --ignored --nocapture`.
#[test]
#[ignore = "a timing run: release build, --ignored --nocapture"]
fn kept_plan_timing_on_a_building_of_five_thousand_walls() {
    time_building(5, 25, 10);
}

#[test]
#[ignore = "a timing run: release build, --ignored --nocapture"]
fn kept_plan_timing_on_a_building_of_100_rooms() {
    time_building(1, 10, 10);
}

/// The timing building: `levels_count` levels, each with `rows` by `columns` separate rooms.
fn time_building(levels_count: usize, columns: usize, rows: usize) {
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_architecture::windows::WINDOW_TYPE;
    use curva_document::levels::OnLevel;
    use curva_document::opo::{BOUNDARY, Host, OpoObject, PATH};
    use curva_document::shape_store::ShapeKeeper;
    let mut doc = Document::default();
    doc.set_opo_builder(Some(curva_architecture::builder::rebuild));
    let mut levels = Vec::new();
    for storey in 0..levels_count {
        let name = format!("Level {storey}");
        levels.push(
            doc.add_level(&name, storey as f64 * 3000.0)
                .expect("a level"),
        );
    }
    // Each level: 250 rooms in a 25 by 10 grid, each room four walls, 4 m square, 200 mm from the
    // next. Five levels: 1,250 rooms and 5,000 walls, no group of walls larger than one room.
    let mut walls = Vec::new();
    let mut doors = Vec::new();
    let mut windows = 0;
    for (storey, &level) in levels.iter().enumerate() {
        let z = storey as f64 * 3000.0;
        for row in 0..rows {
            for column in 0..columns {
                let (x, y) = (column as f64 * 4200.0, row as f64 * 4200.0);
                let (x1, y1) = (x + 4000.0, y + 4000.0);
                for path in [
                    vec![[x, y, z], [x1, y, z]],
                    vec![[x1, y, z], [x1, y1, z]],
                    vec![[x1, y1, z], [x, y1, z]],
                    vec![[x, y1, z], [x, y, z]],
                ] {
                    let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, path);
                    wall.level = Some(OnLevel {
                        id: level,
                        reaches_above: false,
                    });
                    let id = doc.add_opo(wall);
                    if walls.len() % 10 == 5 {
                        doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(id, 1000.0)));
                        windows += 1;
                    }
                    if walls.len() % 20 == 3 {
                        let door =
                            doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(id, 1500.0)));
                        doors.push((door, id));
                    }
                    walls.push(id);
                }
            }
        }
        let outline = vec![
            [0.0, 0.0, z],
            [100_000.0, 0.0, z],
            [100_000.0, 100_000.0, z],
            [0.0, 100_000.0, z],
        ];
        let mut slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, outline);
        slab.level = Some(OnLevel {
            id: level,
            reaches_above: false,
        });
        doc.add_opo(slab);
    }
    let started = std::time::Instant::now();
    doc.refresh_history();
    println!(
        "building: {} walls, {} doors, {} windows; built in {:.0} ms",
        walls.len(),
        doors.len(),
        windows,
        started.elapsed().as_secs_f64() * 1000.0
    );

    let mut keeper = ShapeKeeper::new(1000.0);
    let planned = time_plans(&doc, &mut keeper, "fresh");
    assert!(planned > 0, "the building must have plans to compare");
    time_plans(&doc, &mut keeper, "read again, nothing changed");

    let moved_wall = walls[7];
    doc.edit_opo(moved_wall, |o| {
        o.inputs.insert(
            PATH.to_owned(),
            vec![[500.0, 500.0, 0.0], [4500.0, 500.0, 0.0]],
        );
    });
    doc.refresh_history();
    time_plans(&doc, &mut keeper, "after one wall moves");

    let (moved_door, host) = doors[0];
    doc.edit_opo(moved_door, |o| o.host = Some(Host::new(host, 2600.0)));
    doc.refresh_history();
    time_plans(&doc, &mut keeper, "after one door moves");

    // A fingerprint is 16 bytes; a placed plan is estimated from its debug text, measured here only.
    let bytes = keeper
        .held_bytes(|(_, placed)| 16 + placed.as_ref().map_or(0, |plan| format!("{plan:?}").len()));
    println!(
        "store: {} kept results, about {:.1} MB",
        keeper.entry_count(),
        bytes as f64 / 1.0e6
    );
}
