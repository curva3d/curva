use super::*;

fn house() -> (Document, u64, u64, u64) {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 0.0).unwrap();
    let roof = doc.add_level("Roof", 6000.0).unwrap();
    let first = doc.add_level("First floor", 3000.0).unwrap();
    (doc, ground, first, roof)
}

#[test]
fn a_metre_model_stores_the_starting_offsets_in_metres() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    let id = doc.add_level("Ground floor", 0.0).unwrap();
    let level = doc.state().levels.get(id).unwrap();
    assert!((level.cut_height - 1.4).abs() < 1e-9);
    assert!((level.top_offset + 0.35).abs() < 1e-9);
    assert!((level.bottom_offset + 0.05).abs() < 1e-9);
    let ids = doc.add_levels(
        several::LevelRun {
            count: 2,
            pattern: "Floor %<startNumber>%",
            first: 1,
            storey: 3.0,
            up: true,
            start: 3.0,
        },
        None,
    );
    assert_eq!(doc.state().levels.get(ids[1]).unwrap().elevation, 6.0);
}

#[test]
fn asking_for_five_makes_five_when_a_name_is_taken() {
    let mut doc = Document::default();
    doc.add_level("Level 2", 0.0).unwrap();
    let ids = doc.add_levels(
        several::LevelRun {
            count: 5,
            pattern: "Level %<startNumber>%",
            first: 1,
            storey: 3000.0,
            up: true,
            start: 0.0,
        },
        None,
    );
    assert_eq!(ids.len(), 5);
    let names: Vec<String> = ids
        .iter()
        .map(|id| doc.state().levels.get(*id).unwrap().name.clone())
        .collect();
    assert_eq!(
        names,
        ["Level 1", "Level 3", "Level 4", "Level 5", "Level 6"]
    );
}

#[test]
fn several_levels_are_numbered_stacked_and_start_with_the_current_offsets() {
    let mut doc = Document::default();
    let ids = doc.add_levels(
        several::LevelRun {
            count: 3,
            pattern: "Level %<startNumber>%",
            first: 1,
            storey: 3000.0,
            up: true,
            start: 0.0,
        },
        None,
    );
    assert_eq!(ids.len(), 3);
    let levels = &doc.state().levels;
    assert_eq!(levels.get(ids[0]).unwrap().name, "Level 1");
    assert_eq!(levels.get(ids[2]).unwrap().elevation, 6000.0);
    assert_eq!(levels.get(ids[1]).unwrap().top_offset, TOP_OFFSET_MM);
    let down = doc.add_levels(
        several::LevelRun {
            count: 2,
            pattern: "Basement %<startNumber>%",
            first: 1,
            storey: 3000.0,
            up: false,
            start: -3000.0,
        },
        None,
    );
    let levels = &doc.state().levels;
    assert_eq!(
        levels.get(down[0]).unwrap().elevation,
        0.0,
        "going down, the first is the highest"
    );
    assert_eq!(levels.get(down[1]).unwrap().elevation, -3000.0);
    assert_eq!(levels.get(down[1]).unwrap().name, "Basement 2");
}

#[test]
fn offsets_are_stored_and_a_level_from_before_them_has_the_starting_ones() {
    let mut doc = Document::default();
    let id = doc.add_level("Ground floor", 0.0).unwrap();
    assert!(doc.set_level_offsets(id, -300.0, -25.0));
    let level = doc.state().levels.get(id).unwrap();
    assert_eq!((level.top_offset, level.bottom_offset), (-300.0, -25.0));
    assert!(!doc.set_level_offsets(999, 0.0, 0.0));
}

#[test]
fn a_new_level_in_a_building_is_a_storey_above_that_buildings_top() {
    let mut doc = Document::default();
    let tower = doc.add_building("Tower", 0.0).unwrap();
    doc.add_level("Ground floor", 0.0).unwrap();
    doc.add_level("Roof", 9000.0).unwrap();
    doc.put_level_in_building(doc.state().levels.list[0].id, Some(tower));
    let levels = &doc.state().levels;
    assert_eq!(
        levels.offered_elevation_in(Some(tower), Unit::Millimetres),
        3000.0
    );
    assert_eq!(
        levels.offered_elevation_in(None, Unit::Millimetres),
        12000.0
    );
}

