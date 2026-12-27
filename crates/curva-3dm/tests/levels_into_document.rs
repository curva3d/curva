//! Importing a `.3dm` into a document that already has levels: a file level the document has (same
//! name, same height) is reused, one with the same name at another height is added as "name 2", a
//! level the document lacks is added, and every object keeps the height it had in its file.

use curva_3dm::model::Model;
use curva_document::blocks::PLACED_AS_IS;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH, Rebuilt};
use curva_document::{Document, Shape, Unit};
use curva_kernel::Curve;
use std::sync::Arc;

const WALL: &str = "IfcWall";

/// A stand-in for `curva-architecture`: a wall is built where it stands, as its path.
fn build(doc: &Document, ids: &[u64]) -> Vec<Rebuilt> {
    ids.iter()
        .filter_map(|&id| {
            let object = doc.opo_object(id)?;
            let path = object.inputs.get(PATH)?.clone();
            Some(Rebuilt {
                object: id,
                key: format!("wall {id}"),
                shapes: Some(vec![Shape::Curve(Curve::polyline(path, false).ok()?)]),
                placement: Some(PLACED_AS_IS),
                opo_type: None,
                plan: None,
            })
        })
        .collect()
}

fn with_wall_type(doc: &mut Document) {
    doc.set_opo_builder(Some(build));
    doc.add_opo_type(curva_document::opo::OpoType {
        key: WALL.to_owned(),
        bytes: Arc::from(&b"wall type"[..]),
    });
}

/// A file made of `levels` (name and height in the file's unit), with one wall on each level
/// index in `walls` (the index, and whether it reaches the next level up).
fn file(unit: Unit, levels: &[(&str, f64)], walls: &[(usize, bool)]) -> Model {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    with_wall_type(&mut doc);
    let ids: Vec<u64> = levels
        .iter()
        .map(|(name, height)| doc.add_level(name, *height).expect("a level"))
        .collect();
    for &(index, reaches_above) in walls {
        let height = levels[index].1;
        let path = vec![[0.0, 0.0, height], [5000.0, 0.0, height]];
        let mut wall = OpoObject::new(WALL).with_input(PATH, path);
        wall.level = Some(OnLevel {
            id: ids[index],
            reaches_above,
        });
        doc.add_opo(wall);
    }
    doc.refresh_history();
    let (model, report) = curva_3dm::export::export_document(&doc, None);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let bytes = curva_3dm::write::write(&model);
    curva_3dm::read::read(&bytes).expect("reads")
}

/// The document's levels as (name, elevation), oldest first.
fn levels_of(doc: &Document) -> Vec<(String, f64)> {
    doc.state()
        .levels
        .highest_first()
        .into_iter()
        .rev()
        .map(|l| (l.name.clone(), l.elevation))
        .collect()
}

/// Each wall in the document: the name of its level, its height where it stands, and whether it
/// reaches the level above.
fn walls_of(doc: &Document) -> Vec<(String, f64, bool)> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(opo) if opo.opo_type == WALL => {
                let level = opo.level?;
                let name = doc.state().levels.get(level.id)?.name.clone();
                let height = opo.inputs.get(PATH)?[0][2];
                Some((name, height, level.reaches_above))
            }
            _ => None,
        })
        .collect()
}

/// Imports `model` into `doc`.
fn import_into(doc: &mut Document, model: &Model) {
    with_wall_type(doc);
    curva_3dm::import::import(model, doc);
}

#[test]
fn a_file_level_the_document_has_is_reused() {
    let model = file(
        Unit::Millimetres,
        &[("Ground floor", 0.0), ("First floor", 3000.0)],
        &[(0, false), (1, false)],
    );
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.add_level("Ground floor", 0.0).unwrap();
    doc.add_level("First floor", 3000.0).unwrap();
    let before = levels_of(&doc);
    import_into(&mut doc, &model);
    assert_eq!(
        levels_of(&doc),
        before,
        "the document's levels are unchanged"
    );
    let mut walls = walls_of(&doc);
    walls.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(
        walls,
        vec![
            ("Ground floor".to_owned(), 0.0, false),
            ("First floor".to_owned(), 3000.0, false),
        ],
        "each wall is on its own level at its own height"
    );
}

#[test]
fn a_file_level_with_the_same_name_at_another_height_is_added_as_name_2() {
    let model = file(Unit::Millimetres, &[("Ground floor", 0.0)], &[(0, false)]);
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.add_level("Ground floor", 500.0).unwrap();
    let before = levels_of(&doc);
    import_into(&mut doc, &model);
    let levels = levels_of(&doc);
    assert!(
        before.iter().all(|level| levels.contains(level)),
        "the document's own level keeps its height: {levels:?}"
    );
    assert!(
        levels.contains(&("Ground floor 2".to_owned(), 0.0)),
        "{levels:?}"
    );
    assert_eq!(levels.len(), before.len() + 1, "{levels:?}");
    assert_eq!(
        walls_of(&doc),
        vec![("Ground floor 2".to_owned(), 0.0, false)],
        "the file's wall stands at its height on the new level"
    );
}

#[test]
fn a_file_level_the_document_lacks_is_added_and_a_wall_reaching_up_keeps_doing_so() {
    let model = file(
        Unit::Millimetres,
        &[("Ground floor", 0.0), ("First floor", 3000.0)],
        &[(0, true), (1, false)],
    );
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.add_level("Ground floor", 0.0).unwrap();
    import_into(&mut doc, &model);
    assert_eq!(
        levels_of(&doc),
        vec![
            ("Ground floor".to_owned(), 0.0),
            ("First floor".to_owned(), 3000.0),
        ],
        "the missing level is added at its height"
    );
    let mut walls = walls_of(&doc);
    walls.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(
        walls,
        vec![
            ("Ground floor".to_owned(), 0.0, true),
            ("First floor".to_owned(), 3000.0, false),
        ],
        "the wall on the ground floor still reaches the level above"
    );
}

#[test]
fn a_file_in_metres_matches_a_document_in_millimetres_by_height() {
    // The file's First floor is 3.0 m, which is the document's 3000 mm: same level, reused.
    let model = file(
        Unit::Metres,
        &[("Ground floor", 0.0), ("First floor", 3.0)],
        &[(1, false)],
    );
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.add_level("Ground floor", 0.0).unwrap();
    doc.add_level("First floor", 3000.0).unwrap();
    let before = levels_of(&doc);
    import_into(&mut doc, &model);
    assert_eq!(
        levels_of(&doc),
        before,
        "3.0 m is the same height as 3000 mm"
    );
    assert_eq!(
        walls_of(&doc),
        vec![("First floor".to_owned(), 3000.0, false)],
        "the wall stands at 3000 mm on the document's level"
    );
}
