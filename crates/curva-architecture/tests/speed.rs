//! How long a rebuild takes for a house-sized model, with and without the speed work (spec
//! `docs/specs/opo-walls-and-doors.md` §7 issue 3, §8 step 6). The live-plans target is under 50 ms
//! for one edited wall. Run with `--ignored --nocapture` to see the timings: they are measured on the
//! debug build the workspace tests use, so they are a comparison, not the release figure.

use curva_architecture::doors::{DoorPlacement, DoorSize};
use curva_architecture::walls::{Detail, Run, WallSettings, build_runs};
use curva_kernel::Point;
use serde_json::Map;
use std::time::{Duration, Instant};

/// Four walls round an 8 m by 6 m room, two doors in each, as a house has.
fn house(edited_height: f64) -> (Vec<Run>, Vec<DoorPlacement>) {
    let corners: [Point; 4] = [
        [0.0, 0.0, 0.0],
        [8000.0, 0.0, 0.0],
        [8000.0, 6000.0, 0.0],
        [0.0, 6000.0, 0.0],
    ];
    let mut runs = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let mut settings = WallSettings::default();
        if i == 0 {
            settings.height = edited_height;
        }
        runs.push((vec![a, b], settings, Map::new()));
    }
    let mut doors = Vec::new();
    for wall in 0..4 {
        for at in [1500.0, 5000.0] {
            doors.push(DoorPlacement {
                wall,
                at,
                hinge_flipped: false,
                swing_flipped: false,
                size: DoorSize::default(),
            });
        }
    }
    (runs, doors)
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

#[test]
#[ignore = "a timing; run with --ignored --nocapture"]
fn one_edited_wall_of_a_house_rebuilds_in_under_50_ms() {
    // Warm the wall type and any caches once, so the timings are the rebuild itself.
    let (runs, doors) = house(2700.0);
    build_runs(&runs, &doors, Detail::Medium).expect("builds");
    let mut times = Vec::new();
    for round in 0..7 {
        // Each round edits the first wall's height, so nothing is reused from the round before.
        let (runs, doors) = house(2700.0 + f64::from(round) * 10.0);
        let start = Instant::now();
        build_runs(&runs, &doors, Detail::Medium).expect("builds");
        times.push(start.elapsed());
    }
    let typical = median(times);
    println!("house rebuild after one wall edit (median of 7, debug build): {typical:?}");
    assert!(
        typical < Duration::from_millis(50),
        "{typical:?} is over the 50 ms target"
    );
}
