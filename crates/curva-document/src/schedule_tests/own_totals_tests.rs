use super::*;
use crate::opo::OpoObject;
use crate::own_fields::{FieldDef, Kind, key};

fn number(name: &str) -> FieldDef {
    FieldDef {
        id: 0,
        name: name.into(),
        category: String::new(),
        kind: Kind::Number,
        objects: Vec::new(),
        default: None,
    }
}

/// Two doors, costing 450 and 300, with their Cost as a column; returns the document and the
/// Cost column's key.
fn two_doors() -> (Document, String) {
    let mut doc = Document::default();
    let a = doc.add_opo(OpoObject::new("door-single-swing"));
    let b = doc.add_opo(OpoObject::new("door-single-swing"));
    let cost = doc.add_own_field(number("Cost")).unwrap();
    doc.set_object_fields(&[a], "Cost", Some("450")).unwrap();
    doc.set_object_fields(&[b], "Cost", Some("300")).unwrap();
    (doc, key(cost))
}

fn table(doc: &Document, list: &str, sort: &str) -> String {
    words(
        doc,
        "Doors=door-single-swing",
        "doors",
        list,
        true,
        &View {
            level: "",
            group: "",
            sort,
        },
    )
}

#[test]
fn a_number_column_has_a_total_line_under_the_rows() {
    let (doc, cost) = two_doors();
    let text = table(&doc, &format!("tag,{cost}"), "");
    let last = text.lines().last().unwrap_or_default();
    assert!(last.starts_with("Total"), "{text}");
    assert!(last.contains("750"), "{text}");
}

#[test]
fn rows_sort_by_an_own_number_column() {
    let (doc, cost) = two_doors();
    let text = table(&doc, &format!("tag,{cost}"), &cost);
    let body: Vec<&str> = text.lines().skip(1).collect();
    assert!(body[0].contains("300") && body[1].contains("450"), "{text}");
}

#[test]
fn no_total_line_without_a_summed_column() {
    let (doc, _) = two_doors();
    let text = table(&doc, "tag,count", "");
    assert!(!text.lines().any(|l| l.starts_with("Total")), "{text}");
}
