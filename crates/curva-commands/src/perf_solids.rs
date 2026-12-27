//! Timing of the solid commands on a 200-face and a 1,000-face prism. A check harness, not for
//! merging. Run: cargo test --release -p curva-commands --lib perf_solids -- --ignored --nocapture
use crate::Processor;
use curva_document::Document;
use curva_kernel::Body;
use std::time::{Duration, Instant};

fn prism(sides: usize) -> Body {
    let pts: Vec<[f64; 3]> = (0..sides)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / sides as f64;
            [10.0 * a.cos(), 10.0 * a.sin(), 0.0]
        })
        .collect();
    let curve = curva_kernel::Curve::polyline(pts, true).unwrap();
    Body::extruded(&[curve], [0.0, 0.0, 1.0], 5.0, true).unwrap()
}

fn settle(doc: &mut Document, p: &mut Processor) {
    while p.working().is_some() {
        p.poll(doc);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn typed(doc: &mut Document, p: &mut Processor, line: &str) {
    p.submit(doc, line);
    settle(doc, p);
}

fn start(doc: &mut Document, command: &str) -> Processor {
    let mut p = Processor::default();
    p.use_file_dialogs(false);
    p.submit(doc, command);
    p
}

type Case = fn(&mut Document, usize) -> Option<u64>;

fn cases() -> Vec<(&'static str, Case)> {
    vec![
        ("shell", |doc, n| {
            let id = doc.add_body(prism(n));
            doc.select(&[id]);
            let mut p = start(doc, "shell");
            typed(doc, &mut p, "0.5");
            None
        }),
        ("fillet every edge", |doc, n| {
            let id = doc.add_body(prism(n));
            doc.select(&[id]);
            let mut p = start(doc, "filletedge");
            typed(doc, &mut p, "0.2");
            None
        }),
        ("intersect with a box", |doc, n| {
            let a = doc.add_body(prism(n));
            let b = doc.add_body(Body::cuboid([-6.0, -6.0, -1.0], [12.0, 12.0, 7.0]).unwrap());
            doc.select(&[a, b]);
            let mut p = start(doc, "intersect");
            typed(doc, &mut p, "");
            None
        }),
        ("split by a box", |doc, n| {
            let a = doc.add_body(prism(n));
            let cutter = doc.add_body(Body::cuboid([-3.0, -12.0, -1.0], [6.0, 24.0, 7.0]).unwrap());
            doc.select(&[a]);
            let mut p = start(doc, "booleansplit");
            doc.select(&[cutter]);
            typed(doc, &mut p, "");
            None
        }),
        ("section through the middle", |doc, n| {
            let a = doc.add_body(prism(n));
            doc.select(&[a]);
            let mut p = start(doc, "section");
            typed(doc, &mut p, "-20,0");
            typed(doc, &mut p, "20,0");
            None
        }),
    ]
}

#[test]
#[ignore = "a timing run: release with --ignored --nocapture"]
fn perf_solids() {
    for sides in [198usize, 998] {
        for (name, case) in cases() {
            let (tx, rx) = std::sync::mpsc::channel::<Duration>();
            std::thread::spawn(move || {
                let mut doc = Document::default();
                doc.set_formats(curva_formats::all());
                let start = Instant::now();
                case(&mut doc, sides);
                let _ = tx.send(start.elapsed());
            });
            match rx.recv_timeout(Duration::from_secs(120)) {
                Ok(d) => println!("{:>8.3} s  {name}, {} faces", d.as_secs_f64(), sides + 2),
                Err(_) => println!("   over 120 s  {name}, {} faces", sides + 2),
            }
        }
    }
}
