use super::*;
use crate::Document;
use curva_kernel::Curve;
use serde_json::json;

const WALL: &str = "IfcWall";
const DOOR: &str = "door-single-swing";

/// A stand-in for `curva-architecture`. A wall is built where it stands, as its path and a short
/// upright mark at each door in it, so tests can see where its openings are. A door is built in its
/// own frame, as a line across its opening as wide as its `width` (900 unless it has its own), and
/// doors alike share one copy.
fn build(doc: &Document, ids: &[u64]) -> Vec<Rebuilt> {
    ids.iter()
        .filter_map(|&id| {
            let object = doc.opo_object(id)?;
            if object.opo_type == WALL {
                let path = object.inputs.get(PATH)?.clone();
                let mut shapes = vec![Shape::Curve(Curve::polyline(path, false).ok()?)];
                for door in doc.hosted_by(id) {
                    let at = origin_of(&doc.opo_object(door)?.placement);
                    let top = [at[0], at[1], at[2] + 1.0];
                    shapes.push(Shape::Curve(Curve::line(at, top).ok()?));
                }
                Some(Rebuilt {
                    object: id,
                    key: format!("wall {id}"),
                    shapes: Some(shapes),
                    placement: Some(PLACED_AS_IS),
                    opo_type: None,
                    plan: None,
                })
            } else {
                let width = object
                    .values
                    .get("width")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(900.0);
                let key = format!("door {width}");
                let shapes = doc.built_copy(&key).is_none().then(|| {
                    let half = width / 2.0;
                    vec![Shape::Curve(
                        Curve::line([-half, 0.0, 0.0], [half, 0.0, 0.0]).unwrap(),
                    )]
                });
                Some(Rebuilt {
                    object: id,
                    key,
                    shapes,
                    placement: None,
                    opo_type: None,
                    plan: None,
                })
            }
        })
        .collect()
}

fn with_types(builder: Option<Builder>) -> Document {
    let mut doc = Document::default();
    doc.set_opo_builder(builder);
    for (key, bytes) in [(WALL, &b"wall type"[..]), (DOOR, &b"door type"[..])] {
        doc.add_opo_type(OpoType {
            key: key.to_owned(),
            bytes: Arc::from(bytes),
        });
    }
    doc
}

/// A wall 5000 long along x, and a door 2000 along it, built.
fn wall_with_door() -> (Document, u64, u64) {
    let mut doc = with_types(Some(build));
    let path = vec![[0.0; 3], [5000.0, 0.0, 0.0]];
    let wall = doc.add_opo(OpoObject::new(WALL).with_input(PATH, path));
    let door = doc.add_opo(OpoObject::new(DOOR).hosted(Host::new(wall, 2000.0)));
    doc.refresh_history();
    (doc, wall, door)
}

fn door_at(doc: &Document, door: u64) -> Point {
    origin_of(&doc.opo_object(door).unwrap().placement)
}

/// Where the stand-in builder marked the openings in a wall's built copy.
fn openings(doc: &Document, wall: u64) -> Vec<Point> {
    let built = doc.opo_object(wall).unwrap().built.unwrap();
    let copy = doc.definitions().iter().find(|d| d.id == built).unwrap();
    copy.objects[1..]
        .iter()
        .map(|o| o.curve().unwrap().sample().unwrap()[0])
        .collect()
}

/// The ends of the line a door's built copy draws, placed.
/// The ends of a door's line, placed.
fn door_line(doc: &Document, door: u64) -> Vec<Point> {
    let instance = doc.opo_object(door).unwrap().instance().unwrap();
    let shapes = doc.instance_shapes(&instance);
    let points = shapes[0].0.curve().unwrap().sample().unwrap();
    vec![points[0], points[points.len() - 1]]
}

#[test]
fn a_door_sits_in_its_wall_and_the_wall_is_built_with_its_opening() {
    let (doc, wall, door) = wall_with_door();
    assert_eq!(door_at(&doc, door), [2000.0, 0.0, 0.0]);
    assert_eq!(openings(&doc, wall), vec![[2000.0, 0.0, 0.0]]);
    assert_eq!(
        door_line(&doc, door),
        vec![[1550.0, 0.0, 0.0], [2450.0, 0.0, 0.0]]
    );
}