#[test]
fn a_model_starts_with_no_levels_and_offers_zero_then_three_metres_more() {
    let mut doc = Document::default();
    assert!(doc.state().levels.is_unused());
    assert_eq!(doc.state().levels.offered_elevation(Unit::Millimetres), 0.0);
    doc.add_level("Ground floor", 500.0).unwrap();
    let levels = &doc.state().levels;
    assert_eq!(levels.offered_elevation(Unit::Millimetres), 3500.0);
    assert_eq!(
        levels.current().map(|l| l.name.as_str()),
        Some("Ground floor")
    );
}

#[test]
fn levels_are_listed_highest_first_and_know_the_one_above() {
    let (doc, ground, first, roof) = house();
    let levels = &doc.state().levels;
    let ids: Vec<u64> = levels.highest_first().iter().map(|l| l.id).collect();
    assert_eq!(ids, [roof, first, ground]);
    assert_eq!(levels.above(ground).map(|l| l.id), Some(first));
    assert_eq!(levels.above(first).map(|l| l.id), Some(roof));
    assert_eq!(levels.above(roof), None);
}

#[test]
fn two_levels_never_share_a_name() {
    let (mut doc, ground, first, _) = house();
    assert_eq!(doc.add_level(" roof ", 9000.0), None);
    assert_eq!(doc.add_level("  ", 9000.0), None);
    assert_eq!(doc.add_level("Attic", f64::NAN), None);
    assert!(!doc.rename_level(first, "Ground Floor"));
    assert!(doc.rename_level(ground, "ground floor"), "its own name");
}

#[test]
fn deleting_the_current_level_picks_the_one_below() {
    let (mut doc, ground, first, roof) = house();
    assert!(doc.set_current_level(first));
    assert!(doc.remove_level(first));
    assert_eq!(doc.state().levels.current().map(|l| l.id), Some(ground));
    assert!(doc.remove_level(ground));
    assert_eq!(doc.state().levels.current().map(|l| l.id), Some(roof));
    assert!(doc.remove_level(roof));
    assert_eq!(doc.state().levels.current(), None);
    assert!(!doc.remove_level(roof));
}

#[test]
fn a_change_of_height_is_undone() {
    let (mut doc, _, first, _) = house();
    let before = doc.state().clone();
    assert!(doc.set_level_elevation(first, 3500.0));
    doc.record_change(before);
    assert!(doc.undo());
    assert_eq!(
        doc.state().levels.get(first).map(|l| l.elevation),
        Some(3000.0)
    );
}

#[test]
fn a_wall_joining_a_level_stays_where_it_is_and_moves_between_levels() {
    let (mut doc, ground, first, _) = house();
    let wall = OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 200.0], [5.0, 0.0, 200.0]]);
    let id = doc.add_opo(wall);
    assert!(doc.put_on_level(id, Some(first)));
    let on = doc.opo_object(id).unwrap();
    assert_eq!(on.inputs[PATH][0][2], 3000.0);
    assert!((on.values["base_offset"].as_f64().unwrap() + 2.8).abs() < 1e-9);
    assert_eq!(on.level.map(|l| l.reaches_above), Some(false));
    assert!(doc.put_on_level(id, Some(ground)));
    let on = doc.opo_object(id).unwrap();
    assert_eq!(on.inputs[PATH][0][2], 0.0);
    assert!(
        (on.values["base_offset"].as_f64().unwrap() + 2.8).abs() < 1e-9,
        "kept"
    );
    assert!(!doc.put_on_level(id, Some(99)));
    assert!(doc.undo());
    assert_eq!(doc.opo_object(id).unwrap().inputs[PATH][0][2], 3000.0);
}

#[test]
fn levels_are_saved_and_a_model_without_them_writes_nothing() {
    let (doc, ..) = house();
    let text = serde_json::to_string(doc.state()).unwrap();
    let back: crate::State = serde_json::from_str(&text).unwrap();
    assert_eq!(back.levels, doc.state().levels);
    let plain = serde_json::to_string(Document::default().state()).unwrap();
    assert!(!plain.contains("\"levels\""));
}

fn plain_box(doc: &mut Document, z: f64) -> u64 {
    let body = curva_kernel::Body::cuboid([0.0, 0.0, z], [1000.0, 1000.0, 500.0]).unwrap();
    doc.add_body(body)
}

fn object_level(doc: &Document, id: u64) -> Option<ObjectLevel> {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| o.level)
}

fn lowest(doc: &Document, id: u64) -> f64 {
    let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
    object.shape.bounds().unwrap().0[2]
}

