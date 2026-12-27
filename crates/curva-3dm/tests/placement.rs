//! A solid written as `.3dm` and read back stays where it was, and keeps its size, in a model in
//! millimetres and in a model in metres (the placement check of #1515's runner, on its own).

use curva_document::{Shape, Unit};
use curva_kernel::{Body, Point};
use std::path::PathBuf;

/// The solids of a model, each as the corners of its box, sorted so two models can be compared.
fn boxes(doc: &curva_document::Document) -> Vec<(Point, Point)> {
    let mut out: Vec<(Point, Point)> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Body(body) => body.bounds().ok(),
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]).then(a.0[1].total_cmp(&b.0[1])));
    out
}

fn model(unit: Unit) -> curva_document::Document {
    let mut doc = curva_document::Document::default();
    doc.set_unit(unit, false);
    // Two boxes of different sizes, in millimetres, the second one far from the first.
    for (origin, size) in [
        ([1000.0, 2000.0, 0.0], [2000.0, 1000.0, 3000.0]),
        ([-40_000.0, 15_000.0, 500.0], [300.0, 4500.0, 2750.0]),
    ] {
        let body = Body::cuboid(origin, size).expect("a box");
        doc.add_shape(Shape::Body(body));
    }
    doc
}

fn round_trip(unit: Unit, name: &str) {
    let doc = model(unit);
    let folder =
        std::env::temp_dir().join(format!("curva-placement-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path: PathBuf = folder.join("model.3dm");
    curva_3dm::format::write_file(&doc, None, &path).expect("written");
    let (opened, _) = curva_3dm::format::open_file(&path).expect("reopened");
    std::fs::remove_dir_all(&folder).ok();
    let (before, after) = (boxes(&doc), boxes(&opened));
    assert_eq!(before.len(), after.len(), "the same solids come back");
    for (a, b) in before.iter().zip(&after) {
        for k in 0..3 {
            assert!(
                (a.0[k] - b.0[k]).abs() < 1e-3 && (a.1[k] - b.1[k]).abs() < 1e-3,
                "{name}: a solid moved or changed size: {a:?} came back as {b:?}"
            );
        }
    }
}

#[test]
fn solids_stay_in_place_and_size_in_a_model_in_millimetres() {
    round_trip(Unit::Millimetres, "mm");
}

#[test]
fn solids_stay_in_place_and_size_in_a_model_in_metres() {
    round_trip(Unit::Metres, "m");
}
