//! A timing sweep of the commands on heavy input, run in release with
//! `cargo test -p curva-commands --release --lib perf_sweep -- --ignored --nocapture`.
//! Each case runs on its own thread with a limit of 60 seconds: a case that does not finish in
//! time is reported as a hang (the worst result), and its thread is left to run on.

use crate::Processor;
use curva_document::Document;
use curva_kernel::{Body, Curve};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(60);

/// The command typed, as a fresh run.
fn run(doc: &mut Document, command: &str) -> Processor {
    let mut processor = Processor::default();
    processor.submit(doc, command);
    processor
}

fn grid_curve(points: usize, y: f64) -> Curve {
    let pts = (0..points)
        .map(|i| {
            [
                i as f64 * 0.1,
                y + (i as f64 * 0.37).sin(),
                (i as f64 * 0.21).cos(),
            ]
        })
        .collect();
    Curve::interpolated(pts, false).unwrap()
}

fn circle_points(n: usize, radius: f64) -> Vec<[f64; 3]> {
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            [radius * a.cos(), radius * a.sin(), 0.0]
        })
        .collect()
}

fn cases() -> Vec<(&'static str, fn(&mut Document))> {
    vec![
        ("offset 500 lines", |doc| {
            let ids: Vec<u64> = (0..500)
                .map(|i| doc.add(Curve::line([0.0, i as f64, 0.0], [10.0, i as f64, 0.0]).unwrap()))
                .collect();
            doc.select(&ids);
            let mut p = run(doc, "offset");
            p.click(doc, [5.0, 0.5, 0.0]);
        }),
        ("join 500 lines", |doc| {
            let ids: Vec<u64> = (0..500)
                .map(|i| {
                    doc.add(Curve::line([i as f64, 0.0, 0.0], [i as f64 + 1.0, 0.0, 0.0]).unwrap())
                })
                .collect();
            doc.select(&ids);
            let mut p = run(doc, "join");
            p.submit(doc, "");
        }),
        ("split 500 lines by a crossing line", |doc| {
            let ids: Vec<u64> = (0..500)
                .map(|i| doc.add(Curve::line([0.0, i as f64, 0.0], [10.0, i as f64, 0.0]).unwrap()))
                .collect();
            let cutter = doc.add(Curve::line([5.0, -1.0, 0.0], [5.0, 600.0, 0.0]).unwrap());
            doc.select(&ids);
            let mut p = run(doc, "split");
            doc.select(&[cutter]);
            p.submit(doc, "");
        }),
        ("rebuild a 100-point curve to 20 points", |doc| {
            let id = doc.add(grid_curve(100, 0.0));
            doc.select(&[id]);
            let mut p = run(doc, "rebuild");
            p.submit(doc, "20");
        }),
        ("offset a 100-point curve", |doc| {
            let id = doc.add(grid_curve(100, 0.0));
            doc.select(&[id]);
            let mut p = run(doc, "offset");
            p.click(doc, [1.0, 5.0, 0.0]);
        }),
        ("pipe a 100-point curve", |doc| {
            let id = doc.add(grid_curve(100, 0.0));
            doc.select(&[id]);
            let mut p = run(doc, "pipe");
            p.submit(doc, "2");
        }),
        ("offsetsrf a ruled 100-point surface", |doc| {
            let a = grid_curve(100, 0.0);
            let b = grid_curve(100, 20.0);
            let body = Body::ruled(&a, &b, false).unwrap();
            let id = doc.add_body(body);
            doc.select(&[id]);
            let mut p = run(doc, "offsetsrf");
            p.submit(doc, "1");
        }),
        ("offsetsrf a 2,000-face solid", |doc| {
            let circle = Curve::polyline(circle_points(2000, 10.0), true).unwrap();
            let body = Body::extruded(&[circle], [0.0, 0.0, 1.0], 5.0, true).unwrap();
            let id = doc.add_body(body);
            doc.select(&[id]);
            let mut p = run(doc, "offsetsrf");
            p.submit(doc, "0.5");
        }),
        ("boolean union of a 2,000-face solid and a box", |doc| {
            let circle = Curve::polyline(circle_points(2000, 10.0), true).unwrap();
            let solid = Body::extruded(&[circle], [0.0, 0.0, 1.0], 5.0, true).unwrap();
            let a = doc.add_body(solid);
            let b = doc.add_body(Body::cuboid([5.0, -2.0, 1.0], [15.0, 2.0, 8.0]).unwrap());
            doc.select(&[a, b]);
            let mut p = run(doc, "booleanunion");
            p.submit(doc, "");
        }),
        (
            "boolean intersection of a 2,000-face solid and a box",
            |doc| {
                let circle = Curve::polyline(circle_points(2000, 10.0), true).unwrap();
                let solid = Body::extruded(&[circle], [0.0, 0.0, 1.0], 5.0, true).unwrap();
                let a = doc.add_body(solid);
                let b = doc.add_body(Body::cuboid([5.0, -2.0, 1.0], [15.0, 2.0, 8.0]).unwrap());
                doc.select(&[a, b]);
                let mut p = run(doc, "booleanintersection");
                p.submit(doc, "");
            },
        ),
        ("loft 100 curves", |doc| {
            let ids: Vec<u64> = (0..100)
                .map(|i| doc.add(grid_curve(30, i as f64 * 0.5)))
                .collect();
            doc.select(&ids);
            let mut p = run(doc, "loft");
            p.submit(doc, "");
        }),
        ("shell a 300-face solid", |doc| {
            let poly = Curve::polyline(circle_points(300, 10.0), true).unwrap();
            let body = Body::extruded(&[poly], [0.0, 0.0, 1.0], 5.0, true).unwrap();
            let id = doc.add_body(body);
            doc.select(&[id]);
            let mut p = run(doc, "shell");
            p.submit(doc, "0.5");
        }),
        ("fillet the edges of a 300-face prism", |doc| {
            let poly = Curve::polyline(circle_points(300, 10.0), true).unwrap();
            let body = Body::extruded(&[poly], [0.0, 0.0, 1.0], 5.0, true).unwrap();
            let id = doc.add_body(body);
            doc.select(&[id]);
            let mut p = run(doc, "filletedge");
            p.submit(doc, "0.2");
        }),
        ("union of 200 boxes", |doc| {
            let ids: Vec<u64> = (0..200)
                .map(|i| {
                    let x = (i % 20) as f64 * 2.0;
                    let y = (i / 20) as f64 * 2.0;
                    doc.add_body(Body::cuboid([x, y, 0.0], [x + 2.5, y + 2.5, 2.0]).unwrap())
                })
                .collect();
            doc.select(&ids);
            let mut p = run(doc, "booleanunion");
            p.submit(doc, "");
        }),
        ("difference: a box minus 200 cutters", |doc| {
            let base = doc.add_body(Body::cuboid([0.0; 3], [40.0, 40.0, 4.0]).unwrap());
            let cutters: Vec<u64> = (0..200)
                .map(|i| {
                    let x = (i % 20) as f64 * 2.0 + 0.5;
                    let y = (i / 20) as f64 * 4.0 + 0.5;
                    doc.add_body(Body::cuboid([x, y, -1.0], [x + 1.0, y + 1.0, 5.0]).unwrap())
                })
                .collect();
            doc.select(&[base]);
            let mut p = run(doc, "booleandifference");
            doc.select(&cutters);
            p.submit(doc, "");
        }),
        ("extrude a 100-point curve", |doc| {
            let id = doc.add(grid_curve(100, 0.0));
            doc.select(&[id]);
            let mut p = run(doc, "extrudecrv");
            p.submit(doc, "5");
        }),
        ("revolve a 100-point curve", |doc| {
            let id = doc.add(grid_curve(100, 0.0));
            doc.select(&[id]);
            let mut p = run(doc, "revolve");
            p.submit(doc, "");
        }),
        ("explode a 2,000-segment polyline", |doc| {
            let id = doc.add(Curve::polyline(circle_points(2000, 10.0), true).unwrap());
            doc.select(&[id]);
            let mut p = run(doc, "explode");
            p.submit(doc, "");
        }),
    ]
}