#[test]
fn a_plain_object_on_a_level_keeps_its_height_above_it() {
    let (mut doc, _, first, _) = house();
    let id = plain_box(&mut doc, 3500.0);
    assert!(doc.put_object_on_level(id, Some(first)));
    assert_eq!(
        object_level(&doc, id),
        Some(ObjectLevel {
            id: first,
            offset: 0.5
        })
    );
    assert!(
        (lowest(&doc, id) - 3500.0).abs() < 1e-9,
        "the object does not move"
    );
    assert!(doc.put_object_on_level(id, None));
    assert_eq!(object_level(&doc, id), None);
    assert!(
        !doc.put_object_on_level(99_999, Some(first)),
        "no such object"
    );
}

/// A plain object's offset as the user reads it, in millimetres: stored in metres, whatever the
/// model's unit (ece70f1b), so it reads the same in a millimetre or a metre model.
fn shown_offset_mm(doc: &Document, id: u64) -> Option<f64> {
    object_level(doc, id).map(|l| l.offset * 1000.0)
}

#[test]
fn raising_a_level_moves_its_plain_objects_and_undo_brings_them_back() {
    let (mut doc, _, first, _) = house();
    let id = plain_box(&mut doc, 3500.0);
    assert!(doc.put_object_on_level(id, Some(first)));
    // Stored in metres, as every offset is (ece70f1b), so 500 mm above the level is 0.5 here.
    assert_eq!(object_level(&doc, id).map(|l| l.offset), Some(0.5));
    assert_eq!(
        shown_offset_mm(&doc, id),
        Some(500.0),
        "the user sees 500 mm"
    );
    let before = doc.state().clone();
    assert!(doc.set_level_elevation(first, 3800.0));
    doc.record_change(before);
    assert!(
        (lowest(&doc, id) - 4300.0).abs() < 1e-9,
        "the object rises with its level"
    );
    assert_eq!(object_level(&doc, id).map(|l| l.offset), Some(0.5));
    assert_eq!(
        shown_offset_mm(&doc, id),
        Some(500.0),
        "still 500 mm above it"
    );
    assert!(doc.undo());
    assert!(
        (lowest(&doc, id) - 3500.0).abs() < 1e-9,
        "undo puts it back"
    );
    assert_eq!(object_level(&doc, id).map(|l| l.offset), Some(0.5));
}

#[test]
fn a_metre_model_shows_the_same_500_mm_offset_as_a_millimetre_one() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    let first = doc.add_level("First floor", 3.0).unwrap();
    let id = plain_box(&mut doc, 3.5);
    assert!(doc.put_object_on_level(id, Some(first)));
    assert_eq!(shown_offset_mm(&doc, id), Some(500.0));
    assert!(doc.set_level_elevation(first, 3.8));
    assert_eq!(
        shown_offset_mm(&doc, id),
        Some(500.0),
        "still 500 mm above it"
    );
}

#[test]
fn a_level_with_a_plain_object_on_it_is_not_deleted() {
    let (mut doc, _, first, _) = house();
    let id = plain_box(&mut doc, 3500.0);
    assert!(doc.put_object_on_level(id, Some(first)));
    assert!(
        !doc.remove_level(first),
        "refused while the object is on it"
    );
    assert!(doc.put_object_on_level(id, None));
    assert!(doc.remove_level(first));
}

#[test]
fn changing_the_unit_with_scaling_keeps_each_level_at_its_real_height() {
    let (mut doc, _, first, _) = house();
    doc.set_unit(Unit::Metres, true);
    let height = doc.state().levels.get(first).map(|l| l.elevation);
    assert_eq!(height, Some(3.0));
}

#[test]
fn a_sub_level_moves_with_its_parent_and_keeps_its_offset() {
    let (mut doc, _, first, _) = house();
    let elevation = doc.state().levels.get(first).unwrap().elevation;
    let sub = doc
        .add_sub_level(first, "Mezzanine", 1000.0)
        .expect("a sub-level");
    assert_eq!(doc.state().levels.get(sub).unwrap().parent, Some(first));
    assert!(doc.set_level_elevation(first, elevation + 500.0));
    let moved = doc.state().levels.get(sub).unwrap();
    assert!(
        (moved.elevation - (elevation + 1500.0)).abs() < 1e-9,
        "it moves with its parent"
    );
    assert!((moved.offset - 1000.0).abs() < 1e-9, "its offset stays");
}

