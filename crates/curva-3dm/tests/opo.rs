//! Walls and doors (OPO objects, #988) through `.3dm` files. Each goes out as an instance of its
//! built copy, so other programs show its solids and curves, with what it is built from in its
//! user text and its type in the document user text; it comes back as the object, its door in its
//! wall. A wall moved in another program comes back moved with its door, and a door moved there on
//! its own slides back onto its wall.

use curva_3dm::archive::Uuid;
use curva_3dm::model::{Geometry, Model};
use curva_document::blocks::{PLACED_AS_IS, Placement};
use curva_document::opo::{FILE_KEY, FILE_TYPE_KEY, Host, Kept, OpoObject, OpoType, PATH, Rebuilt};
use curva_document::{Document, Shape, Unit};
use curva_kernel::{Curve, Point};
use std::sync::Arc;

const WALL: &str = "IfcWall";
const DOOR: &str = "door-single-swing";

/// A stand-in for `curva-architecture`: a wall is built where it stands, as its path; a door in
/// its own frame, as a line across its 900 opening, one copy for every door.
fn build(doc: &Document, ids: &[u64]) -> Vec<Rebuilt> {
    ids.iter()
        .filter_map(|&id| {
            let object = doc.opo_object(id)?;
            Some(if object.opo_type == WALL {
                let path = object.inputs.get(PATH)?.clone();
                Rebuilt {
                    object: id,
                    key: format!("wall {id}"),
                    shapes: Some(vec![Shape::Curve(Curve::polyline(path, false).ok()?)]),
                    placement: Some(PLACED_AS_IS),
                    opo_type: None,
                    plan: None,
                }
            } else {
                let key = "door 900".to_owned();
                let shapes = doc.built_copy(&key).is_none().then(|| {
                    vec![Shape::Curve(
                        Curve::line([-450.0, 0.0, 0.0], [450.0, 0.0, 0.0]).unwrap(),
                    )]
                });
                Rebuilt {
                    object: id,
                    key,
                    shapes,
                    placement: None,
                    opo_type: None,
                    plan: None,
                }
            })
        })
        .collect()
}

/// A wall 5000 long along x with a door 2000 along it, built, and their types.
fn wall_with_door() -> (Document, u64, u64) {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(build));
    for (key, bytes) in [(WALL, &b"wall type"[..]), (DOOR, &b"door type"[..])] {
        doc.add_opo_type(OpoType {
            key: key.to_owned(),
            bytes: Arc::from(bytes),
        });
    }
    let path = vec![[0.0; 3], [5000.0, 0.0, 0.0]];
    let wall = doc.add_opo(OpoObject::new(WALL).with_input(PATH, path));
    let door = doc.add_opo(OpoObject::new(DOOR).hosted(Host::new(wall, 2000.0)));
    doc.refresh_history();
    (doc, wall, door)
}

/// The model (or only the objects `only`) written to a `.3dm` file's bytes, after `change` to what
/// is written, and opened again.
fn through_a_file(
    doc: &Document,
    only: Option<&[u64]>,
    change: impl FnOnce(&mut Model),
) -> Document {
    let (mut model, report) = curva_3dm::export::export_document(doc, only);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    change(&mut model);
    let bytes = curva_3dm::write::write(&model);
    curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap()).0
}

/// OPO objects with their numbers.
type Numbered = Vec<(u64, OpoObject)>;

/// A model's walls and doors, by number.
fn walls_and_doors(doc: &Document) -> (Numbered, Numbered) {
    (doc.state().objects.iter())
        .filter_map(|o| match &o.shape {
            Shape::Opo(opo) => Some((o.id, opo.clone())),
            _ => None,
        })
        .partition(|(_, opo)| opo.opo_type == WALL)
}

fn origin(m: &Placement) -> Point {
    [m[3][0], m[3][1], m[3][2]]
}

