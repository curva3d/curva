//! Tests of the records kept for recipes and inputs (the saved form, and reading a record
//! of an unknown kind).

use super::*;
use crate::Document;
use serde_json::json;

#[test]
fn an_input_of_an_unknown_kind_is_kept_as_it_was_written() {
    let written = json!({
        "maker": "loft",
        "version": 1,
        "options": null,
        "inputs": [{"Linked": 0}, {"Body": {"solid": [1, 2]}}, {"Linked": 2}]
    });
    let recipe: Recipe = serde_json::from_value(written.clone()).unwrap();
    assert!(
        !recipe.is_known(),
        "an unknown input makes the record unusable"
    );
    assert_eq!(serde_json::to_value(&recipe).unwrap(), written);
}

#[test]
fn a_saved_record_with_an_unknown_input_opens_as_a_plain_shape_marked_out_of_date() {
    let mut doc = Document::default();
    doc.set_recording_history(true);
    let a = doc.add(Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
    let made = doc.add(Curve::line([0.0, 1.0, 0.0], [5.0, 1.0, 0.0]).unwrap());
    let record = json!({
        "maker": "loft",
        "version": 1,
        "options": null,
        "inputs": [{"Linked": a}, {"Body": {"solid": [1]}}]
    });
    doc.record_recipe(made, serde_json::from_value(record.clone()).unwrap());
    let path = std::env::temp_dir().join("curva-unknown-input-record.curva");
    doc.save(&path).unwrap();
    // Opening in the app goes through `replace_with`, which remembers what was read.
    let mut opened = Document::default();
    opened.replace_with(Document::open(&path).unwrap());
    let object = opened
        .state()
        .objects
        .iter()
        .find(|o| o.id == made)
        .unwrap();
    assert_eq!(
        object.shape,
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == made)
            .unwrap()
            .shape
    );
    assert_eq!(object.out_of_date, Some(OutOfDate::CannotRemake));
    assert_eq!(
        serde_json::to_value(object.recipe.as_ref().unwrap()).unwrap(),
        record
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_record_of_an_unknown_maker_is_kept_as_it_was_written() {
    let written = json!({
        "maker": "gear",
        "version": 1,
        "options": {"teeth": 12, "module": 2.5, "later": [1, 2]},
        "inputs": [{"Linked": 4}]
    });
    let read: Recipe = serde_json::from_value(written.clone()).unwrap();
    assert_eq!(read.maker(), "gear");
    assert!(!read.is_known());
    assert_eq!(serde_json::to_value(&read).unwrap(), written);
}

#[test]
fn an_unknown_record_is_never_made_or_followed() {
    let gear = Recipe::new("gear", &json!({"teeth": 12}), vec![LoftInput::Linked(4)]);
    let circle = Shape::Curve(Curve::circle([0.0; 3], 1.0).unwrap());
    assert!(!gear.takes(&circle));
    assert!(gear.make(&[&circle]).is_none());
}

#[test]
fn a_record_of_a_later_version_is_kept_and_not_made() {
    let mut loft = Recipe::loft(vec![LoftInput::Linked(1), LoftInput::Linked(2)]);
    loft.version = VERSION + 1;
    assert!(!loft.is_known());
    let circle = Shape::Curve(Curve::circle([0.0; 3], 1.0).unwrap());
    assert!(loft.make(&[&circle, &circle]).is_none());
}

#[test]
fn a_loft_record_reads_back_as_it_was_written() {
    let loft = Recipe::loft(vec![LoftInput::Linked(4)]);
    let json = serde_json::to_value(&loft).unwrap();
    let back: Recipe = serde_json::from_value(json).unwrap();
    assert_eq!(back, loft);
    assert!(back.is_loft() && back.is_known());
}
