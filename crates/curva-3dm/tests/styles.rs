//! A model's own styles, and the style each saved view uses, come back from a `.3dm` file as
//! they were saved (spec `views-and-styles.md` §7).

use curva_document::style::ViewStyle;
use curva_document::{Document, SavedView};

fn saved_view(name: &str, style: Option<&str>) -> SavedView {
    SavedView {
        name: name.to_owned(),
        kind: "Top".to_owned(),
        target: [0.0; 3],
        yaw: 0.0,
        pitch: 0.0,
        distance: 1000.0,
        axes: None,
        parallel: true,
        lens: None,
        style: style.map(str::to_owned),
    }
}

fn through_a_file(doc: &Document) -> Document {
    let (model, report) = curva_3dm::export::export_document(doc, None);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let bytes = curva_3dm::write::write(&model);
    curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap()).0
}

#[test]
fn a_models_styles_and_each_views_style_come_back_from_a_3dm_file() {
    let mut doc = Document::default();
    let mut quiet = ViewStyle::shaded();
    quiet.name = "Quiet".to_owned();
    doc.save_style(quiet.clone()).unwrap();
    doc.save_view(saved_view("Ground plan", Some("Quiet")));
    doc.save_view(saved_view("Street", None));

    let back = through_a_file(&doc);

    let kept = back
        .model_style("Quiet")
        .expect("the model's style comes back");
    assert_eq!(kept.to_text(), quiet.to_text());
    assert_eq!(
        back.saved_view("Ground plan").unwrap().style.as_deref(),
        Some("Quiet")
    );
    assert_eq!(back.saved_view("Street").unwrap().style, None);
    assert!(
        back.state()
            .document_text
            .keys()
            .all(|k| !k.starts_with(".curva.")),
        "style keys are not kept as the model's document text"
    );
}

#[test]
fn a_style_named_as_a_built_in_one_is_not_brought_in_over_the_built_in() {
    let mut doc = Document::default();
    let mut copy = ViewStyle::shaded();
    copy.name = "Quiet".to_owned();
    doc.save_style(copy).unwrap();
    let back = through_a_file(&doc);
    assert!(back.model_style("Quiet").is_some());
    assert!(back.style_named("Shaded").is_some());
}