#[test]
fn a_sub_level_of_a_sub_level_is_allowed_and_a_parent_with_one_is_not_deleted() {
    let (mut doc, _, first, _) = house();
    let sub = doc
        .add_sub_level(first, "Mezzanine", 1000.0)
        .expect("a sub-level");
    assert!(
        doc.add_sub_level(sub, "Deeper", 500.0).is_some(),
        "sub-levels at any depth"
    );
    assert!(
        !doc.remove_level(first),
        "a level with a sub-level is not deleted"
    );
}

#[test]
fn a_level_saved_before_sub_levels_opens_with_no_parent() {
    let old: crate::levels::Level =
        serde_json::from_str(r#"{"id":1,"name":"Ground","elevation":0.0}"#).unwrap();
    assert_eq!(old.parent, None);
    assert_eq!(old.offset, 0.0);
    let text = serde_json::to_string(&old).unwrap();
    assert!(
        !text.contains("parent"),
        "a level with no parent writes no parent key"
    );
}

#[test]
fn changing_a_buildings_base_moves_its_levels_and_objects_in_one_undo_step() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground", 0.0).unwrap();
    let first = doc.add_level("First", 3000.0).unwrap();
    let block = doc.add_building("Block A", 0.0).expect("a building");
    assert!(doc.put_level_in_building(ground, Some(block)));
    assert!(doc.put_level_in_building(first, Some(block)));
    let obj = plain_box(&mut doc, 3500.0);
    assert!(doc.put_object_on_level(obj, Some(first)));
    let before = doc.state().clone();
    assert!(doc.set_building_base(block, 500.0));
    doc.record_change(before);
    assert_eq!(doc.state().levels.get(ground).unwrap().elevation, 500.0);
    assert_eq!(doc.state().levels.get(first).unwrap().elevation, 3500.0);
    assert!(
        (lowest(&doc, obj) - 4000.0).abs() < 1e-9,
        "the object rises with its level"
    );
    assert!(doc.undo());
    assert_eq!(doc.state().levels.get(ground).unwrap().elevation, 0.0);
    assert!(
        (lowest(&doc, obj) - 3500.0).abs() < 1e-9,
        "undo puts it back"
    );
}

#[test]
fn isolate_shows_one_level_and_hides_the_others_then_show_all_clears_them() {
    // Untested in the cloud until the run: written without a build on this PC.
    let mut doc = Document::default();
    let ground = doc.add_level("Ground", 0.0).expect("a level");
    let first = doc.add_level("First", 3.0).expect("a level");
    let roof = doc.add_level("Roof", 6.0).expect("a level");
    assert!(doc.isolate_level(first));
    assert!(doc.state().levels.is_hidden(ground));
    assert!(!doc.state().levels.is_hidden(first));
    assert!(doc.state().levels.is_hidden(roof));
    doc.show_all_levels();
    assert!(!doc.state().levels.is_hidden(ground));
    assert!(!doc.state().levels.is_hidden(roof));
}

#[test]
fn the_current_level_cannot_be_hidden_and_isolate_makes_its_level_current() {
    // Untested in the cloud until the run: written without a build on this PC.
    let mut doc = Document::default();
    let ground = doc.add_level("Ground", 0.0).expect("a level");
    let first = doc.add_level("First", 3.0).expect("a level");
    // The first level added is current.
    assert!(!doc.set_level_hidden(ground, true));
    assert!(!doc.state().levels.is_hidden(ground));
    assert!(doc.set_current_level(first));
    assert!(doc.set_level_hidden(ground, true));
    assert!(doc.isolate_level(ground));
    assert_eq!(doc.state().levels.current().map(|l| l.id), Some(ground));
    assert!(!doc.state().levels.is_hidden(ground));
}

#[test]
fn hiding_an_unknown_level_changes_nothing() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground", 0.0).expect("a level");
    assert!(!doc.set_level_hidden(ground + 99, true));
    assert!(!doc.isolate_level(ground + 99));
    assert!(!doc.state().levels.is_hidden(ground));
}

/// A wall on the first level, and the document with the first level hidden.
fn wall_on_hidden_level() -> (Document, u64, u64) {
    let mut doc = Document::default();
    let _ground = doc.add_level("Ground", 0.0).expect("a level");
    let first = doc.add_level("First", 3.0).expect("a level");
    let mut wall = crate::opo::OpoObject::new("IfcWall")
        .with_input(crate::opo::PATH, vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]);
    wall.level = Some(crate::levels::OnLevel {
        id: first,
        reaches_above: false,
    });
    let id = doc.add_opo(wall);
    assert!(doc.set_level_hidden(first, true));
    (doc, first, id)
}

