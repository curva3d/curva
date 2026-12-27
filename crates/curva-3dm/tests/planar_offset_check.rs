//! Compares the plane-by-plane offset with the engine's offset on every flat closed solid in the
//! sample files and on three made shapes. For each solid, the offset is taken out and in by 1 %
//! and 10 % of its smallest side. Where both finish, the face, edge and corner counts and the
//! volume must agree. Prints each comparison: `cargo test -p curva-3dm --test planar_offset_check -- --nocapture`.

use curva_document::Shape;
use curva_kernel::{Body, Curve};
use std::path::{Path, PathBuf};

fn sample_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sample_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "3dm") {
            out.push(path);
        }
    }
}

fn made_shapes() -> Vec<(String, Body)> {
    let t = [
        [0.0, 0.0, 0.0],
        [30.0, 0.0, 0.0],
        [30.0, 10.0, 0.0],
        [20.0, 10.0, 0.0],
        [20.0, 30.0, 0.0],
        [10.0, 30.0, 0.0],
        [10.0, 10.0, 0.0],
        [0.0, 10.0, 0.0],
    ];
    let t_block = Body::extruded(
        &[Curve::polyline(t.to_vec(), true).unwrap()],
        [0.0, 0.0, 1.0],
        5.0,
        true,
    )
    .unwrap();

    // A wall in the XZ plane, 12 m long and 3 m high, with a window hole, 0.3 m thick along Y.
    let outer = [
        [0.0, 0.0, 0.0],
        [12.0, 0.0, 0.0],
        [12.0, 0.0, 3.0],
        [0.0, 0.0, 3.0],
    ];
    let hole = [
        [4.0, 0.0, 1.0],
        [7.0, 0.0, 1.0],
        [7.0, 0.0, 2.5],
        [4.0, 0.0, 2.5],
    ];
    let wall = Body::extruded(
        &[
            Curve::polyline(outer.to_vec(), true).unwrap(),
            Curve::polyline(hole.to_vec(), true).unwrap(),
        ],
        [0.0, 1.0, 0.0],
        0.3,
        true,
    )
    .unwrap();

    // A stair-like block: 20 steps of 0.3 m run and 0.18 m rise, 2 m wide.
    let mut stairs = vec![[0.0, 0.0, 0.0]];
    for i in 0..20 {
        let rise = (i + 1) as f64 * 0.18;
        stairs.push([i as f64 * 0.3, 0.0, rise]);
        stairs.push([(i + 1) as f64 * 0.3, 0.0, rise]);
    }
    stairs.push([6.0, 0.0, 0.0]);
    let block = Body::extruded(
        &[Curve::polyline(stairs, true).unwrap()],
        [0.0, 1.0, 0.0],
        2.0,
        true,
    )
    .unwrap();

    vec![
        ("made: T-shaped block".to_owned(), t_block),
        ("made: wall with a window hole".to_owned(), wall),
        ("made: stair-like block, 20 steps".to_owned(), block),
    ]
}

/// Every flat closed solid in the sample files, with where it came from.
fn solids() -> Vec<(String, Body)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    sample_files(&root.join("crates"), &mut files);
    sample_files(&root.join("docs"), &mut files);
    files.sort();
    let mut found = Vec::new();
    for file in files {
        let Ok((doc, _)) = curva_3dm::format::open_file(&file) else {
            continue;
        };
        for object in &doc.state().objects {
            if let Shape::Body(body) = &object.shape {
                let name = format!("{} #{}", file.display(), object.id);
                found.push((name, body.clone()));
            }
        }
    }
    found.extend(made_shapes());
    found
}

#[test]
fn flat_offsets_match_the_engine() {
    let mut flat = 0;
    let mut compared = 0;
    let mut engine_only = 0;
    let mut mismatches = Vec::new();
    for (name, body) in solids() {
        let Ok(bounds) = body.bounds() else {
            continue;
        };
        let smallest = (0..3)
            .map(|k| bounds.1[k] - bounds.0[k])
            .fold(f64::MAX, f64::min);
        if smallest.is_nan() || smallest <= 0.0 {
            continue;
        }
        for fraction in [0.01, 0.10] {
            for sign in [1.0, -1.0] {
                let distance = sign * fraction * smallest;
                let Some(moved) = body.offset_flat(distance) else {
                    engine_only += 1;
                    continue;
                };
                flat += 1;
                let Ok(theirs) = body.offset_by_engine(distance, false) else {
                    println!("engine refused, planar made it: {name} at {distance:.4}");
                    continue;
                };
                compared += 1;
                let (a, b) = (moved.counts().unwrap(), theirs.counts().unwrap());
                let (va, vb) = (moved.volume().unwrap(), theirs.volume().unwrap());
                let same = a == b && (va - vb).abs() <= 1e-6 * vb.abs().max(1.0);
                println!(
                    "{} {name} at {distance:+.4}: faces/edges/corners {a:?} vs {b:?}, volume {va:.6} vs {vb:.6}",
                    if same { "same" } else { "DIFFERS" }
                );
                if !same {
                    mismatches.push(format!("{name} at {distance:+.4}"));
                }
            }
        }
    }
    println!(
        "flat offsets made: {flat}; compared with the engine: {compared}; \
         not flat (engine only): {engine_only}; differences: {}",
        mismatches.len()
    );
    assert!(mismatches.is_empty(), "differences: {mismatches:#?}");
}
