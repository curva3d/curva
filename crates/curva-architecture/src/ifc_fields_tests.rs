//! The IFC export of own fields: a wall, a door and a column each carry their values in a
//! `Curva_Fields` set; two exports of one model are the same file; a copied wall gets its own id;
//! and a field change leaves every id as it was.

use crate::doors::DOOR_TYPE;
use crate::ifc::export;
use crate::members::COLUMN_TYPE;
use crate::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_document::own_fields::{FieldDef, Kind};
use serde_json::json;

const TIME: &str = "2026-12-23T00:00:00";

fn field(name: &str, kind: Kind) -> FieldDef {
    FieldDef {
        id: 0,
        name: name.into(),
        category: String::new(),
        kind,
        objects: Vec::new(),
        default: None,
    }
}

fn wall() -> OpoObject {
    OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]])
}

/// A wall 5 m long with a door in it and a column, each given the fields "Cost" (number, on all
/// three) and "Fire rating" (a choice, on the door). Returns the document and the three ids.
fn model() -> (Document, u64, u64, u64) {
    let mut doc = Document::default();
    let wall = doc.add_opo(wall());
    let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
    let column = doc.add_opo(
        OpoObject::new(COLUMN_TYPE)
            .with_input(PATH, vec![[2000.0, 1000.0, 0.0], [2000.0, 1000.0, 2700.0]])
            .with_value("profile_kind", json!("rectangle"))
            .with_value("width", json!(0.3))
            .with_value("depth", json!(0.2))
            .with_value("material", json!("Steel"))
            .with_value("load_bearing", json!(true)),
    );
    doc.add_own_field(field("Cost", Kind::Number)).unwrap();
    doc.add_own_field(field(
        "Fire rating",
        Kind::Choice(vec!["FD30".into(), "FD60".into()]),
    ))
    .unwrap();
    doc.set_object_fields(&[wall, door, column], "Cost", Some("450"))
        .unwrap();
    doc.set_object_fields(&[door], "Fire rating", Some("FD30"))
        .unwrap();
    (doc, wall, door, column)
}

fn text_of(doc: &Document) -> String {
    let export = export(doc, TIME).expect("exports");
    String::from_utf8(export.bytes).expect("UTF-8 text")
}

/// The GlobalIds of the entities of one kind, in the order the file writes them.
fn guids_of(text: &str, entity: &str) -> Vec<String> {
    let pattern = format!("={entity}('");
    text.lines()
        .filter_map(|line| {
            let at = line.find(&pattern)? + pattern.len();
            Some(line[at..].split('\'').next()?.to_owned())
        })
        .collect()
}

#[test]
fn a_wall_a_door_and_a_column_each_carry_their_fields_in_a_curva_fields_set() {
    let (doc, ..) = model();
    let text = text_of(&doc);
    // One set for each of the wall, the door and the column.
    assert_eq!(text.matches("'Curva_Fields'").count(), 3, "{text}");
    assert!(text.contains("IFCREAL(450"), "{text}");
    assert!(text.contains("IFCLABEL('FD30')"), "{text}");
    assert!(text.contains("=IFCWALL("), "{text}");
    assert!(text.contains("=IFCDOOR("), "{text}");
    assert!(text.contains("=IFCCOLUMN("), "{text}");
}

#[test]
fn two_exports_of_one_model_are_the_same_file() {
    let (doc, ..) = model();
    assert_eq!(text_of(&doc), text_of(&doc));
}

#[test]
fn a_field_change_leaves_every_id_as_it_was() {
    let (mut doc, wall, door, column) = model();
    let before = text_of(&doc);
    doc.set_object_fields(&[wall, door, column], "Cost", Some("500"))
        .unwrap();
    let after = text_of(&doc);
    assert!(after.contains("IFCREAL(500"), "{after}");
    for entity in ["IFCWALL", "IFCDOOR", "IFCCOLUMN"] {
        assert_eq!(
            guids_of(&before, entity),
            guids_of(&after, entity),
            "{entity}"
        );
    }
}

/// A document of `count` walls, each the same as the one before, the first always the same object.
fn walls(count: usize) -> Document {
    let mut doc = Document::default();
    for _ in 0..count {
        doc.add_opo(wall());
    }
    doc
}

#[test]
fn a_copied_wall_gets_its_own_id_and_the_first_keeps_its_own() {
    let before = guids_of(&text_of(&walls(1)), "IFCWALL");
    let after = guids_of(&text_of(&walls(2)), "IFCWALL");
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(after.len(), 2, "{after:?}");
    assert_eq!(after[0], before[0]);
    assert_ne!(after[1], after[0]);
}

#[test]
fn two_new_models_with_the_same_walls_get_different_ids() {
    let first = guids_of(&text_of(&walls(1)), "IFCWALL");
    let second = guids_of(&text_of(&walls(1)), "IFCWALL");
    assert_eq!(first.len(), 1, "{first:?}");
    assert_ne!(first, second);
}

#[test]
fn the_file_declares_millimetres_for_lengths_and_square_metres_for_areas() {
    let text = text_of(&walls(1)).replace(' ', "");
    assert!(
        text.contains("IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.)"),
        "{text}"
    );
    assert!(
        text.contains("IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)"),
        "{text}"
    );
}
