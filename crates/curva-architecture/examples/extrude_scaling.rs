//! How plain extrusions scale with threads: 800 plain walls (4 m by 0.23 m by 2.7 m, each moved
//! apart) extruded with 1, 2 and 4 threads, each thread on its own engine as the wall build does,
//! and one extrusion timed alone for each of the cuboid and the extrusion.
//! `cargo run --release -p curva-architecture --example extrude_scaling`
use curva_kernel::{Body, Curve, parallel::on_own_engine};
use opo_engine::Loop;
use std::time::Instant;

fn wall(k: usize) -> Curve {
    let x = (k % 40) as f64 * 5.0;
    let y = (k / 40) as f64 * 5.0;
    let loop_ = Loop::polygon(&[
        [x, y, 0.0],
        [x + 4.0, y, 0.0],
        [x + 4.0, y + 0.23, 0.0],
        [x, y + 0.23, 0.0],
    ]);
    curva_architecture::convert::loop_curve(&loop_).expect("curve")
}

fn run(threads: usize, count: usize) -> f64 {
    let curves: Vec<Curve> = (0..count).map(wall).collect();
    let chunk = count.div_ceil(threads);
    let start = Instant::now();
    std::thread::scope(|s| {
        for part in curves.chunks(chunk) {
            s.spawn(move || {
                on_own_engine(|| {
                    for c in part {
                        Body::extruded(std::slice::from_ref(c), [0.0, 0.0, 1.0], 2700.0, true)
                            .expect("extrudes");
                    }
                })
            });
        }
    });
    start.elapsed().as_secs_f64()
}

fn main() {
    let count = 800;
    for threads in [1, 2, 4] {
        println!("{threads} thread(s): {:.2} s for {count} extrusions", run(threads, count));
    }
    let c = wall(0);
    let t = Instant::now();
    for _ in 0..50 {
        Body::extruded(std::slice::from_ref(&c), [0.0, 0.0, 1.0], 2700.0, true).expect("extrudes");
    }
    println!("one extrusion alone: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 50.0);
    let t = Instant::now();
    for _ in 0..50 {
        Body::cuboid([0.0, 0.0, 0.0], [4000.0, 230.0, 2700.0]).expect("box");
    }
    println!("one cuboid alone: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 50.0);
}