/// Whether a file's object was written for an object of the type `kind`.
fn of_kind(object: &curva_3dm::model::Object, kind: &str) -> bool {
    (object.attributes.user_text.iter())
        .filter(|(key, _)| key == FILE_KEY)
        .filter_map(|(_, text)| Kept::from_text(text))
        .any(|kept| kept.object.opo_type == kind)
}

/// An instance moved by `by`; openNURBS keeps the move in the last column.
fn move_instance(object: &mut curva_3dm::model::Object, by: Point) {
    if let Geometry::Instance { xform, .. } = &mut object.geometry {
        for (row, by) in xform.iter_mut().zip(by) {
            row[3] += by;
        }
    }
}

/// Moves the instances written for objects of the type `kind` by `by`, as Move does in Rhino 8
/// (measured: the instance keeps its id and its user text).
fn moved_in_the_file(model: &mut Model, kind: &str, by: Point) {
    for object in model.objects.iter_mut().filter(|o| of_kind(o, kind)) {
        move_instance(object, by);
    }
}

/// Copies the instances written for objects of the type `kind`, moved by `by`, as Copy does in
/// Rhino 8 (measured: the copy gets an id of its own and the same user text).
fn copied_in_the_file(model: &mut Model, kind: &str, by: Point) {
    let originals: Vec<_> = (model.objects.iter())
        .filter(|o| of_kind(o, kind))
        .cloned()
        .collect();
    for (seed, mut copy) in (0..).zip(originals) {
        copy.attributes.id = Uuid::fresh(seed);
        move_instance(&mut copy, by);
        model.objects.push(copy);
    }
}

#[test]
fn a_wall_and_its_door_come_back_from_a_3dm_file() {
    let (doc, _, _) = wall_with_door();
    let back = through_a_file(&doc, None, |_| {});
    let (walls, doors) = walls_and_doors(&back);
    assert_eq!((walls.len(), doors.len()), (1, 1));
    let (wall, wall_object) = &walls[0];
    assert_eq!(wall_object.inputs[PATH], vec![[0.0; 3], [5000.0, 0.0, 0.0]]);
    let host = doors[0].1.host.unwrap();
    assert_eq!((host.wall, host.distance), (*wall, 2000.0));
    assert_eq!(origin(&doors[0].1.placement), [2000.0, 0.0, 0.0]);
    // The types come back with their bytes; Curva's own text is not left as the user's.
    assert_eq!(back.opo_type(WALL).unwrap().bytes.as_ref(), b"wall type");
    assert_eq!(back.opo_type(DOOR).unwrap().bytes.as_ref(), b"door type");
    assert!(
        (back.state().document_text.keys()).all(|key| !key.starts_with(FILE_TYPE_KEY)),
        "{:?}",
        back.state().document_text
    );
    assert!((back.state().objects.iter()).all(|o| !o.user_text.contains_key(FILE_KEY)));
    // Their built copies are the document's own again, left out of the block lists.
    assert_eq!(
        (back.definitions().iter())
            .filter(|d| d.opo.is_some())
            .count(),
        2
    );
    // Opening says what came in.
    let (model, _) = curva_3dm::export::export_document(&doc, None);
    let (_, report) = curva_3dm::import::open(&model);
    assert_eq!(
        report.brought,
        vec![("walls, doors and other OPO objects".to_owned(), 2)]
    );
}

#[test]
fn a_wall_moved_in_another_program_comes_back_moved_with_its_door() {
    let (doc, _, _) = wall_with_door();
    let back = through_a_file(&doc, None, |model| {
        moved_in_the_file(model, WALL, [0.0, 1000.0, 0.0]);
    });
    let (walls, doors) = walls_and_doors(&back);
    assert_eq!(
        walls[0].1.inputs[PATH],
        vec![[0.0, 1000.0, 0.0], [5000.0, 1000.0, 0.0]]
    );
    assert_eq!(doors[0].1.host.unwrap().distance, 2000.0);
    assert_eq!(origin(&doors[0].1.placement), [2000.0, 1000.0, 0.0]);
}