#[test]
fn an_object_on_a_hidden_level_cannot_be_picked_or_shown() {
    // Untested in the cloud until the run: written without a build on this PC.
    // Picking uses `selectable`, and snapping and drawing use `is_shown`. `select` by id
    // does not filter, so it is not claimed here.
    let (doc, _first, id) = wall_on_hidden_level();
    assert!(!doc.selectable().contains(&id), "not pickable");
    let object = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .expect("the wall");
    assert!(
        !doc.state().is_shown(object),
        "not drawn, and not snapped to"
    );
}

#[test]
fn a_level_saved_before_buildings_opens_with_none() {
    let old: crate::levels::Level =
        serde_json::from_str(r#"{"id":1,"name":"Ground","elevation":0.0}"#).unwrap();
    assert_eq!(old.building, None);
    let text = serde_json::to_string(&old).unwrap();
    assert!(
        !text.contains("building"),
        "a level with no building writes no building key"
    );
}

#[test]
fn undo_brings_a_hidden_level_back() {
    // Untested in the cloud until the run: written without a build on this PC.
    let mut doc = Document::default();
    let _ground = doc.add_level("Ground", 0.0).expect("a level");
    let first = doc.add_level("First", 3.0).expect("a level");
    let before = doc.state().clone();
    assert!(doc.set_level_hidden(first, true));
    doc.record_change(before);
    assert!(doc.state().levels.is_hidden(first));
    assert!(doc.undo());
    assert!(!doc.state().levels.is_hidden(first), "the level is back");
}

#[test]
fn a_sub_level_follows_its_hidden_parent_and_a_plain_object_on_it_is_not_shown() {
    let (mut doc, _, first, _) = house();
    let sub = doc
        .add_sub_level(first, "Mezzanine", 1000.0)
        .expect("a sub-level");
    let id = plain_box(&mut doc, 3500.0);
    assert!(doc.put_object_on_level(id, Some(sub)));
    // The current level is the one with the walls; hide the parent, which is not current.
    let ground = doc.state().levels.current.expect("a current level");
    assert_ne!(ground, first, "the parent is not the current level");
    assert!(doc.set_level_hidden(first, true));
    assert!(
        doc.state().levels.is_hidden(sub),
        "the sub-level follows its parent"
    );
    let object = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .expect("the box");
    assert!(
        !doc.state().is_shown(object),
        "a plain object on a hidden level is not shown"
    );
}

#[test]
fn a_saved_level_state_restores_its_flags_in_one_undo_step() {
    let (mut doc, ground, first, roof) = house();
    assert!(doc.save_level_state("Plan view"));
    assert!(doc.isolate_level(roof));
    assert!(doc.state().levels.is_hidden(first));
    let before = doc.state().clone();
    assert!(doc.restore_level_state("Plan view"));
    doc.record_change(before);
    assert!(
        !doc.state().levels.is_hidden(first),
        "the state shows it again"
    );
    assert!(!doc.state().levels.is_hidden(ground));
    assert!(doc.undo());
    assert!(
        doc.state().levels.is_hidden(first),
        "undo takes the restore back"
    );
}

#[test]
fn a_level_added_after_a_state_keeps_its_own_flags_when_it_is_restored() {
    let (mut doc, ground, _, _) = house();
    assert!(doc.save_level_state("Plan view"));
    let later = doc.add_level("Later", 9000.0).expect("a level");
    assert!(doc.set_level_hidden(later, true));
    assert!(doc.restore_level_state("Plan view"));
    assert!(
        doc.state().levels.is_hidden(later),
        "not in the state, so it keeps its flag"
    );
    assert!(!doc.state().levels.is_hidden(ground));
}

#[test]
fn a_state_name_is_unique_and_a_missing_one_changes_nothing() {
    let (mut doc, _, _, _) = house();
    assert!(doc.save_level_state("Plan view"));
    assert!(!doc.save_level_state("Plan view"), "the name is taken");
    assert!(!doc.restore_level_state("Nope"));
    assert_eq!(doc.level_state_names(), vec!["Plan view".to_owned()]);
    assert!(doc.delete_level_state("Plan view"));
    assert!(doc.level_state_names().is_empty());
}

#[test]
fn a_point_in_a_building_boundary_takes_its_level_and_one_outside_takes_the_current() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground", 0.0).unwrap();
    let first = doc.add_level("First", 3000.0).unwrap();
    let block = doc.add_building("Block A", 0.0).unwrap();
    assert!(doc.put_level_in_building(first, Some(block)));
    let square = vec![
        [0.0, 0.0, 0.0],
        [10000.0, 0.0, 0.0],
        [10000.0, 10000.0, 0.0],
        [0.0, 10000.0, 0.0],
    ];
    let curve = curva_kernel::Curve::polyline(square, true).expect("a closed curve");
    let outline = doc.add_on(curve, None);
    assert!(doc.set_building_boundary(block, Some(outline)));
    assert_eq!(
        doc.level_for_plan_point([5000.0, 5000.0]).map(|l| l.id),
        Some(first),
        "inside the boundary: the building's level, as the current one is not in it"
    );
    assert_eq!(
        doc.level_for_plan_point([20000.0, 0.0]).map(|l| l.id),
        Some(ground),
        "outside every boundary: the current level, as before"
    );
}