#[test]
fn moving_the_wall_moves_its_door_in_one_undo_step() {
    let (mut doc, wall, door) = wall_with_door();
    let before = doc.state().clone();
    doc.translate(&[wall], [0.0, 1000.0, 0.0]);
    doc.refresh_history();
    doc.record_change(before);
    assert_eq!(door_at(&doc, door), [2000.0, 1000.0, 0.0]);
    assert_eq!(openings(&doc, wall), vec![[2000.0, 1000.0, 0.0]]);
    assert!(doc.undo());
    assert_eq!(door_at(&doc, door), [2000.0, 0.0, 0.0]);
    assert_eq!(openings(&doc, wall), vec![[2000.0, 0.0, 0.0]]);
}

#[test]
fn a_door_moved_on_its_own_slides_along_its_wall() {
    let (mut doc, wall, door) = wall_with_door();
    doc.translate(&[door], [500.0, 300.0, 0.0]);
    doc.refresh_history();
    assert_eq!(door_at(&doc, door), [2500.0, 0.0, 0.0]);
    assert_eq!(doc.opo_object(door).unwrap().host.unwrap().distance, 2500.0);
    // The opening in its wall moved with it.
    assert_eq!(openings(&doc, wall), vec![[2500.0, 0.0, 0.0]]);
    // Past the end of the wall, it stops at the end.
    doc.translate(&[door], [9000.0, 0.0, 0.0]);
    doc.refresh_history();
    assert_eq!(door_at(&doc, door), [5000.0, 0.0, 0.0]);
}

#[test]
fn a_door_moved_with_its_wall_keeps_its_place_in_it() {
    let (mut doc, wall, door) = wall_with_door();
    doc.translate(&[wall, door], [1000.0, 0.0, 0.0]);
    doc.refresh_history();
    assert_eq!(door_at(&doc, door), [3000.0, 0.0, 0.0]);
    assert_eq!(doc.opo_object(door).unwrap().host.unwrap().distance, 2000.0);
}

#[test]
fn a_door_round_the_corner_of_a_wall_faces_along_its_leg() {
    let mut doc = with_types(Some(build));
    let path = vec![[0.0; 3], [5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]];
    let wall = doc.add_opo(OpoObject::new(WALL).with_input(PATH, path));
    let door = doc.add_opo(OpoObject::new(DOOR).hosted(Host::new(wall, 6000.0)));
    doc.refresh_history();
    assert_eq!(door_at(&doc, door), [5000.0, 1000.0, 0.0]);
    assert_eq!(
        door_line(&doc, door),
        vec![[5000.0, 550.0, 0.0], [5000.0, 1450.0, 0.0]]
    );
}

#[test]
fn doors_alike_share_one_built_copy_flipped_or_not() {
    let (mut doc, wall, door) = wall_with_door();
    let mut flipped = Host::new(wall, 4000.0);
    flipped.hinge_flipped = true;
    flipped.swing_flipped = true;
    let other = doc.add_opo(OpoObject::new(DOOR).hosted(flipped));
    let wide = doc.add_opo(
        OpoObject::new(DOOR)
            .with_value("width", json!(1200.0))
            .hosted(Host::new(wall, 1000.0)),
    );
    doc.refresh_history();
    let copy = |id| doc.opo_object(id).unwrap().built.unwrap();
    assert_eq!(copy(door), copy(other));
    assert_ne!(copy(door), copy(wide));
    // The flipped one is mirrored about its own middle, both ways.
    let m = doc.opo_object(other).unwrap().placement;
    assert_eq!(
        (m[0][0], m[1][1], origin_of(&m)),
        (-1.0, -1.0, [4000.0, 0.0, 0.0])
    );
    // Three copies: the wall's and two doors'.
    assert_eq!(
        doc.definitions().iter().filter(|d| d.opo.is_some()).count(),
        3
    );
    // The wall was rebuilt with all three openings.
    assert_eq!(openings(&doc, wall).len(), 3);
}

#[test]
fn a_deleted_wall_leaves_its_door_where_it_was() {
    let (mut doc, wall, door) = wall_with_door();
    doc.remove(&[wall]);
    doc.refresh_history();
    let object = doc.opo_object(door).unwrap();
    assert_eq!(object.host, None);
    assert_eq!(door_at(&doc, door), [2000.0, 0.0, 0.0]);
    // The wall's built copy went with it.
    assert_eq!(
        doc.definitions().iter().filter(|d| d.opo.is_some()).count(),
        1
    );
}

