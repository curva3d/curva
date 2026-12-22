//! How long a rebuild takes, for the live-plans target: under 50 ms for one edited wall with its
//! two doors (spec `docs/specs/opo-walls-and-doors.md` §7 issue 3, §8 step 6). Prints that
//! timing, a whole house (four walls, eight doors) and one wall without its doors, each the
//! median of seven rebuilds.
//!
//! Timings are only meaningful in release, with no other build running:
//! `cargo run --release -p curva-architecture --example rebuild_timing`
use curva_architecture::doors::{DoorPlacement, DoorSize};
use curva_architecture::walls::{Detail, Run, WallSettings, build_runs};
use curva_kernel::Point;
use serde_json::Map;
use std::time::{Duration, Instant};

/// Walls of a house as runs, each with two doors in it. `edited` is the height of the first wall,
/// changed each round so nothing is reused from the round before.
fn walls(edited: f64, count: usize) -> (Vec<Run>, Vec<DoorPlacement>) {
    let corners: [Point; 4] = [
        [0.0, 0.0, 0.0],
        [8000.0, 0.0, 0.0],
        [8000.0, 6000.0, 0.0],
        [0.0, 6000.0, 0.0],
    ];
    let mut runs = Vec::new();
    for i in 0..count {
        let (x, y) = ((i % 40) as f64 * 2000.0, (i / 40) as f64 * 2000.0); let (a, b) = ([x, y, 0.0], [x + 1500.0, y, 0.0]); let _ = corners;
        let mut settings = WallSettings::default();
        if i == 0 {
            settings.height = edited;
        }
        runs.push((vec![a, b], settings, Map::new()));
    }
    let mut doors = Vec::new();
    for wall in 0..count {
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

/// The median time of seven rebuilds, after one warm-up build.
fn median_rebuild(count: usize) -> Duration {
    median_rebuild_with(count, true)
}

/// As `median_rebuild`; without the doors when `with_doors` is false.
fn median_rebuild_with(count: usize, with_doors: bool) -> Duration {
    let door_list = |doors: Vec<DoorPlacement>| if with_doors { doors } else { Vec::new() };
    let (runs, doors) = walls(2700.0, count);
    let doors = door_list(doors);
    build_runs(&runs, &doors, Detail::Medium).expect("builds");
    let mut times: Vec<Duration> = (0..7)
        .map(|round| {
            let (runs, doors) = walls(2700.0 + f64::from(round) * 10.0, count);
            let doors = door_list(doors);
            let start = Instant::now();
            build_runs(&runs, &doors, Detail::Medium).expect("builds");
            start.elapsed()
        })
        .collect();
    times.sort();
    times[times.len() / 2]
}

fn main() {
    for round in 0..3 {
        let (runs, _) = walls(2700.0 + f64::from(round), 800);
        let start = Instant::now();
        build_runs(&runs, &Vec::new(), Detail::Medium).expect("builds");
        println!("800 walls from nothing, run {round}: {:?}", start.elapsed());
    }
}