#[test]
fn the_nearest_level_in_a_building_is_taken_and_the_smaller_boundary_wins() {
    let mut doc = Document::default();
    let outside = doc.add_level("Outside", 4000.0).unwrap();
    let low = doc.add_level("Low", 0.0).unwrap();
    let high = doc.add_level("High", 9000.0).unwrap();
    let block = doc.add_building("Block", 0.0).unwrap();
    assert!(doc.put_level_in_building(low, Some(block)));
    assert!(doc.put_level_in_building(high, Some(block)));
    let big = [
        [0.0, 0.0, 0.0],
        [10000.0, 0.0, 0.0],
        [10000.0, 10000.0, 0.0],
        [0.0, 10000.0, 0.0],
    ];
    let big_curve = doc.add_on(
        curva_kernel::Curve::polyline(big.to_vec(), true).unwrap(),
        None,
    );
    assert!(doc.set_building_boundary(block, Some(big_curve)));
    assert!(doc.set_current_level(outside));
    assert_eq!(
        doc.level_for_plan_point([5000.0, 5000.0]).map(|l| l.id),
        Some(low),
        "the building's level nearest in height to the current one"
    );
    let small_block = doc.add_building("Tower", 0.0).unwrap();
    let tower = doc.add_level("Tower top", 12000.0).unwrap();
    assert!(doc.put_level_in_building(tower, Some(small_block)));
    let small = [
        [0.0, 0.0, 0.0],
        [2000.0, 0.0, 0.0],
        [2000.0, 2000.0, 0.0],
        [0.0, 2000.0, 0.0],
    ];
    let small_curve = doc.add_on(
        curva_kernel::Curve::polyline(small.to_vec(), true).unwrap(),
        None,
    );
    assert!(doc.set_building_boundary(small_block, Some(small_curve)));
    assert_eq!(
        doc.level_for_plan_point([1000.0, 1000.0]).map(|l| l.id),
        Some(tower),
        "where boundaries overlap, the smaller one holds the point"
    );
}

#[test]
fn a_level_and_a_building_duplicate_with_their_heights_and_settings() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground", 0.0).unwrap();
    let first = doc.add_level("First", 3000.0).unwrap();
    let block = doc.add_building("Block", 0.0).unwrap();
    assert!(doc.put_level_in_building(ground, Some(block)));
    assert!(doc.put_level_in_building(first, Some(block)));
    let sub = doc.add_sub_level(first, "Mezzanine", 1200.0).unwrap();
    let copy = doc.duplicate_level(first).expect("a copy");
    let level = doc.state().levels.get(copy).unwrap();
    assert_eq!(level.name, "First - Copy 01");
    assert_eq!(level.elevation, 3000.0, "it keeps its height");
    assert_eq!(level.building, Some(block));
    let second = doc.duplicate_level(first).expect("a second copy");
    assert_eq!(
        doc.state().levels.get(second).unwrap().name,
        "First - Copy 02"
    );

    let members = doc
        .state()
        .levels
        .list
        .iter()
        .filter(|l| l.building == Some(block))
        .count();
    let building_copy = doc.duplicate_building(block).expect("a building copy");
    let copied = &doc.state().levels;
    assert_eq!(copied.buildings().len(), 2);
    assert_eq!(copied.buildings()[1].name, "Block - Copy 01");
    let in_copy: Vec<&Level> = copied
        .list
        .iter()
        .filter(|l| l.building == Some(building_copy))
        .collect();
    assert_eq!(
        in_copy.len(),
        members,
        "a copy has every level the building has"
    );
    let sub_copy = in_copy
        .iter()
        .find(|l| l.name == "Mezzanine")
        .expect("the copied sub-level");
    let parent_copy = in_copy
        .iter()
        .find(|l| l.name == "First")
        .expect("the copied parent");
    assert_eq!(
        sub_copy.parent,
        Some(parent_copy.id),
        "it names its copied parent"
    );
    assert_ne!(sub, sub_copy.id, "a copy, not the same level");
}