#[test]
fn a_door_moved_on_its_own_in_another_program_slides_back_onto_its_wall() {
    let (doc, _, _) = wall_with_door();
    let back = through_a_file(&doc, None, |model| {
        moved_in_the_file(model, DOOR, [500.0, 300.0, 0.0]);
    });
    let (walls, doors) = walls_and_doors(&back);
    assert_eq!(walls[0].1.inputs[PATH], vec![[0.0; 3], [5000.0, 0.0, 0.0]]);
    assert_eq!(doors[0].1.host.unwrap().distance, 2500.0);
    assert_eq!(origin(&doors[0].1.placement), [2500.0, 0.0, 0.0]);
}

#[test]
fn a_door_copied_along_a_wall_moved_in_rhino_comes_back_as_a_second_door_in_it() {
    // As measured in Rhino 8 on a file Curva wrote: the wall moved 1000 across and its door copied
    // 1000 along. Rhino leaves the copy where the wall was; it slides onto the wall.
    let (doc, _, _) = wall_with_door();
    let back = through_a_file(&doc, None, |model| {
        moved_in_the_file(model, WALL, [0.0, 1000.0, 0.0]);
        copied_in_the_file(model, DOOR, [1000.0, 0.0, 0.0]);
    });
    let (walls, doors) = walls_and_doors(&back);
    let wall = walls[0].0;
    let mut placed: Vec<(f64, Point)> = (doors.iter())
        .map(|(_, door)| {
            let host = door.host.unwrap();
            assert_eq!(host.wall, wall);
            (host.distance, origin(&door.placement))
        })
        .collect();
    placed.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(
        placed,
        vec![
            (2000.0, [2000.0, 1000.0, 0.0]),
            (3000.0, [3000.0, 1000.0, 0.0])
        ]
    );
}

