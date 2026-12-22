//! One document build of 800 walls from nothing, a 20 by 20 lattice of 3 m walls, for the
//! batching and sewing timings. Run in release with `CURVA_REBUILD_TIMING=1` to get the counts of
//! batches, kept and neighbour walls, and halved batches (printed to stderr):
//! `cargo run --release -p curva-architecture --example wall_800`
use curva_architecture::builder::rebuild;
use curva_architecture::walls::{WALL_TYPE, WallSettings};
use curva_architecture::doors::DOOR_TYPE;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_document::{Document, Unit};
use curva_kernel::Point;
use std::time::Instant;

fn main() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let n = 20;
    let s = 3000.0;
    let mut count = 0;
    let mut doors = 0;
    for r in 0..n {
        for c in 0..n {
            let (x, y) = (f64::from(c) * s, f64::from(r) * s);
            let segments: [[Point; 2]; 2] = [
                [[x, y, 0.0], [x + s, y, 0.0]],
                [[x, y, 0.0], [x, y + s, 0.0]],
            ];
            for path in segments {
                let mut object = OpoObject::new(WALL_TYPE).with_input(PATH, path.to_vec());
                object.values = WallSettings::default().values();
                let wall = doc.add_opo(object);
                // With CURVA_DOORS set, a door in every second wall, as in a real building.
                if std::env::var_os("CURVA_DOORS").is_some() && count % 2 == 0 {
                    doors += 1;
                    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1500.0)));
                }
                count += 1;
            }
        }
    }
    println!("walls: {count}, doors: {doors}");
    let start = Instant::now();
    doc.refresh_history();
    println!("document build from nothing: {:?}", start.elapsed());
}