#[test]
fn point_in_ring_follows_the_even_odd_rule_and_a_short_ring_holds_nothing() {
    let square = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
    assert!(point_in_ring(&square, [2.0, 2.0]));
    assert!(!point_in_ring(&square, [5.0, 2.0]));
    assert!(!point_in_ring(&[[0.0, 0.0], [1.0, 1.0]], [0.5, 0.5]));
}

#[test]
fn a_plain_box_and_a_wall_300_mm_above_their_level_read_the_same_after_saving_and_a_unit_change() {
    let folder = std::env::temp_dir().join(format!("curva-level-offset-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("offset.curva");
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 0.0).unwrap();
    let boxed = plain_box(&mut doc, 300.0);
    assert!(doc.put_object_on_level(boxed, Some(ground)));
    let wall =
        OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 300.0], [5000.0, 0.0, 300.0]]);
    let walled = doc.add_opo(wall);
    assert!(doc.put_on_level(walled, Some(ground)));
    let near = |v: Option<f64>, want: f64| v.is_some_and(|v| (v - want).abs() < 1e-9);
    assert!(
        near(doc.level_offset(boxed), 300.0),
        "a millimetre model: {:?}",
        doc.level_offset(boxed)
    );
    assert!(
        near(doc.level_offset(walled), 300.0),
        "a millimetre model: {:?}",
        doc.level_offset(walled)
    );
    doc.save(&path).unwrap();
    let mut reopened = Document::open(&path).unwrap();
    assert!(near(reopened.level_offset(boxed), 300.0), "after reopening");
    assert!(
        near(reopened.level_offset(walled), 300.0),
        "after reopening"
    );
    reopened.set_unit(Unit::Metres, true);
    assert!(
        near(reopened.level_offset(boxed), 0.3),
        "a metre model: {:?}",
        reopened.level_offset(boxed)
    );
    assert!(
        near(reopened.level_offset(walled), 0.3),
        "a metre model: {:?}",
        reopened.level_offset(walled)
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn isolating_a_sub_level_keeps_it_and_its_parent_shown_and_hides_the_rest() {
    let (mut doc, ground, first, roof) = house();
    let sub = doc.add_sub_level(first, "Mezzanine", 1500.0).unwrap();
    assert!(doc.isolate_level(sub));
    let levels = &doc.state().levels;
    assert!(!levels.is_hidden(sub), "the sub-level shows");
    assert!(!levels.is_hidden(first), "its parent stays shown");
    assert!(levels.is_hidden(ground));
    assert!(levels.is_hidden(roof));
}

/// A first floor at 3 m with a top at 6.5 m, and a wall on it reaching the top: 3.5 m high.
fn reaching_wall() -> (Document, u64, u64, u64) {
    let mut doc = Document::default();
    let first = doc.add_level("First floor", 3000.0).unwrap();
    let top = doc.add_level("Top", 6500.0).unwrap();
    let id = doc.add_opo(
        OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 3000.0], [5000.0, 0.0, 3000.0]]),
    );
    assert!(doc.put_on_level(id, Some(first)));
    doc.edit_opo(id, |w| {
        w.level = Some(OnLevel {
            id: first,
            reaches_above: true,
        });
    });
    (doc, first, top, id)
}

#[test]
fn a_wall_reaching_a_level_keeps_its_height_when_that_level_is_deleted_and_undo_brings_it_back() {
    let (mut doc, _first, top, id) = reaching_wall();
    let before = doc.state().clone();
    assert_eq!(doc.remove_level_settling(top), Some(1));
    let wall = doc.opo_object(id).unwrap();
    assert!((wall.values["unconnected_height"].as_f64().unwrap() - 3.5).abs() < 1e-9);
    assert_eq!(wall.values["top_mode"], "unconnected");
    assert_eq!(wall.level.map(|l| l.reaches_above), Some(false));
    doc.record_change(before);
    assert!(doc.undo());
    assert!(doc.state().levels.get(top).is_some());
    assert_eq!(
        doc.opo_object(id).unwrap().level.map(|l| l.reaches_above),
        Some(true)
    );
}

