//! Writes the saved text of some bodies, made by booleans, extrusions and moves, to the file
//! named as the argument, for a before-and-after comparison of the native text.
//! `cargo run --release -p curva-architecture --example native_dump -- out.json`
use curva_kernel::{Body, Combine, Curve};
use opo_engine::Loop;

fn main() {
    let out = std::env::args().nth(1).expect("an output path");
    let a = Body::cuboid([0.0, 0.0, 0.0], [4000.0, 230.0, 2700.0]).expect("box");
    let b = Body::cuboid([1000.0, -100.0, 0.0], [800.0, 430.0, 2200.0]).expect("box");
    let u = a
        .combined(&b, Combine::Union)
        .expect("union")
        .expect("some");
    let d = a
        .combined(&b, Combine::Difference)
        .expect("diff")
        .expect("some");
    let l = curva_architecture::convert::loop_curve(&Loop::polygon(&[
        [0.0, 0.0, 0.0],
        [4.0, 0.0, 0.0],
        [4.0, 3.0, 0.0],
        [3.77, 3.0, 0.0],
        [3.77, 0.23, 0.0],
        [0.0, 0.23, 0.0],
    ]))
    .expect("curve");
    let e = Body::extruded(&[l], [0.0, 0.0, 1.0], 2700.0, true).expect("extrude");
    let moved = u.translated([500.0, 0.0, 0.0]);
    let curves: Vec<Curve> = Vec::new();
    let _ = curves;
    let all = vec![a, b, u, d, e, moved];
    let text: Vec<String> = all
        .iter()
        .map(|body| serde_json::to_string(body).expect("serialises"))
        .collect();
    std::fs::write(&out, serde_json::to_string_pretty(&text).expect("json")).expect("write");
    println!("wrote {} bodies to {out}", text.len());
}