#[test]
fn a_wall_and_its_door_imported_into_a_model_in_metres_keep_their_size() {
    let (doc, _, _) = wall_with_door();
    let (model, _) = curva_3dm::export::export_document(&doc, None);
    let mut into = Document::default();
    into.set_unit(Unit::Metres, false);
    into.set_opo_builder(Some(build));
    curva_3dm::import::import(&model, &mut into);
    into.refresh_history();
    let (walls, doors) = walls_and_doors(&into);
    assert_eq!(walls[0].1.inputs[PATH], vec![[0.0; 3], [5.0, 0.0, 0.0]]);
    let host = doors[0].1.host.unwrap();
    assert_eq!((host.wall, host.distance), (walls[0].0, 2.0));
    assert_eq!(origin(&doors[0].1.placement), [2.0, 0.0, 0.0]);
    // The door draws at its size: its built copy came in scaled once (#1012).
    let door = Shape::Opo(doors[0].1.clone()).as_instance().unwrap();
    let ends: Vec<Point> = (into.instance_shapes(&door).into_iter())
        .filter_map(|(shape, _)| match shape {
            Shape::Curve(curve) => curve.divided(1).ok(),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(ends.len(), 2);
    for (end, x) in ends.iter().zip([1.55, 2.45]) {
        assert!((end[0] - x).abs() < 1e-9 && end[1].abs() < 1e-9, "{ends:?}");
    }
}

#[test]
fn a_door_written_without_its_wall_comes_back_in_no_wall() {
    let (doc, _, door) = wall_with_door();
    let back = through_a_file(&doc, Some(&[door]), |_| {});
    let (walls, doors) = walls_and_doors(&back);
    assert!(walls.is_empty());
    assert_eq!(doors.len(), 1);
    assert!(doors[0].1.host.is_none());
    assert_eq!(origin(&doors[0].1.placement), [2000.0, 0.0, 0.0]);
    // Only the type it uses goes into the file.
    assert!(back.opo_type(WALL).is_none());
    assert!(back.opo_type(DOOR).is_some());
}

/// A wall on level 2 with its door, in a model in millimetres or in metres.
fn wall_on_level_two(unit: Unit) -> (Document, u64, u64, u64) {
    let scale = if unit == Unit::Metres { 0.001 } else { 1.0 };
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    doc.set_opo_builder(Some(build));
    for (key, bytes) in [(WALL, &b"wall type"[..]), (DOOR, &b"door type"[..])] {
        doc.add_opo_type(OpoType {
            key: key.to_owned(),
            bytes: Arc::from(bytes),
        });
    }
    doc.add_level("Ground floor", 0.0).unwrap();
    let level_two = doc.add_level("Level 2", 3000.0 * scale).unwrap();
    let path = vec![[0.0; 3], [5000.0 * scale, 0.0, 0.0]];
    let wall = doc.add_opo(OpoObject::new(WALL).with_input(PATH, path));
    assert!(doc.put_on_level(wall, Some(level_two)));
    let door = doc.add_opo(OpoObject::new(DOOR).hosted(Host::new(wall, 2000.0 * scale)));
    doc.refresh_history();
    (doc, wall, level_two, door)
}

#[test]
fn a_wall_and_its_door_on_level_two_come_back_on_it_in_millimetres_and_metres() {
    for unit in [Unit::Millimetres, Unit::Metres] {
        let (doc, _wall, level_two, _door) = wall_on_level_two(unit);
        let back = through_a_file(&doc, None, |_| {});
        let (walls, doors) = walls_and_doors(&back);
        assert_eq!((walls.len(), doors.len()), (1, 1), "{unit:?}");
        let on = walls[0].1.level.expect("the wall keeps its level");
        assert_eq!(on.id, level_two, "{unit:?}: the same level id");
        let level = back
            .state()
            .levels
            .get(on.id)
            .expect("the level comes back");
        assert_eq!(level.name, "Level 2", "{unit:?}");
        let host = doors[0].1.host.unwrap();
        assert_eq!(host.wall, walls[0].0, "{unit:?}: the door is in its wall");
    }
}

#[test]
fn a_wall_stretched_unevenly_in_another_program_stays_as_that_program_drew_it() {
    let (doc, _, _) = wall_with_door();
    let (mut model, _) = curva_3dm::export::export_document(&doc, None);
    for object in model.objects.iter_mut().filter(|o| of_kind(o, WALL)) {
        if let Geometry::Instance { xform, .. } = &mut object.geometry {
            // Twice as long along x only: not a move, a turn or an even scale.
            for c in xform[0].iter_mut().take(3) {
                *c *= 2.0;
            }
        }
    }
    let bytes = curva_3dm::write::write(&model);
    let (back, report) = curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap());
    let (walls, doors) = walls_and_doors(&back);
    assert!(
        walls.is_empty() && doors.is_empty(),
        "the wall and its door stay Rhino's shapes"
    );
    assert_eq!(
        report.notes.len(),
        2,
        "the report says what was kept as drawn: {:?}",
        report.notes
    );
}

#[test]
fn a_wall_turned_and_evenly_scaled_in_another_program_is_still_an_opo_wall() {
    let (doc, _, _) = wall_with_door();
    let (mut model, _) = curva_3dm::export::export_document(&doc, None);
    for object in model.objects.iter_mut().filter(|o| of_kind(o, WALL)) {
        if let Geometry::Instance { xform, .. } = &mut object.geometry {
            // Turned a quarter turn about z and scaled by 2 evenly.
            let turned = [
                [0.0, 2.0, 0.0, 0.0],
                [-2.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 2.0, 0.0],
            ];
            for (row, t) in xform.iter_mut().take(3).zip(turned) {
                row[..3].copy_from_slice(&t[..3]);
            }
        }
    }
    let bytes = curva_3dm::write::write(&model);
    let (back, _) = curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap());
    let (walls, doors) = walls_and_doors(&back);
    assert_eq!((walls.len(), doors.len()), (1, 1));
}

