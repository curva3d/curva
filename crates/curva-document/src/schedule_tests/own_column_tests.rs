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

fn table(doc: &Document, list: &str) -> String {
    words(
        doc,
        "Doors=door-single-swing",
        "doors",
        list,
        true,
        &View::default(),
    )
}

/// A door with a fire rating and a cost, and the two own fields as columns of its schedule.
fn door_with_fields() -> (Document, u64, String) {
    let mut doc = Document::default();
    let door = doc.add_opo(OpoObject::new("door-single-swing"));
    let fire = doc
        .add_own_field(field(
            "Fire rating",
            Kind::Choice(vec!["FD30".into(), "FD60".into()]),
        ))
        .unwrap();
    let cost = doc.add_own_field(field("Cost", Kind::Number)).unwrap();
    doc.set_object_fields(&[door], "Fire rating", Some("FD30"))
        .unwrap();
    doc.set_object_fields(&[door], "Cost", Some("450")).unwrap();
    let list = format!("tag,count,{},{}", key(fire), key(cost));
    (doc, door, list)
}

#[test]
fn a_door_schedule_shows_its_fire_rating_and_cost_under_their_names() {
    let (doc, _, list) = door_with_fields();
    let text = table(&doc, &list);
    let heading = text.lines().next().unwrap_or_default();
    assert!(
        heading.contains("Fire rating") && heading.contains("Cost"),
        "{text}"
    );
    assert!(text.contains("FD30"), "{text}");
    assert!(text.contains("450"), "{text}");
}

#[test]
fn a_column_of_a_deleted_field_leaves_the_table_and_comes_back_on_undo() {
    let (mut doc, _, list) = door_with_fields();
    doc.remove_own_field("Cost").unwrap();
    let text = table(&doc, &list);
    assert!(!text.contains("Cost"), "{text}");
    assert!(text.contains("Fire rating"), "{text}");
    assert!(doc.undo());
    assert!(table(&doc, &list).contains("Cost"));
}

#[test]
fn a_list_with_no_own_keys_reads_as_before() {
    let (doc, _, _) = door_with_fields();
    let columns = columns_for(&doc, "doors", "tag,count");
    let keys: Vec<&str> = columns.iter().map(|f| f.key.as_ref()).collect();
    assert_eq!(keys, ["tag", "count"]);
}
