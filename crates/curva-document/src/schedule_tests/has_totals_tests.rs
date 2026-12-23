use super::*;
use crate::opo::OpoObject;
use crate::own_fields::{FieldDef, Kind, key};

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

#[test]
fn a_schedule_with_a_number_column_has_a_totals_line_and_one_without_does_not() {
    let mut doc = Document::default();
    doc.add_opo(OpoObject::new("door-single-swing"));
    let cost = doc.add_own_field(field("Cost", Kind::Number)).unwrap();
    let note = doc.add_own_field(field("Note", Kind::Text)).unwrap();
    assert!(has_totals(&doc, "doors", &format!("tag,{}", key(cost))));
    assert!(!has_totals(&doc, "doors", &format!("tag,{}", key(note))));
    assert!(!has_totals(&doc, "doors", "tag,count"));
}
