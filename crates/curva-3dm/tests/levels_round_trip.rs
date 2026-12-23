//! Levels are kept by a .3dm file: they are saved as Curva's own document record and read back
//! into the document, and the record's pieces do not show up as document text.

use curva_document::Document;

#[test]
fn levels_come_back_from_a_3dm_file() {
    let mut doc = Document::default();
    doc.add_level("Ground floor", 0.0).unwrap();
    doc.add_level("First floor", 3000.0).unwrap();
    let before = serde_json::to_string(&doc.state().levels).unwrap();

    let (model, _report) = curva_3dm::export::export_document(&doc, None);
    let bytes = curva_3dm::write::write(&model);
    let back = curva_3dm::read::read(&bytes).unwrap();
    let mut reopened = Document::default();
    curva_3dm::import::import(&back, &mut reopened);

    assert_eq!(
        serde_json::to_string(&reopened.state().levels).unwrap(),
        before
    );
    assert!(
        reopened
            .state()
            .document_text
            .keys()
            .all(|key| !key.starts_with("curva.record.")),
        "the levels record's pieces must not show as document text"
    );
}

#[test]
fn buildings_sub_levels_locks_and_states_come_back_from_a_3dm_file() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 0.0).unwrap();
    let first = doc.add_level("First floor", 3000.0).unwrap();
    let sub = doc.add_sub_level(first, "Mezzanine", 1200.0).unwrap();
    let block = doc.add_building("Block A", 0.0).unwrap();
    assert!(doc.put_level_in_building(ground, Some(block)));
    assert!(doc.set_level_locked(first, true));
    assert!(doc.save_level_state("Plan view"));
    let before = serde_json::to_string(&doc.state().levels).unwrap();

    let (model, _report) = curva_3dm::export::export_document(&doc, None);
    let bytes = curva_3dm::write::write(&model);
    let back = curva_3dm::read::read(&bytes).unwrap();
    let mut reopened = Document::default();
    curva_3dm::import::import(&back, &mut reopened);

    assert_eq!(
        serde_json::to_string(&reopened.state().levels).unwrap(),
        before
    );
    let levels = &reopened.state().levels;
    assert_eq!(levels.get(sub).unwrap().parent, Some(first));
    assert_eq!(levels.buildings().len(), 1);
    assert_eq!(levels.get(ground).unwrap().building, Some(block));
    assert!(levels.get(first).unwrap().locked);
    assert_eq!(reopened.level_state_names(), vec!["Plan view".to_owned()]);
}
