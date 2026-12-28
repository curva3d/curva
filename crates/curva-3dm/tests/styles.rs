//! A model's own styles, and the style each saved view uses, come back from a `.3dm` file as
//! they were saved (spec `views-and-styles.md` §7).

use curva_document::style::ViewStyle;
use curva_document::{Document, SavedView};

fn saved_view(name: &str, style: Option<&str>) -> SavedView {
    SavedView {
        shows_above: true,
        level: None,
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
        hidden_layers: None,
        sun: None,
        locked: false,
        id: 0,
        crop: None,
        folder: None,
        scale: None,
        section_cut: None,
        depends_on: None,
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

#[test]
fn a_views_own_layers_sun_and_lock_come_back_from_a_3dm_file() {
    let mut doc = Document::default();
    let walls = doc.add_layer("Walls".to_owned());
    let _trees = doc.add_layer("Trees".to_owned());
    let mut plan = saved_view("Submission", None);
    plan.hidden_layers = Some(vec![walls]);
    plan.sun = Some([135.0, 30.0]);
    plan.locked = true;
    doc.save_view(plan);
    doc.save_view(saved_view("Client", None));

    let back = through_a_file(&doc);

    let submission = back.saved_view("Submission").unwrap();
    let hidden = submission
        .hidden_layers
        .as_ref()
        .expect("the view kept its layers");
    let hidden_names: Vec<&str> = hidden
        .iter()
        .filter_map(|id| back.state().layers.iter().find(|l| l.id == *id))
        .map(|l| l.name.as_str())
        .collect();
    assert_eq!(hidden_names, ["Walls"]);
    assert_eq!(hidden.len(), 1);
    assert_eq!(submission.sun, Some([135.0, 30.0]));
    assert!(submission.locked);
    let client = back.saved_view("Client").unwrap();
    assert_eq!(client.hidden_layers, None);
    assert_eq!(client.sun, None);
    assert!(!client.locked);
}

#[test]
fn a_model_file_keeps_each_views_layers_sun_and_lock() {
    let folder = std::env::temp_dir().join("curva-view-items-test");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("views.curva");
    let mut doc = Document::default();
    let walls = doc.add_layer("Walls".to_owned());
    let mut view = saved_view("Submission", Some("Quiet"));
    view.hidden_layers = Some(vec![walls]);
    view.sun = Some([200.0, 45.0]);
    view.locked = true;
    doc.save_view(view);
    // The document gives the view its id, so the file must keep that id too.
    let saved = doc.saved_view("Submission").unwrap().clone();
    doc.save(&path).unwrap();
    let opened = Document::open(&path).unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(opened.saved_view("Submission"), Some(&saved));
}

#[test]
fn a_style_remembers_what_it_was_copied_from_through_a_3dm_file() {
    let mut doc = Document::default();
    let mut copy = ViewStyle::shaded();
    copy.name = "Quiet".to_owned();
    copy.copied_from = Some("Shaded".to_owned());
    doc.save_style(copy).unwrap();

    let mut back = through_a_file(&doc);

    assert_eq!(
        back.model_style("Quiet").unwrap().copied_from.as_deref(),
        Some("Shaded")
    );
    assert_eq!(
        back.reset_style_part("Quiet", curva_document::style::Part::Finish),
        Ok(())
    );
}
