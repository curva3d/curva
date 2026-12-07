//! Times a 9-wall, 8-door house (the #973 test) through `walls::build`, cold and warm.
use curva_architecture::walls::{Detail, DoorPlacement, WallSettings, build};
use std::time::Instant;

fn main() {
    let m = |x: f64, y: f64| [x * 1000.0, y * 1000.0, 0.0];
    let runs = vec![
        vec![
            m(0.0, 0.0),
            m(12.0, 0.0),
            m(12.0, 9.0),
            m(0.0, 9.0),
            m(0.0, 0.0),
        ],
        vec![m(5.0, 0.0), m(5.0, 9.0)],
        vec![m(0.0, 4.5), m(5.0, 4.5)],
        vec![m(5.0, 5.0), m(12.0, 5.0)],
        vec![m(8.5, 5.0), m(8.5, 9.0)],
        vec![m(8.5, 0.0), m(8.5, 5.0)],
    ];
    let doors: Vec<DoorPlacement> = [
        (0, 2500.0),
        (4, 2000.0),
        (4, 6500.0),
        (5, 2500.0),
        (6, 1500.0),
        (7, 2000.0),
        (8, 2000.0),
        (2, 3000.0),
    ]
    .into_iter()
    .map(|(wall, at)| DoorPlacement {
        wall,
        at,
        ..DoorPlacement::default()
    })
    .collect();
    for run in ["cold", "warm"] {
        let t = Instant::now();
        let built = build(&runs, &doors, &WallSettings::default(), Detail::Medium).expect("builds");
        println!(
            "{run}: {:.0} ms, {:?}",
            t.elapsed().as_secs_f64() * 1000.0,
            built.report
        );
    }
}
