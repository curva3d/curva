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
