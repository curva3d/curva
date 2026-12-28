//! Writes the sample building to a file, for IFClite's read-back check (see #1064).
//! Usage: `cargo run -p curva-ifc --example write_sample -- <out.ifc>`.

use curva_ifc::{Building, Opening, Wall, reference_view};

fn main() {
    let Some(out) = std::env::args().nth(1) else {
        eprintln!("usage: write_sample <out.ifc>");
        std::process::exit(2);
    };
    let building = Building {
        name: "Test building".into(),
        storey: "Ground floor".into(),
        time_stamp: "2026-12-13T00:00:00".into(),
        walls: vec![Wall {
            name: "Wall".into(),
            type_name: "Wall".into(),
            start: [0.0, 0.0],
            end: [5000.0, 0.0],
            base: 0.0,
            height: 2700.0,
            thickness: 230.0,
            is_external: Some(true),
            footprint: None,
            faces: None,
            layers: Vec::new(),
            load_bearing: None,
            layer_offset: None,
            openings: vec![Opening {
                along: 2050.0,
                width: 900.0,
                sill: 0.0,
                height: 2100.0,
                door: Some("Door".into()),
                hinge_left: true,
                operation: None,
                window: None,
            }],
        }],
    };
    if let Err(error) = std::fs::write(&out, reference_view(&building)) {
        eprintln!("cannot write {out}: {error}");
        std::process::exit(1);
    }
}
