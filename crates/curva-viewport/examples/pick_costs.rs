//! Times choosing by box and by boundary over a scene like the benchmark's *Large*, seen whole
//! from the top, as `docs/performance.md` records it: 40,000 circles, 10,000 splines, 10,000
//! solids that are copies of 100 shapes, and 2,000 instances of a tree block.
//!
//! Run with `cargo run --release -p curva-viewport --example pick_costs`.

use curva_document::{Document, blocks::moved_by};
use curva_kernel::{Body, Curve};
use curva_viewport::{Outlines, StandardView, Style};
use std::time::Instant;

/// Where the `index`th of `count` things stands on a square grid `spacing` apart, from `start`.
fn grid(index: usize, count: usize, spacing: f64, start: [f64; 2]) -> [f64; 3] {
    let side = (count as f64).sqrt().ceil() as usize;
    [
        start[0] + (index % side) as f64 * spacing,
        start[1] + (index / side) as f64 * spacing,
        0.0,
    ]
}

/// The looks timed: in Wireframe a crossing takes only what its edges cross, in Shaded the
/// faces it reaches as well, which costs more.
fn looks() -> [(&'static str, Style); 2] {
    [
        ("Wireframe", Style::wireframe()),
        ("Shaded", Style::shaded()),
    ]
}

fn main() {
    let mut doc = Document::default();
    for i in 0..40_000 {
        doc.add(Curve::circle(grid(i, 40_000, 12.0, [0.0, 0.0]), 5.0).unwrap());
    }
    for i in 0..10_000 {
        let [x, y, z] = grid(i, 10_000, 24.0, [2400.0, 0.0]);
        let wave = (0..5_u8)
            .map(|k| {
                let up = if k % 2 == 0 { 0.0 } else { 5.0 };
                [x - 5.0 + 2.5 * f64::from(k), y + up, z]
            })
            .collect();
        doc.add(Curve::interpolated(wave, false).unwrap());
    }
    let shapes: Vec<Body> = (0..100)
        .map(|k| {
            let step = f64::from(k % 10) / 10.0;
            let height = 12.0 * (0.5 + 2.0 * step);
            if k % 2 == 0 {
                let base = Curve::circle([0.0; 3], 5.0 * (0.4 + 0.6 * step)).unwrap();
                Body::extruded(&[base], [0.0, 0.0, 1.0], height, true).unwrap()
            } else {
                let side = 10.0 * (0.4 + 0.6 * step);
                Body::cuboid([-side / 2.0, -side / 2.0, 0.0], [side, side, height]).unwrap()
            }
        })
        .collect();
    for i in 0..10_000 {
        doc.add_body(shapes[i % 100].translated(grid(i, 10_000, 24.0, [0.0, 2400.0])));
    }
    let trunk = Body::extruded(
        &[Curve::circle([0.0; 3], 1.5).unwrap()],
        [0.0, 0.0, 1.0],
        30.0,
        true,
    )
    .unwrap();
    let crown = Body::sphere([0.0, 0.0, 40.0], 12.0).unwrap();
    let parts = [doc.add_body(trunk), doc.add_body(crown)];
    let (tree, first) = doc.define_block("Tree".to_owned(), [0.0; 3], &parts);
    doc.remove(&[first]);
    for i in 0..2_000 {
        doc.insert_block(tree, moved_by(grid(i, 2_000, 40.0, [2400.0, 2400.0])));
    }
    let started = Instant::now();
    let outlines = Outlines::of(doc.state());
    println!("scene drawn in {:.1} s", started.elapsed().as_secs_f64());
    let (low, high) = outlines.bounds().expect("a scene to look at");
    let mut camera = StandardView::Top.camera();
    camera.frame(low, high);
    let size = [1920.0, 1080.0];
    let middle = [960.0, 540.0];
    let around = |half: f64| {
        (
            [middle[0] - half, middle[1] - half],
            [middle[0] + half, middle[1] + half],
        )
    };
    for (name, (a, b)) in [
        ("a 100-pixel box", around(50.0)),
        ("a box round everything", ([0.0, 0.0], size)),
    ] {
        for (kind, from, to) in [("window", a, b), ("crossing", b, a)] {
            for (look, style) in looks() {
                let started = Instant::now();
                let chosen = outlines.in_box(&camera, from, to, size, &style);
                println!(
                    "{kind} {name}, {look}: {} objects in {:.1} ms",
                    chosen.len(),
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
    }
    // A boundary of 40 corners round the middle, bending in and out.
    let star = |reach: f64| -> Vec<[f64; 2]> {
        (0..40)
            .map(|k| {
                let angle = f64::from(k) * std::f64::consts::TAU / 40.0;
                let r = reach * if k % 2 == 0 { 1.0 } else { 0.6 };
                [middle[0] + r * angle.cos(), middle[1] + r * angle.sin()]
            })
            .collect()
    };
    for (name, polygon) in [
        ("a 100-pixel boundary", star(50.0)),
        ("a boundary round most of the view", star(520.0)),
    ] {
        for window in [true, false] {
            for (look, style) in looks() {
                let started = Instant::now();
                let chosen = outlines.in_polygon(&camera, &polygon, window, 1.0, size, &style);
                let kind = if window { "window" } else { "crossing" };
                println!(
                    "{kind} {name}, {look}: {} objects in {:.1} ms",
                    chosen.len(),
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
    }
}
