//! Times snapping over big meshes, kind by kind, as `docs/performance.md` records it (#867): the
//! cursor over 16 mesh rings of 980,000 triangles, as the benchmark's *meshes* scene has them.
//!
//! Run with `cargo run --release -p curva-viewport --example snap_costs`.

use curva_document::{Document, Shape};
use curva_viewport::{Camera, Outlines, SnapSet, StandardView};
use std::time::Instant;

fn main() {
    let rings = std::env::args()
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or(16);
    let mut doc = Document::default();
    for i in 0..rings {
        let frame = curva_mesh::Frame {
            origin: [f64::from(i % 4) * 120.0, f64::from(i / 4) * 120.0, 0.0],
            ..curva_mesh::Frame::world()
        };
        let ring = curva_mesh::Mesh::mesh_torus(&frame, 40.0, 12.0, (350, 1400));
        doc.add_shape(Shape::Mesh(ring));
    }
    let outlines = Outlines::of(doc.state());
    let (low, high) = outlines.bounds().expect("rings to look at");
    let mut camera = StandardView::Perspective.camera();
    camera.frame(low, high);
    let none = SnapSet {
        end: false,
        mid: false,
        center: false,
        intersection: false,
        perpendicular: false,
        point: false,
        ..SnapSet::default()
    };
    let only = |change: fn(&mut SnapSet)| {
        let mut set = none;
        change(&mut set);
        set
    };
    let sets = [
        ("no kind", none),
        ("End", only(|s| s.end = true)),
        ("Vertex", only(|s| s.vertex = true)),
        ("Near", only(|s| s.near = true)),
        ("Int", only(|s| s.intersection = true)),
        ("Perp", only(|s| s.perpendicular = true)),
        ("the kinds on at first", SnapSet::default()),
        (
            "those and Near",
            SnapSet {
                near: true,
                ..SnapSet::default()
            },
        ),
    ];
    // Builds the trees first, so they are not in the times.
    let size = [800.0, 600.0];
    let _ = outlines.snap(&camera, [400.0, 300.0], size, &sets[6].1, Some([0.0; 3]));
    // Between the rings, near their rims, as the benchmark's cursor is; then on a ring.
    let ring = camera
        .project([280.0, 120.0, 12.0], size)
        .expect("a ring in view");
    for (place, cursor) in [("between rings", [400.0, 300.0]), ("on a ring", ring)] {
        println!("{place}:");
        time_all(&outlines, &camera, cursor, &sets);
    }
}

/// Times each of `sets` with the cursor at `cursor`, the view turning a little each time.
fn time_all(outlines: &Outlines, camera: &Camera, cursor: [f64; 2], sets: &[(&str, SnapSet)]) {
    let size = [800.0, 600.0];
    for (name, set) in sets {
        let (mut total, mut slowest, mut found, mut sum) = (0.0, 0.0_f64, 0, 0.0);
        let (mut spin, rounds) = (*camera, 60);
        for _ in 0..rounds {
            spin.orbit(4.0, 0.0);
            let start = Instant::now();
            let hit = outlines.snap(&spin, cursor, size, set, Some([0.0; 3]));
            let took = start.elapsed().as_secs_f64() * 1000.0;
            total += took;
            slowest = slowest.max(took);
            if let Some(hit) = hit {
                found += 1;
                sum += hit.point.iter().sum::<f64>() * f64::from(found);
            }
        }
        // `sum` tells whether the answers are the same before and after a change.
        println!(
            "{name}: {:.2} ms a snap, {slowest:.2} ms the slowest; {found} of {rounds} found, sum {sum:.6}",
            total / f64::from(rounds)
        );
    }
}
