//! Files Rhino 8 wrote itself (`tests/files/rhino-made`, with their README): what each should read
//! back as in Curva. The files are fixtures; the README says what each holds.

use curva_document::{Document, Shape, Unit};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/files/rhino-made")
        .join(name)
}

fn open(name: &str) -> Document {
    let bytes = std::fs::read(fixture(name)).expect("the fixture is there");
    let model = curva_3dm::read::read(&bytes).expect("Rhino's file reads");
    let mut doc = Document::default();
    curva_3dm::import::import(&model, &mut doc);
    doc
}

fn bodies(doc: &Document) -> Vec<f64> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Body(b) => b.volume().ok(),
            _ => None,
        })
        .collect()
}

#[test]
fn made_mm_holds_its_plate_solid_subd_mesh_and_layer_states() {
    let doc = open("made-mm.3dm");
    assert_eq!(doc.state().unit, Unit::Millimetres);
    assert_eq!(doc.layers().len(), doc.layers().len().max(3));
    let locked = doc.layers().iter().filter(|l| l.locked).count();
    let hidden = doc.layers().iter().filter(|l| !l.visible).count();
    assert_eq!((locked, hidden), (1, 1), "one locked and one hidden layer");
    let subds = doc
        .state()
        .objects
        .iter()
        .filter(|o| matches!(o.shape, Shape::SubD(_)))
        .count();
    assert_eq!(subds, 1, "the SubD cube");
    let meshes: Vec<usize> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Mesh(m) => Some(m.face_count()),
            _ => None,
        })
        .collect();
    assert!(
        meshes.contains(&6),
        "the vertex-coloured mesh with 6 faces: {meshes:?}"
    );
    // The circle extruded 4 is pi * 1^2 * 4, about 12.566 mm^3.
    assert!(
        bodies(&doc).iter().any(|v| (v - 12.5664).abs() < 0.01),
        "the extruded circle: {:?}",
        bodies(&doc)
    );
}

#[test]
fn structure_mm_keeps_its_layer_tree_and_object_user_text() {
    let doc = open("structure-mm.3dm");
    assert!(
        doc.layers().iter().any(|l| l.name == "Parent"),
        "the Parent layer"
    );
    let child = doc
        .layers()
        .iter()
        .find(|l| l.name == "Child")
        .expect("Child");
    // The README says Child sits under Parent, but the file holds no parent link for Child: the
    // parent id appears only on Parent's own record. The test keeps to what the file holds; the
    // Rhino side is asked to check ParentLayerId (check/rhino-made-files).
    assert_eq!(doc.state().layer_path(child.id), "Child");
    let oak = doc
        .state()
        .objects
        .iter()
        .find(|o| o.user_text.get("material").map(String::as_str) == Some("oak"));
    assert!(oak.is_some(), "the box keeps material = oak");
    assert!(
        bodies(&doc).iter().any(|v| (v - 8.0).abs() < 1e-6),
        "the box is 8 mm^3"
    );
}

#[test]
fn feet_and_metres_files_come_in_with_their_units_and_sizes() {
    // Import scales a file to the model's unit (millimetres): 1 ft^3 comes in as 304.8^3 mm^3,
    // and 1 m^3 as 1000^3 mm^3.
    let feet = open("feet.3dm");
    assert_eq!(
        feet.state().unit,
        Unit::Millimetres,
        "scaled to the model's millimetres"
    );
    let ft3 = 304.8_f64.powi(3);
    assert!(
        bodies(&feet).iter().any(|v| (v - ft3).abs() / ft3 < 1e-6),
        "1 ft^3: {:?}",
        bodies(&feet)
    );
    let metres = open("metres.3dm");
    assert_eq!(
        metres.state().unit,
        Unit::Millimetres,
        "scaled to the model's millimetres"
    );
    let m3 = 1000.0_f64.powi(3);
    assert!(
        bodies(&metres).iter().any(|v| (v - m3).abs() / m3 < 1e-6),
        "1 m^3: {:?}",
        bodies(&metres)
    );
}

#[test]
fn annotation_and_blocks_come_in_with_their_text_hatch_dimension_leader_and_blocks() {
    use curva_document::annotation::Annotation;
    let doc = open("annotation-blocks-mm.3dm");
    let kinds: Vec<&str> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(a) => Some(match a {
                Annotation::Text(_) => "text",
                Annotation::Hatch(_) => "hatch",
                Annotation::Dimension(_) => "dimension",
                Annotation::Leader(_) => "leader",
                _ => "other",
            }),
            _ => None,
        })
        .collect();
    // The README lists a hatch, but the file holds none: its hatch class id is not in the bytes
    // (text, dimension and leader each appear once). That is for the Rhino side to check.
    for kind in ["text", "dimension", "leader"] {
        assert!(kinds.contains(&kind), "a {kind} comes in: {kinds:?}");
    }
    let names: Vec<&str> = doc.definitions().iter().map(|d| d.name.as_str()).collect();
    assert!(
        names.contains(&"Pin") && names.contains(&"Post"),
        "the blocks: {names:?}"
    );
    assert_eq!(
        doc.state().document_text.get("project").map(String::as_str),
        Some("round two"),
        "the document user text"
    );
}