#[test]
#[ignore = "a timing sweep: run in release with --ignored"]
fn perf_sweep() {
    let mut lines = Vec::new();
    for (name, build) in cases() {
        let (tx, rx) = mpsc::channel::<(Duration, usize)>();
        std::thread::spawn(move || {
            let start = Instant::now();
            let mut doc = Document::default();
            build(&mut doc);
            let _ = tx.send((start.elapsed(), doc.state().objects.len()));
        });
        let line = match rx.recv_timeout(LIMIT) {
            Ok((elapsed, objects)) => {
                format!(
                    "{:>10.3} s  {objects:>6} objects after  {name}",
                    elapsed.as_secs_f64()
                )
            }
            Err(_) => format!("     HANG (over 60 s)  {name}"),
        };
        println!("{line}");
        lines.push(line);
    }
    let _ = std::fs::write("/tmp/perf-results.txt", lines.join("\n"));
}

/// OffsetSrf on a solid of n faces (a prism over an n-gon circle), timed for each n: if the time
/// grows much faster than the count, the engine's offset is the cause.
#[test]
#[ignore = "a timing run: run in release with --ignored"]
fn offsetsrf_by_face_count() {
    for faces in [100, 200, 500, 1000] {
        let (tx, rx) = mpsc::channel::<Duration>();
        std::thread::spawn(move || {
            let circle = Curve::polyline(circle_points(faces, 10.0), true).unwrap();
            let body = Body::extruded(&[circle], [0.0, 0.0, 1.0], 5.0, true).unwrap();
            let mut doc = Document::default();
            let id = doc.add_body(body);
            doc.select(&[id]);
            let mut processor = run(&mut doc, "offsetsrf");
            let start = Instant::now();
            processor.submit(&mut doc, "0.5");
            let _ = tx.send(start.elapsed());
        });
        match rx.recv_timeout(LIMIT) {
            Ok(elapsed) => println!(
                "OffsetSrf {faces:>5} faces: {:>10.3} s",
                elapsed.as_secs_f64()
            ),
            Err(_) => println!("OffsetSrf {faces:>5} faces:     HANG (over 60 s)"),
        }
    }
}