/// A file that already has walls takes a second file's wall and door: the door sits in the wall it
/// came with, not in one of the file's own walls.
#[test]
fn a_door_imported_into_a_file_with_walls_sits_in_its_own_wall() {
    let (source, _, _) = wall_with_door();
    let (model, _) = curva_3dm::export::export_document(&source, None);
    let mut target = Document::default();
    target.set_opo_builder(Some(build));
    for (key, bytes) in [(WALL, &b"wall type"[..]), (DOOR, &b"door type"[..])] {
        target.add_opo_type(OpoType {
            key: key.to_owned(),
            bytes: Arc::from(bytes),
        });
    }
    for y in [-5000.0, 3000.0] {
        target
            .add_opo(OpoObject::new(WALL).with_input(PATH, vec![[0.0, y, 0.0], [5000.0, y, 0.0]]));
    }
    curva_3dm::import::import(&model, &mut target);
    target.refresh_history();
    let (walls, doors) = walls_and_doors(&target);
    assert_eq!(walls.len(), 3, "the file's two walls and the imported one");
    assert_eq!(doors.len(), 1);
    let imported = walls
        .iter()
        .find(|(_, wall)| wall.inputs[PATH][0][1] == 0.0)
        .expect("the imported wall")
        .0;
    let host = doors[0].1.host.expect("the door's host");
    assert_eq!(host.wall, imported, "the door must sit in its own wall");
}

/// A follower's record names its wall by the wall's id in its file. Exported with the wall, it comes
/// back following the wall it came in as; exported without it, the record is dropped.
#[test]
fn a_follower_comes_back_following_the_wall_it_came_with_and_drops_a_missing_one() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(build));
    for (key, bytes) in [(WALL, &b"wall type"[..]), (DOOR, &b"door type"[..])] {
        doc.add_opo_type(OpoType {
            key: key.to_owned(),
            bytes: Arc::from(bytes),
        });
    }
    let wall =
        doc.add_opo(OpoObject::new(WALL).with_input(PATH, vec![[0.0; 3], [5000.0, 0.0, 0.0]]));
    let mut follower =
        OpoObject::new(WALL).with_input(PATH, vec![[0.0, 3000.0, 0.0], [5000.0, 3000.0, 0.0]]);
    follower.values.insert(
        "follows_walls".to_owned(),
        serde_json::json!({ "walls": [wall] }),
    );
    let follower = doc.add_opo(follower);
    doc.refresh_history();

    let (model, _) = curva_3dm::export::export_document(&doc, None);
    let mut target = Document::default();
    target.set_opo_builder(Some(build));
    for (key, bytes) in [(WALL, &b"wall type"[..]), (DOOR, &b"door type"[..])] {
        target.add_opo_type(OpoType {
            key: key.to_owned(),
            bytes: Arc::from(bytes),
        });
    }
    for y in [-5000.0, 9000.0] {
        target
            .add_opo(OpoObject::new(WALL).with_input(PATH, vec![[0.0, y, 0.0], [5000.0, y, 0.0]]));
    }
    curva_3dm::import::import(&model, &mut target);
    target.refresh_history();
    let (walls, _) = walls_and_doors(&target);
    let imported_wall = walls
        .iter()
        .find(|(_, w)| w.inputs[PATH][0][1] == 0.0)
        .expect("the imported wall")
        .0;
    let imported_follower = walls
        .iter()
        .find(|(_, w)| w.inputs[PATH][0][1] == 3000.0)
        .expect("the imported follower");
    let walls_of = imported_follower
        .1
        .values
        .get("follows_walls")
        .and_then(|record| record.get("walls"))
        .and_then(serde_json::Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(serde_json::Value::as_u64)
                .collect::<Vec<u64>>()
        });
    assert_eq!(walls_of, Some(vec![imported_wall]));

    // Exported without its wall, the follower keeps no record.
    let (alone, _) = curva_3dm::export::export_document(&doc, Some(&[follower]));
    let mut again = Document::default();
    again.set_opo_builder(Some(build));
    curva_3dm::import::import(&alone, &mut again);
    again.refresh_history();
    let (alone_walls, _) = walls_and_doors(&again);
    assert!(
        alone_walls
            .iter()
            .all(|(_, w)| !w.values.contains_key("follows_walls")),
        "a follower whose wall is not in the file keeps no record"
    );
}
