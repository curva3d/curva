//! The style actions, through the document's own functions: a change touches only its own members,
//! a typed value stays, a delete is refused while in use (with the count) or moves the users first,
//! and a change is one undo step. Written for what should happen; not run.

use super::actions::{ActionError, assign, change_size, delete, new_from_object};
use super::members::effective_values;
use crate::members::COLUMN_TYPE;
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH, StyleRef};
use serde_json::json;

fn document() -> Document {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(crate::builder::rebuild));
    doc
}

fn column(doc: &mut Document, x: f64, width: f64, depth: f64) -> u64 {
    let mut c = OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![[x, 0.0, 0.0], [x, 0.0, 3000.0]]);
    c.values.insert("width".to_owned(), json!(width));
    c.values.insert("depth".to_owned(), json!(depth));
    doc.add_opo(c)
}

/// The width the column shows now: its style's, under what it holds itself.
fn width_of(doc: &Document, id: u64) -> f64 {
    let object = doc.opo_object(id).unwrap();
    effective_values(doc, object)["width"].as_f64().unwrap()
}

#[test]
fn a_new_style_from_a_column_is_taken_by_it() {
    let mut doc = document();
    let col = column(&mut doc, 0.0, 0.4, 0.3);
    new_from_object(&mut doc, col, "Ring").expect("made");
    let style = doc
        .opo_object(col)
        .unwrap()
        .style
        .clone()
        .expect("it takes the style");
    assert_eq!(style.name, "Ring");
    assert!((width_of(&doc, col) - 0.4).abs() < 1e-9);
    assert_eq!(
        new_from_object(&mut doc, col, "Ring"),
        Err(ActionError::NameTaken("Ring".to_owned()))
    );
}

#[test]
fn changing_a_style_touches_only_its_own_objects() {
    let mut doc = document();
    let a = column(&mut doc, 0.0, 0.4, 0.3);
    new_from_object(&mut doc, a, "A").unwrap();
    let b = column(&mut doc, 2000.0, 0.5, 0.5);
    new_from_object(&mut doc, b, "B").unwrap();
    let a2 = column(&mut doc, 4000.0, 0.4, 0.3);
    assign(&mut doc, &[a2], "column", "A", Some("Size 1")).unwrap();
    change_size(&mut doc, "column", "A", "Size 1", 600.0, 600.0).unwrap();
    assert!(
        (width_of(&doc, a) - 0.6).abs() < 1e-9,
        "A follows its style"
    );
    assert!(
        (width_of(&doc, a2) - 0.6).abs() < 1e-9,
        "every member of A follows"
    );
    assert!((width_of(&doc, b) - 0.5).abs() < 1e-9, "B is not touched");
}

#[test]
fn a_typed_value_stays_when_the_style_changes() {
    let mut doc = document();
    let a = column(&mut doc, 0.0, 0.4, 0.3);
    new_from_object(&mut doc, a, "A").unwrap();
    let typed = column(&mut doc, 2000.0, 0.9, 0.3);
    assign(&mut doc, &[typed], "column", "A", Some("Size 1")).unwrap();
    // The person typed 0.9 on this column, so it is no longer the style's width.
    doc.edit_opo(typed, |o| {
        o.values.insert("width".to_owned(), json!(0.9));
    });
    change_size(&mut doc, "column", "A", "Size 1", 600.0, 600.0).unwrap();
    assert!(
        (width_of(&doc, typed) - 0.9).abs() < 1e-9,
        "the typed width stays"
    );
    assert!((width_of(&doc, a) - 0.6).abs() < 1e-9, "the others follow");
}

#[test]
fn delete_is_refused_while_objects_use_the_style_and_says_how_many() {
    let mut doc = document();
    let a = column(&mut doc, 0.0, 0.4, 0.3);
    new_from_object(&mut doc, a, "A").unwrap();
    let b = column(&mut doc, 2000.0, 0.4, 0.3);
    assign(&mut doc, &[b], "column", "A", Some("Size 1")).unwrap();
    assert_eq!(
        delete(&mut doc, "column", "A", None),
        Err(ActionError::InUse {
            name: "A".to_owned(),
            users: 2
        })
    );
    assert!(
        doc.object_styles().iter().any(|s| s.name == "A"),
        "still there"
    );
}

#[test]
fn delete_with_a_replacement_moves_the_users_first() {
    let mut doc = document();
    let a = column(&mut doc, 0.0, 0.4, 0.3);
    new_from_object(&mut doc, a, "A").unwrap();
    let b = column(&mut doc, 2000.0, 0.5, 0.5);
    new_from_object(&mut doc, b, "B").unwrap();
    assert_eq!(delete(&mut doc, "column", "A", Some("B")), Ok(1));
    let style: Option<StyleRef> = doc.opo_object(a).unwrap().style.clone();
    assert_eq!(style.map(|s| s.name), Some("B".to_owned()));
    assert!(!doc.object_styles().iter().any(|s| s.name == "A"));
}