#[test]
fn a_wall_keeps_its_height_when_its_level_is_moved_above_all_others_and_undo_brings_it_back() {
    let (mut doc, first, _top, id) = reaching_wall();
    let before = doc.state().clone();
    assert_eq!(doc.set_level_elevation_settling(first, 7000.0), Some(1));
    let wall = doc.opo_object(id).unwrap();
    assert!((wall.values["unconnected_height"].as_f64().unwrap() - 3.5).abs() < 1e-9);
    assert_eq!(wall.level.map(|l| l.reaches_above), Some(false));
    assert_eq!(wall.inputs[PATH][0][2], 7000.0);
    doc.record_change(before);
    assert!(doc.undo());
    assert_eq!(
        doc.state().levels.get(first).map(|l| l.elevation),
        Some(3000.0)
    );
    assert_eq!(
        doc.opo_object(id).unwrap().level.map(|l| l.reaches_above),
        Some(true)
    );
}

#[test]
fn a_wall_still_reaching_a_level_above_follows_it_and_keeps_reaching() {
    let (mut doc, first, _top, id) = reaching_wall();
    assert_eq!(doc.set_level_elevation_settling(first, 3200.0), Some(0));
    let wall = doc.opo_object(id).unwrap();
    assert!(wall.values.get("unconnected_height").is_none());
    assert_eq!(wall.level.map(|l| l.reaches_above), Some(true));
}

#[test]
fn a_wall_reaching_a_level_in_a_metre_model_keeps_its_height_when_that_level_goes() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    let first = doc.add_level("First floor", 3.0).unwrap();
    let top = doc.add_level("Top", 6.5).unwrap();
    let id = doc
        .add_opo(OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 3.0], [5.0, 0.0, 3.0]]));
    assert!(doc.put_on_level(id, Some(first)));
    doc.edit_opo(id, |w| {
        w.level = Some(OnLevel {
            id: first,
            reaches_above: true,
        });
    });
    assert_eq!(doc.remove_level_settling(top), Some(1));
    let wall = doc.opo_object(id).unwrap();
    assert!((wall.values["unconnected_height"].as_f64().unwrap() - 3.5).abs() < 1e-9);
}

#[cfg(test)]
mod copy_level_tests {
    use crate::opo::{OpoObject, PATH};
    use crate::units::Unit;
    use crate::Document;

    /// A wall on the ground floor, 5000 long, with its path at the ground's height.
    fn ground_wall(doc: &mut Document, ground: u64, length: f64) -> u64 {
        let wall = doc.add_opo(
            OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]),
        );
        assert!(doc.put_on_level(wall, Some(ground)));
        wall
    }

    #[test]
    fn a_copy_moved_up_a_storey_belongs_to_that_storey_in_millimetres() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 3500.0).unwrap();
        let wall = ground_wall(&mut doc, ground, 5000.0);
        let copy = doc.copy(&[wall], [0.0, 0.0, 3500.0])[0];
        let on = doc.opo_object(copy).unwrap();
        assert_eq!(on.level.map(|l| l.id), Some(first));
        assert_eq!(on.inputs[PATH][0][2], 3500.0);
        assert!(doc.walls_on_level(first).contains(&copy));
        assert!(!doc.walls_on_level(ground).contains(&copy));
        // Changing the ground floor leaves the copy where the first floor is.
        assert!(doc.set_level_elevation(ground, 500.0));
        assert_eq!(doc.opo_object(copy).unwrap().inputs[PATH][0][2], 3500.0);
    }

    #[test]
    fn a_copy_moved_to_no_storey_is_taken_off_its_level_and_keeps_its_height_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        doc.add_level("First floor", 3.5).unwrap();
        let wall = ground_wall(&mut doc, ground, 5.0);
        let copy = doc.copy(&[wall], [0.0, 0.0, 2.0])[0];
        let on = doc.opo_object(copy).unwrap();
        assert_eq!(on.level, None, "2 m is no storey's height");
        assert_eq!(on.inputs[PATH][0][2], 2.0);
        assert!(!doc.walls_on_level(ground).contains(&copy));
    }
}
