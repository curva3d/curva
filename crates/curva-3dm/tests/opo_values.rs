//! Every value an architecture object has goes out to a `.3dm` file and comes back the same. The
//! objects here are a wall, a door and a stair, each with a value of every JSON kind, so a value a
//! later change adds to an object cannot be forgotten on the way out without this test failing.

use curva_document::opo::{Host, OpoObject, OpoType, PATH, Rebuilt};
use curva_document::{Document, Shape};
use curva_kernel::Curve;
use serde_json::{Map, Value, json};
use std::sync::Arc;

const WALL: &str = "IfcWall";
const DOOR: &str = "door-single-swing";
const STAIR: &str = "stair-straight";

/// A stand-in builder: each object is built as one line, so the file holds its built copy.
fn build(doc: &Document, ids: &[u64]) -> Vec<Rebuilt> {
    ids.iter()
        .filter_map(|&id| {
            let object = doc.opo_object(id)?;
            Some(Rebuilt {
                object: id,
                key: format!("{} {id}", object.opo_type),
                shapes: Some(vec![Shape::Curve(
                    Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap(),
                )]),
                placement: None,
                opo_type: None,
                plan: None,
            })
        })
        .collect()
}

/// One value of every JSON kind: a float, a whole number, a negative, a flag, text, a list, an
/// object inside a list, and null.
fn every_kind_of_value() -> Map<String, Value> {
    let mut map = Map::new();
    for (key, value) in [
        ("number", json!(1.5)),
        ("whole", json!(3)),
        ("negative", json!(-2.25)),
        ("flag", json!(true)),
        ("text", json!("hello, wall")),
        ("list", json!([1, 2.5, "three"])),
        ("nested", json!({"a": [true, null]})),
        ("empty", Value::Null),
    ] {
        map.insert(key.to_owned(), value);
    }
    map
}

/// A wall, a door in it and a stair, each with every kind of value.
fn architecture() -> Document {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(build));
    for ty in [WALL, DOOR, STAIR] {
        doc.add_opo_type(OpoType {
            key: ty.to_owned(),
            bytes: Arc::from(&b"type"[..]),
        });
    }
    let path = vec![[0.0; 3], [5000.0, 0.0, 0.0]];
    let wall = doc.add_opo(OpoObject::new(WALL).with_input(PATH, path.clone()));
    let door = doc.add_opo(OpoObject::new(DOOR).hosted(Host::new(wall, 2000.0)));
    let stair = doc.add_opo(OpoObject::new(STAIR).with_input(PATH, path));
    for id in [wall, door, stair] {
        doc.edit_opo(id, |object| {
            for (key, value) in every_kind_of_value() {
                object.values.insert(key, value);
            }
        });
    }
    doc
}

/// Each OPO object's type and values, sorted by type.
fn typed_values(doc: &Document) -> Vec<(String, Map<String, Value>)> {
    let mut out: Vec<(String, Map<String, Value>)> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(opo) => Some((opo.opo_type.clone(), opo.values.clone())),
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn every_value_of_every_architecture_object_comes_back_from_a_3dm_file() {
    let doc = architecture();
    let before = typed_values(&doc);
    assert_eq!(before.len(), 3, "a wall, a door and a stair");
    for (ty, values) in &before {
        assert_eq!(
            values.len(),
            8,
            "{ty} keeps all eight values before it is written"
        );
    }
    let (model, report) = curva_3dm::export::export_document(&doc, None);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let bytes = curva_3dm::write::write(&model);
    let opened = curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap()).0;
    assert_eq!(typed_values(&opened), before);
}