#[test]
fn a_style_change_is_one_undo_step() {
    let mut doc = document();
    let a = column(&mut doc, 0.0, 0.4, 0.3);
    new_from_object(&mut doc, a, "A").unwrap();
    change_size(&mut doc, "column", "A", "Size 1", 600.0, 600.0).unwrap();
    assert!((width_of(&doc, a) - 0.6).abs() < 1e-9);
    assert!(doc.undo(), "the change is one step");
    assert!(
        (width_of(&doc, a) - 0.4).abs() < 1e-9,
        "one undo takes back the style and its members"
    );
}

fn wall(doc: &mut Document) -> u64 {
    doc.add_opo(
        OpoObject::new(crate::walls::WALL_TYPE)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
    )
}

fn wall_values(doc: &Document, id: u64) -> serde_json::Map<String, serde_json::Value> {
    effective_values(doc, doc.opo_object(id).unwrap())
}

#[test]
fn a_wall_style_is_its_build_up_and_a_layer_change_reaches_its_members() {
    let mut doc = document();
    let source = doc.add_opo(
        OpoObject::new(crate::walls::WALL_TYPE)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
    );
    doc.edit_opo(source, |o| {
        o.values.insert(
            "layers".to_owned(),
            json!([
                {"thickness": 0.1, "function": "structure", "core": true, "material": "concrete"},
                {"thickness": 0.05, "function": "finish", "core": false, "material": null}
            ]),
        );
    });
    new_from_object(&mut doc, source, "Concrete").expect("made");
    let member = wall(&mut doc);
    assign(&mut doc, &[member], "wall", "Concrete", None).unwrap();
    set_layer(&mut doc, "wall", "Concrete", 2, 0.12, Some("render".into())).unwrap();
    let layers = &wall_values(&doc, member)["layers"];
    assert_eq!(layers[0]["thickness"], json!(0.1));
    assert_eq!(
        layers[1]["thickness"],
        json!(0.12),
        "the member takes the new layer"
    );
    assert_eq!(layers[1]["material"], json!("render"));
}

#[test]
fn a_wall_layers_typed_by_hand_stay_when_its_style_changes() {
    let mut doc = document();
    let style_wall = wall(&mut doc);
    doc.edit_opo(style_wall, |o| {
        o.values.insert(
            "layers".to_owned(),
            json!([{"thickness": 0.1, "function": "structure", "core": true}]),
        );
    });
    new_from_object(&mut doc, style_wall, "Plain").unwrap();
    let typed = wall(&mut doc);
    assign(&mut doc, &[typed], "wall", "Plain", None).unwrap();
    doc.edit_opo(typed, |o| {
        o.values.insert(
            "layers".to_owned(),
            json!([{"thickness": 0.3, "function": "structure", "core": true}]),
        );
    });
    set_layer(&mut doc, "wall", "Plain", 1, 0.2, None).unwrap();
    assert_eq!(
        wall_values(&doc, typed)["layers"][0]["thickness"],
        json!(0.3),
        "the typed layer stays"
    );
}

#[test]
fn a_layer_change_is_one_undo_step() {
    let mut doc = document();
    let w = wall(&mut doc);
    doc.edit_opo(w, |o| {
        o.values.insert(
            "layers".to_owned(),
            json!([{"thickness": 0.1, "function": "structure", "core": true}]),
        );
    });
    new_from_object(&mut doc, w, "One").unwrap();
    let member = wall(&mut doc);
    assign(&mut doc, &[member], "wall", "One", None).unwrap();
    set_layer(&mut doc, "wall", "One", 1, 0.25, None).unwrap();
    assert!(doc.undo());
    assert_eq!(
        wall_values(&doc, member)["layers"][0]["thickness"],
        json!(0.1)
    );
}

#[test]
fn doors_in_a_wall_keep_their_place_when_its_layers_change() {
    use crate::doors::DOOR_TYPE;
    use curva_document::opo::Host;
    let mut doc = document();
    let source = wall(&mut doc);
    doc.edit_opo(source, |o| {
        o.values.insert(
            "layers".to_owned(),
            json!([
                {"thickness": 0.1, "function": "structure", "core": true, "material": "concrete"},
                {"thickness": 0.05, "function": "finish", "core": false, "material": null}
            ]),
        );
    });
    new_from_object(&mut doc, source, "Thick").unwrap();
    let member = wall(&mut doc);
    assign(&mut doc, &[member], "wall", "Thick", None).unwrap();
    let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(member, 1500.0)));
    doc.refresh_history();
    let before = doc.opo_object(door).unwrap().clone();
    set_layer(&mut doc, "wall", "Thick", 1, 0.3, Some("brick".into())).unwrap();
    doc.refresh_history();
    let after = doc.opo_object(door).unwrap();
    assert_eq!(
        after.host.map(|h| h.distance),
        before.host.map(|h| h.distance),
        "same place along the wall"
    );
    assert_eq!(
        after.placement, before.placement,
        "same place in the wall's depth"
    );
    assert_eq!(
        after.host.map(|h| h.wall),
        Some(member),
        "still in the same wall"
    );
}