#[test]
fn a_wall_with_a_door_saves_and_reopens_with_its_types() {
    let (mut doc, _, door) = wall_with_door();
    let folder = std::env::temp_dir().join(format!("curva-opo-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("wall and door.curva");
    doc.save(&path).unwrap();
    let opened = Document::open(&path);
    std::fs::remove_dir_all(&folder).ok();
    let opened = opened.unwrap();
    assert_eq!(opened.state(), doc.state());
    assert_eq!(&*opened.opo_type(WALL).unwrap().bytes, b"wall type");
    // It opens drawn, with no builder.
    assert_eq!(
        door_line(&opened, door),
        vec![[1550.0, 0.0, 0.0], [2450.0, 0.0, 0.0]]
    );
}

#[test]
fn exploding_gives_the_built_shapes() {
    let (mut doc, _, door) = wall_with_door();
    let made = doc.explode_instances(&[door]);
    assert_eq!(made.len(), 1);
    let line = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == made[0])
        .unwrap();
    let points = line.curve().unwrap().sample().unwrap();
    assert_eq!(
        [points[0], points[points.len() - 1]],
        [[1550.0, 0.0, 0.0], [2450.0, 0.0, 0.0]]
    );
    assert!(doc.opo_object(door).is_none());
}

#[test]
fn without_a_builder_doors_still_follow_their_walls() {
    let mut doc = with_types(None);
    let path = vec![[0.0; 3], [5000.0, 0.0, 0.0]];
    let wall = doc.add_opo(OpoObject::new(WALL).with_input(PATH, path));
    let door = doc.add_opo(OpoObject::new(DOOR).hosted(Host::new(wall, 2000.0)));
    doc.refresh_history();
    doc.translate(&[wall], [0.0, 500.0, 0.0]);
    doc.refresh_history();
    assert_eq!(door_at(&doc, door), [2000.0, 500.0, 0.0]);
    assert_eq!(doc.opo_object(wall).unwrap().built, None);
}

/// The stand-in builder, also bringing each object's type as a built-in one.
fn build_bringing_types(doc: &Document, ids: &[u64]) -> Vec<Rebuilt> {
    build(doc, ids)
        .into_iter()
        .map(|made| {
            let key = doc
                .opo_object(made.object)
                .map(|o| o.opo_type.clone())
                .unwrap_or_default();
            Rebuilt {
                opo_type: Some(OpoType {
                    key,
                    bytes: Arc::from(&b"built-in"[..]),
                }),
                ..made
            }
        })
        .collect()
}

#[test]
fn a_type_the_builder_brings_fills_in_one_the_document_lacks_and_leaves_its_own() {
    // As the Wall and Door commands draw with built-in types: the document keeps them, so saved
    // files carry them; a type it holds already, as from a file, stays.
    let mut doc = Document::default();
    doc.set_opo_builder(Some(build_bringing_types));
    doc.add_opo_type(OpoType {
        key: DOOR.to_owned(),
        bytes: Arc::from(&b"door type"[..]),
    });
    let path = vec![[0.0; 3], [5000.0, 0.0, 0.0]];
    let wall = doc.add_opo(OpoObject::new(WALL).with_input(PATH, path));
    doc.add_opo(OpoObject::new(DOOR).hosted(Host::new(wall, 2000.0)));
    doc.refresh_history();
    assert_eq!(&*doc.opo_type(WALL).unwrap().bytes, b"built-in");
    assert_eq!(&*doc.opo_type(DOOR).unwrap().bytes, b"door type");
    assert_eq!(doc.opo_types().len(), 2);
}

/// The first point of each shape of a wall's built copy, placed where the wall is.
fn placed_wall(doc: &Document, wall: u64) -> Vec<Point> {
    let instance = doc.opo_object(wall).unwrap().instance().unwrap();
    doc.instance_shapes(&instance)
        .iter()
        .map(|(shape, _)| shape.curve().unwrap().sample().unwrap()[0])
        .collect()
}

/// Saves a document to a file and opens it again.
fn reopened(doc: &mut Document, name: &str) -> Document {
    let folder = std::env::temp_dir().join(format!("curva-opo-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("model.curva");
    doc.save(&path).unwrap();
    let opened = Document::open(&path);
    std::fs::remove_dir_all(&folder).ok();
    opened.unwrap()
}

#[test]
fn a_moved_wall_is_in_the_same_place_after_reopening() {
    let (mut doc, wall, door) = wall_with_door();
    doc.translate(&[wall], [1000.0, 500.0, 0.0]);
    doc.refresh_history();
    let opened = reopened(&mut doc, "moved");
    assert_eq!(
        opened.opo_object(wall).unwrap().placement,
        doc.opo_object(wall).unwrap().placement,
        "the wall's placement"
    );
    assert_eq!(door_at(&opened, door), door_at(&doc, door), "the door");
    assert_eq!(
        openings(&opened, wall),
        openings(&doc, wall),
        "the openings"
    );
    assert_eq!(
        placed_wall(&opened, wall),
        placed_wall(&doc, wall),
        "the solid"
    );
}

#[test]
fn a_copied_moved_wall_and_its_door_are_in_the_same_place_after_reopening() {
    let (mut doc, wall, door) = wall_with_door();
    doc.translate(&[wall], [1000.0, 500.0, 0.0]);
    doc.refresh_history();
    let copies = doc.copy(&[wall, door], [0.0, 3000.0, 0.0]);
    doc.refresh_history();
    let opened = reopened(&mut doc, "copied");
    for id in [wall, copies[0]] {
        assert_eq!(placed_wall(&opened, id), placed_wall(&doc, id), "wall {id}");
    }
    assert_eq!(
        door_at(&opened, copies[1]),
        door_at(&doc, copies[1]),
        "the copied door"
    );
}

#[test]
fn a_copied_wall_and_its_door_copy_together_with_the_door_in_the_copied_wall() {
    let (mut doc, wall, door) = wall_with_door();
    let copies = doc.copy(&[wall, door], [0.0, 10_000.0, 0.0]);
    assert_eq!(copies.len(), 2);
    let (new_wall, new_door) = (copies[0], copies[1]);
    let host = doc.opo_object(new_door).unwrap().host;
    assert_eq!(
        host.map(|h| h.wall),
        Some(new_wall),
        "the copied door sits in the copied wall, not the original"
    );
    assert_eq!(
        doc.opo_object(door).unwrap().host.map(|h| h.wall),
        Some(wall),
        "the original door stays in the original wall"
    );
}

#[test]
fn a_copy_keeps_the_name_of_its_original() {
    let (mut doc, wall, _door) = wall_with_door();
    doc.rename(&[wall], "Party wall");
    let copies = doc.copy(&[wall], [0.0, 10_000.0, 0.0]);
    assert_eq!(doc.state().object(copies[0]).unwrap().name, "Party wall");
}

#[test]
fn a_door_copied_alone_stays_in_the_same_wall() {
    let (mut doc, wall, door) = wall_with_door();
    let copies = doc.copy(&[door], [1_000.0, 0.0, 0.0]);
    assert_eq!(
        doc.opo_object(copies[0]).unwrap().host.map(|h| h.wall),
        Some(wall)
    );
}

#[test]
fn a_mirrored_wall_and_its_door_keep_the_door_in_its_wall_at_the_same_distance() {
    use curva_kernel::Similarity;
    let (mut doc, wall, door) = wall_with_door();
    let distance = doc.opo_object(door).unwrap().host.unwrap().distance;
    // Mirror across the plane x = 2500, which crosses the wall at its middle.
    let across = Similarity::mirror([2500.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let copies = doc.copy_transformed(&[wall, door], &across);
    let (new_wall, new_door) = (copies[0], copies[1]);
    let host = doc.opo_object(new_door).unwrap().host.unwrap();
    assert_eq!(
        host.wall, new_wall,
        "the mirrored door is in the mirrored wall"
    );
    assert!(
        (host.distance - distance).abs() < 1e-6,
        "the door keeps its distance along the wall: {} against {distance}",
        host.distance
    );
    let at = door_at(&doc, new_door);
    assert!(
        (at[0] - 3000.0).abs() < 1e-3 && at[1].abs() < 1e-3,
        "the mirrored door sits where it was reflected: {at:?}"
    );
}

#[test]
fn a_scaled_wall_and_its_door_keep_the_door_in_its_wall_at_the_scaled_distance() {
    use curva_kernel::Similarity;
    let (mut doc, wall, door) = wall_with_door();
    let distance = doc.opo_object(door).unwrap().host.unwrap().distance;
    let twice = Similarity::scaling([0.0; 3], 2.0);
    let copies = doc.copy_transformed(&[wall, door], &twice);
    let (new_wall, new_door) = (copies[0], copies[1]);
    let host = doc.opo_object(new_door).unwrap().host.unwrap();
    assert_eq!(host.wall, new_wall, "the scaled door is in the scaled wall");
    assert!(
        (host.distance - 2.0 * distance).abs() < 1e-6,
        "the door's distance doubles with the wall: {} against {}",
        host.distance,
        2.0 * distance
    );
}

#[test]
fn an_array_of_a_wall_with_its_door_copies_each_door_into_its_own_wall() {
    let (mut doc, wall, door) = wall_with_door();
    let mut walls = Vec::new();
    for step in 1..=3 {
        let copies = doc.copy(&[wall, door], [0.0, 1_000.0 * f64::from(step), 0.0]);
        walls.push((copies[0], copies[1]));
    }
    for (new_wall, new_door) in walls {
        let host = doc.opo_object(new_door).unwrap().host.unwrap();
        assert_eq!(host.wall, new_wall);
    }
    assert_eq!(
        doc.opo_object(door).unwrap().host.unwrap().wall,
        wall,
        "the original stays in the original wall"
    );
}

#[test]
fn a_mirrored_door_draws_the_reflection_of_the_original() {
    use curva_kernel::Similarity;
    let (mut doc, wall, door) = wall_with_door();
    let mirror = Similarity::mirror([2500.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let original = door_line(&doc, door);
    let copies = doc.copy_transformed(&[wall, door], &mirror);
    let mirrored = door_line(&doc, copies[1]);
    let reflected: Vec<Point> = original.iter().map(|p| mirror.point(*p)).collect();
    assert_eq!(mirrored.len(), reflected.len());
    for (got, want) in mirrored.iter().zip(&reflected) {
        for axis in 0..3 {
            assert!(
                (got[axis] - want[axis]).abs() < 1e-3,
                "the mirrored door draws its reflection: {got:?} against {want:?}"
            );
        }
    }
}

/// What the clipboard keeps of the objects `ids`: each object with its memory.
fn clipboard_of(doc: &Document, ids: &[u64]) -> Vec<(Object, Option<crate::history::Recipe>)> {
    ids.iter()
        .map(|id| {
            let object = (**doc.state().object(*id).unwrap()).clone();
            (object, doc.copy_memory_of(*id))
        })
        .collect()
}

#[test]
fn a_wall_pasted_with_its_door_hosts_the_door_in_the_pasted_wall() {
    let (mut doc, wall, door) = wall_with_door();
    let source = doc.identity();
    let clip = clipboard_of(&doc, &[wall, door]);
    let pasted = doc.paste(source, &clip);
    let host = doc.opo_object(pasted[1]).unwrap().host.unwrap();
    assert_eq!(
        host.wall, pasted[0],
        "the pasted door is in the pasted wall"
    );
    assert_eq!(doc.opo_object(door).unwrap().host.unwrap().wall, wall);
}

#[test]
fn a_door_pasted_alone_into_the_same_model_stays_in_its_wall() {
    let (mut doc, wall, door) = wall_with_door();
    let source = doc.identity();
    let clip = clipboard_of(&doc, &[door]);
    let pasted = doc.paste(source, &clip);
    assert_eq!(doc.opo_object(pasted[0]).unwrap().host.unwrap().wall, wall);
}

#[test]
fn a_door_pasted_into_another_model_stands_free() {
    let (doc, _wall, door) = wall_with_door();
    let clip = clipboard_of(&doc, &[door]);
    let mut other = Document::default();
    let pasted = other.paste(doc.identity(), &clip);
    assert_eq!(other.opo_object(pasted[0]).unwrap().host, None);
}

#[test]
fn a_door_pasted_after_its_wall_was_cut_stands_free() {
    let (mut doc, wall, door) = wall_with_door();
    let clip = clipboard_of(&doc, &[door]);
    doc.remove(&[wall]);
    let source = doc.identity();
    let pasted = doc.paste(source, &clip);
    assert_eq!(doc.opo_object(pasted[0]).unwrap().host, None);
}

#[test]
fn a_pasted_copy_keeps_its_name() {
    let (mut doc, wall, _door) = wall_with_door();
    doc.rename(&[wall], "Party wall");
    let source = doc.identity();
    let clip = clipboard_of(&doc, &[wall]);
    let pasted = doc.paste(source, &clip);
    assert_eq!(doc.state().object(pasted[0]).unwrap().name, "Party wall");
}

/// A wall of `length` mm and `height` m, and a door of 900 mm by 2100 mm hosted at `distance` mm.
fn fit_case(length: f64, height: f64, distance: f64) -> (Document, u64, u64) {
    let mut doc = Document::default();
    let mut wall =
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]);
    wall.values
        .insert("unconnected_height".to_owned(), serde_json::json!(height));
    let wall = doc.add_opo(wall);
    let mut door = OpoObject::new("door-single-swing").hosted(Host::new(wall, distance));
    door.values
        .insert("nominal_width".to_owned(), serde_json::json!(0.9));
    door.values
        .insert("nominal_height".to_owned(), serde_json::json!(2.1));
    let door = doc.add_opo(door);
    (doc, wall, door)
}

#[test]
fn a_door_near_the_end_of_a_shorter_wall_slides_in_until_it_is_whole() {
    let (mut doc, wall, door) = fit_case(4000.0, 3.0, 1800.0);
    assert_eq!(door_at(&doc, door)[0], 1800.0);
    doc.edit_opo(wall, |o| {
        o.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
    });
    // Its centre is held 450 mm from the new end.
    assert_eq!(door_at(&doc, door)[0], 1550.0);
    assert!(doc.openings_out_of_wall().is_empty());
}

#[test]
fn a_door_wider_than_its_wall_stays_out_of_the_fit_and_comes_back_with_the_wall() {
    let (mut doc, wall, door) = fit_case(4000.0, 3.0, 1800.0);
    doc.edit_opo(wall, |o| {
        o.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [800.0, 0.0, 0.0]]);
    });
    assert_eq!(doc.openings_out_of_wall(), vec![door]);
    doc.edit_opo(wall, |o| {
        o.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    });
    assert!(doc.openings_out_of_wall().is_empty());
    assert_eq!(door_at(&doc, door)[0], 1800.0);
}

#[test]
fn a_door_whose_head_is_above_a_lower_wall_is_reported_and_kept() {
    let (mut doc, wall, door) = fit_case(4000.0, 3.0, 1800.0);
    doc.edit_opo(wall, |o| {
        o.values
            .insert("unconnected_height".to_owned(), serde_json::json!(2.0));
    });
    assert_eq!(doc.openings_out_of_wall(), vec![door]);
    assert_eq!(
        door_at(&doc, door)[0],
        1800.0,
        "the door is not cut or moved"
    );
}

#[test]
fn an_opening_placed_on_another_stops_at_its_edge() {
    let (mut doc, wall, _) = fit_case(4000.0, 3.0, 1000.0);
    // The door of fit_case is 900 wide, centred at 1000: clear of it from 1900 on, or down to 100.
    assert_eq!(doc.clear_distance(wall, 1200.0, 900.0), Some(1900.0));
    assert_eq!(doc.clear_distance(wall, 3000.0, 900.0), Some(3000.0));
    assert_eq!(doc.clear_distance(wall, 500.0, 900.0), Some(1900.0));
}

#[test]
fn a_wall_too_short_for_the_opening_has_no_place_for_it() {
    let (doc, wall, _) = fit_case(800.0, 3.0, 400.0);
    assert_eq!(doc.clear_distance(wall, 400.0, 900.0), None);
}

#[test]
fn a_change_to_several_openings_is_one_undo_step() {
    let mut doc = Document::default();
    let first = doc.add_opo(OpoObject::new("door-single-swing"));
    let second = doc.add_opo(OpoObject::new("door-single-swing"));
    let before = doc.state().clone();
    doc.edit_opos(&[first, second], |o| {
        o.values
            .insert("nominal_width".to_owned(), serde_json::json!(0.8));
    });
    for id in [first, second] {
        assert_eq!(
            doc.opo_object(id).unwrap().values["nominal_width"],
            serde_json::json!(0.8)
        );
    }
    assert!(doc.undo());
    assert_eq!(doc.state(), &before);
}

#[test]
fn a_door_at_a_corner_slides_away_from_it_along_its_own_run() {
    let mut doc = Document::default();
    let wall = doc.add_opo(
        OpoObject::new(WALL_TYPE).with_input(
            PATH,
            vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]],
        ),
    );
    let door = |distance: f64| {
        let mut door = OpoObject::new("door-single-swing").hosted(Host::new(wall, distance));
        door.values
            .insert("nominal_width".to_owned(), serde_json::json!(0.9));
        door
    };
    // The first run ends at the corner: its door is held 450 mm short of it, on that run.
    let on_first = doc.add_opo(door(3800.0));
    assert_eq!(door_at(&doc, on_first), [3550.0, 0.0, 0.0]);
    // On the second run, 100 mm past the corner: held 450 mm up it, and still at the corner's line.
    let on_second = doc.add_opo(door(4100.0));
    assert_eq!(door_at(&doc, on_second), [4000.0, 450.0, 0.0]);
}
