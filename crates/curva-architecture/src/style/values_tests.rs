//! A style's values: they round-trip through the document's records, and a file written before
//! the field existed reads with none and is written without it.

use super::*;
use serde_json::json;
use std::collections::BTreeMap;

fn railing_style() -> Styles {
    let mut styles = Styles::new();
    styles
        .create(
            Kind::Railing,
            "Glass guard",
            Content::Sizes(vec![Size {
                name: "Post".into(),
                width: 50.0,
                height: 50.0,
            }]),
        )
        .expect("created");
    styles
}

#[test]
fn values_round_trip_through_the_records() {
    let mut styles = railing_style();
    let values: BTreeMap<String, serde_json::Value> = [
        ("baluster_mode".to_owned(), json!("spacing")),
        ("baluster_spacing".to_owned(), json!(0.12)),
        ("unknown_newer_input".to_owned(), json!({"kept": true})),
    ]
    .into_iter()
    .collect();
    styles
        .set_values(Kind::Railing, "Glass guard", values.clone())
        .expect("set");

    let records = styles.to_records();
    let stored = serde_json::to_value(&records[0]).expect("json");
    assert_eq!(stored["values"]["baluster_spacing"], json!(0.12));

    let back = Styles::from_records(&records).expect("read");
    let style = back.get(Kind::Railing, "Glass guard").expect("the style");
    assert_eq!(style.values, values);
}

#[test]
fn a_file_without_the_field_reads_with_none_and_writes_without_it() {
    let old = json!({
        "kind": "railing",
        "name": "Glass guard",
        "sizes": [{"name": "Post", "width": 50.0, "height": 50.0}],
        "next_layer_id": 0
    });
    let record: curva_document::ObjectStyle = serde_json::from_value(old).expect("parses");
    assert!(record.values.is_empty());

    let styles = Styles::from_records(&[record]).expect("read");
    let style = styles.get(Kind::Railing, "Glass guard").expect("the style");
    assert!(style.values.is_empty());

    let written = serde_json::to_value(&styles.to_records()[0]).expect("json");
    assert!(written.get("values").is_none(), "{written}");
}
