//! `WallJoin`: pick two walls that touch at an end and run in line, and they become one wall. They
//! may be drawn either way: when the second is drawn against the first, it is turned round first, as
//! flipping a wall does (path reversed, face alignment mirrored, doors and windows kept in their
//! places in space). Their level, layer, text and settings must match once turned; when one differs,
//! the command says which. The joined wall runs the way the first wall runs when they meet end to end,
//! and keeps the id of the wall at its start. A corner is not joined here: a bent pair is refused,
//! since corners wait for the library.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::wall_flip::mirror_alignment;
use curva_architecture::walls::{Alignment, WALL_TYPE};
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;
use serde_json::json;

/// The user-text key of a wall's face alignment, which flipping mirrors.
const LOCATION_KEY: &str = "location_line";

/// The recipe.
#[derive(Default)]
pub struct WallJoin;

impl Recipe for WallJoin {
    const NAME: &'static str = "walljoin";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.walljoin.walls").at_least(2)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let chosen = objects(cx, 0);
        if chosen.len() < 2 {
            return Ok(Made::default());
        }
        if chosen.len() > 2 {
            return Err(Message::new("error.walljoin.two"));
        }
        let (x, y) = (chosen[0], chosen[1]);
        let (Some(ox), Some(oy)) = (cx.doc.opo_object(x), cx.doc.opo_object(y)) else {
            return Err(not_wall());
        };
        if ox.opo_type != WALL_TYPE || oy.opo_type != WALL_TYPE {
            return Err(not_wall());
        }
        if ox.level != oy.level {
            return Err(setting("level"));
        }
        same_placement(cx, x, y)?;
        // One millimetre, in the document's unit: the joint tolerance.
        let touch = 1.0 / cx.doc.state().unit.millimetres();
        let (up, down) = order(x, y, ox, oy, touch)?;
        same_values(&up, &down)?;
        if up.path.len() < 2 || down.path.len() < 2 {
            return Err(Message::new("error.walljoin.short"));
        }
        let (n, first_of_down) = (up.path.len(), down.path[1]);
        if !in_line(up.path[n - 2], up.path[n - 1], first_of_down) {
            return Err(Message::new("error.walljoin.bent"));
        }
        let path = joined_path(&up.path, &down.path);
        let shift = length(&up.path);
        let mut replace = hosts_moved(cx, &up, &down, shift);
        if up.reversed {
            replace.push((up.id, Shape::Opo(turned(&up))));
        }
        Ok(Made {
            replace,
            remove: vec![down.id],
            edits: vec![Edit::WallPath(up.id, path)],
            message: Some(Message::new("done.walljoin")),
            ..Made::default()
        })
    }
}

/// One of the two walls as it joins: its id and object, whether it is turned round, and its path
/// as it runs.
struct Side {
    id: u64,
    object: OpoObject,
    reversed: bool,
    path: Vec<Point>,
}

impl Side {
    /// The wall as it is, or turned round; None for an object with no path.
    fn new(id: u64, object: &OpoObject, reversed: bool) -> Option<Self> {
        let path = object.inputs.get(PATH)?;
        let path = if reversed {
            path.iter().rev().copied().collect()
        } else {
            path.clone()
        };
        Some(Self {
            id,
            object: object.clone(),
            reversed,
            path,
        })
    }
}

/// Which wall comes first along the joined path, and which is turned round so that they meet end
/// to end. Drawn towards each other: the second is turned. Drawn away from each other: the second
/// is turned and comes first. Otherwise they meet as they are, or are apart.
fn order(
    x: u64,
    y: u64,
    ox: &OpoObject,
    oy: &OpoObject,
    touch: f64,
) -> Result<(Side, Side), Message> {
    let (Some(px), Some(py)) = (ox.inputs.get(PATH), oy.inputs.get(PATH)) else {
        return Err(not_wall());
    };
    let pair = if same(px.last(), py.first(), touch) {
        (Side::new(x, ox, false), Side::new(y, oy, false))
    } else if same(px.last(), py.last(), touch) {
        (Side::new(x, ox, false), Side::new(y, oy, true))
    } else if same(px.first(), py.first(), touch) {
        (Side::new(y, oy, true), Side::new(x, ox, false))
    } else if same(px.first(), py.last(), touch) {
        (Side::new(y, oy, false), Side::new(x, ox, false))
    } else {
        return Err(Message::new("error.walljoin.apart"));
    };
    match pair {
        (Some(up), Some(down)) => Ok((up, down)),
        _ => Err(not_wall()),
    }
}

/// The settings of a wall as it runs: a turned wall reads its face alignment from the other side.
fn oriented_values(side: &Side) -> serde_json::Map<String, serde_json::Value> {
    let mut values = side.object.values.clone();
    if side.reversed {
        let mirrored = values
            .get(LOCATION_KEY)
            .and_then(serde_json::Value::as_str)
            .and_then(Alignment::from_opo)
            .map(mirror_alignment);
        if let Some(alignment) = mirrored {
            values.insert(LOCATION_KEY.to_owned(), json!(alignment.opo()));
        }
    }
    values
}

/// The first wall turned as it runs: its face alignment mirrored, its path as it was. The joined
/// path is written after it.
fn turned(up: &Side) -> OpoObject {
    let mut object = up.object.clone();
    object.values = oriented_values(up);
    object.built = None;
    object
}

/// The settings of the two walls as they run must match. A face that does not line up after one is
/// turned is named as the face alignment.
fn same_values(up: &Side, down: &Side) -> Result<(), Message> {
    let (a, b) = (oriented_values(up), oriented_values(down));
    let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    match keys.into_iter().find(|k| a.get(*k) != b.get(*k)) {
        None => Ok(()),
        Some(key) if key.as_str() == LOCATION_KEY => Err(setting("face alignment")),
        Some(key) => Err(setting(key)),
    }
}

/// The joined path: the first wall's, then the second's from its second point, with the joint left
/// out when the two pieces are straight through it.
fn joined_path(up: &[Point], down: &[Point]) -> Vec<Point> {
    let mut path = up.to_vec();
    path.extend_from_slice(&down[1..]);
    let joint = up.len() - 1;
    if joint >= 1
        && joint + 1 < path.len()
        && in_line(path[joint - 1], path[joint], path[joint + 1])
    {
        path.remove(joint);
    }
    path
}

/// The doors and windows of both walls, each moved to the joined wall. A turned wall's openings
/// measure from its other end and swing the other way; those of the second wall also move along by
/// the first wall's length.
fn hosts_moved(cx: &Context<'_>, up: &Side, down: &Side, shift: f64) -> Vec<(u64, Shape)> {
    let mut moved = Vec::new();
    for (side, along) in [(up, 0.0), (down, shift)] {
        let wall_length = length(&side.path);
        for opening in cx.doc.hosted_by(side.id) {
            let Some(item) = cx.doc.opo_object(opening) else {
                continue;
            };
            let Some(mut host) = item.host.clone() else {
                continue;
            };
            if side.reversed {
                host.distance = wall_length - host.distance;
                host.hinge_flipped = !host.hinge_flipped;
                host.swing_flipped = !host.swing_flipped;
            }
            host.wall = up.id;
            host.distance += along;
            let mut object = item.clone();
            object.host = Some(host);
            moved.push((opening, Shape::Opo(object)));
        }
    }
    moved
}

/// The same layer and the same user text: a difference is named, as for the settings, so that
/// neither wall's layer or text is dropped by the join.
fn same_placement(cx: &Context<'_>, x: u64, y: u64) -> Result<(), Message> {
    let find = |id: u64| cx.doc.state().objects.iter().find(|o| o.id == id);
    let (Some(a), Some(b)) = (find(x), find(y)) else {
        return Ok(());
    };
    if a.layer != b.layer {
        return Err(setting("layer"));
    }
    if a.user_text != b.user_text {
        return Err(setting("user text"));
    }
    Ok(())
}

fn not_wall() -> Message {
    Message::new("error.walljoin.not_wall")
}

fn setting(name: &str) -> Message {
    Message::with("error.walljoin.setting", vec![name.to_owned()])
}

/// Whether two points are the same, in plan and height, within `tolerance`.
fn same(a: Option<&Point>, b: Option<&Point>, tolerance: f64) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => curva_kernel::gap(*a, *b) <= tolerance,
        _ => false,
    }
}

/// Whether `c` lies on the line from `a` through `b`, going on the same way: a straight joint.
fn in_line(a: Point, b: Point, c: Point) -> bool {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
    let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
    if lu <= 0.0 || lv <= 0.0 {
        return false;
    }
    let cross = (u[0] * v[1] - u[1] * v[0]).abs() / (lu * lv);
    let dot = (u[0] * v[0] + u[1] * v[1]) / (lu * lv);
    cross < 1e-3 && dot > 0.0
}

/// The length of a path in plan.
fn length(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::LOCATION_KEY;
    use crate::Processor;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::Alignment;
    use curva_architecture::walls::WALL_TYPE as WALL;
    use curva_document::Document;
    use curva_document::Shape;
    use curva_document::Unit;
    use curva_document::opo::{Host, OpoObject, PATH};
    use curva_kernel::Point;
    use serde_json::json;

    fn walls(doc: &Document) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, curva_document::Shape::Opo(x) if x.opo_type == WALL))
            .map(|o| o.id)
            .collect()
    }

    fn host_of(doc: &Document, id: u64) -> Host {
        doc.opo_object(id).and_then(|o| o.host).expect("a host")
    }

    /// A straight wall 6 m long with a door at 1 m and another at 4 m.
    fn wall_with_doors() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL).with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        let hosted = |distance: f64| {
            let mut door = OpoObject::new(DOOR_TYPE);
            door.host = Some(Host::new(wall, distance));
            door
        };
        let near = doc.add_opo(hosted(1000.0));
        let far = doc.add_opo(hosted(4000.0));
        (doc, wall, near, far)
    }

    #[test]
    fn split_then_join_gives_back_the_first_wall_with_its_doors() {
        let (mut doc, wall, near, far) = wall_with_doors();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "wallsplit");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "2500,0");
        assert_eq!(walls(&doc).len(), 2);
        let joined = walls(&doc);
        processor.submit(&mut doc, "walljoin");
        doc.select(&joined);
        processor.submit(&mut doc, "");
        assert_eq!(
            walls(&doc),
            vec![wall],
            "the first wall is back, under its own id"
        );
        assert_eq!(
            doc.opo_object(wall)
                .and_then(|o| o.inputs.get(PATH).cloned()),
            Some(vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
            "and it has its first path, with no joint left in it"
        );
        assert_eq!(host_of(&doc, near).wall, wall);
        assert!((host_of(&doc, near).distance - 1000.0).abs() < 1e-9);
        assert_eq!(host_of(&doc, far).wall, wall);
        assert!((host_of(&doc, far).distance - 4000.0).abs() < 1e-9);
    }

    #[test]
    fn walls_on_different_levels_are_refused_and_the_setting_is_named() {
        use curva_document::levels::OnLevel;
        let mut doc = Document::default();
        let near = doc.add_opo(
            OpoObject::new(WALL).with_input(PATH, vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]),
        );
        let mut far_object =
            OpoObject::new(WALL).with_input(PATH, vec![[3000.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
        far_object.level = Some(OnLevel {
            id: 0,
            reaches_above: false,
        });
        let far = doc.add_opo(far_object);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "walljoin");
        doc.select(&[near, far]);
        processor.submit(&mut doc, "");
        assert_eq!(walls(&doc).len(), 2, "nothing is joined");
    }

    #[test]
    fn walls_on_different_layers_are_refused_and_the_layer_is_named() {
        let mut doc = Document::default();
        let near = doc.add_opo(
            OpoObject::new(WALL).with_input(PATH, vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]),
        );
        let far = doc.add_opo(
            OpoObject::new(WALL).with_input(PATH, vec![[3000.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        let other = doc.add_layer("Other".to_owned());
        doc.move_to_layer(&[far], other);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "walljoin");
        doc.select(&[near, far]);
        processor.submit(&mut doc, "");
        assert_eq!(walls(&doc).len(), 2, "nothing is joined across layers");
    }

    /// A straight line in plan from `x0` to `x1` at height 0.
    fn line(x0: f64, x1: f64) -> Vec<Point> {
        vec![[x0, 0.0, 0.0], [x1, 0.0, 0.0]]
    }

    /// A wall on `path` with a door `distance` along it: the wall and the door.
    fn wall_and_door(doc: &mut Document, path: Vec<Point>, distance: f64) -> (u64, u64) {
        let wall = doc.add_opo(OpoObject::new(WALL).with_input(PATH, path));
        let mut door = OpoObject::new(DOOR_TYPE);
        door.host = Some(Host::new(wall, distance));
        (wall, doc.add_opo(door))
    }

    /// The x of a door in its wall, from the wall's start along the wall's direction.
    fn door_x(doc: &Document, wall: u64, door: u64) -> f64 {
        let path = doc
            .opo_object(wall)
            .and_then(|o| o.inputs.get(PATH).cloned())
            .expect("a path");
        let (start, end) = (path[0], path[path.len() - 1]);
        let len = (end[0] - start[0]).hypot(end[1] - start[1]);
        start[0] + (end[0] - start[0]) / len * host_of(doc, door).distance
    }

    /// Two walls, each with a door 1 m along it, the second with a face alignment if given, joined
    /// by the command. Returns the document, the two walls and the two doors, as made.
    fn join_two(
        a: (Vec<Point>, Option<&'static str>),
        b: (Vec<Point>, Option<&'static str>),
    ) -> (Document, u64, u64, u64, u64) {
        let mut doc = Document::default();
        let (wall_a, door_a) = wall_and_door(&mut doc, a.0, 1000.0);
        let (wall_b, door_b) = wall_and_door(&mut doc, b.0, 1000.0);
        for (wall, face) in [(wall_a, a.1), (wall_b, b.1)] {
            if let Some(face) = face {
                let mut object = doc.opo_object(wall).expect("a wall").clone();
                object.values.insert(LOCATION_KEY.to_owned(), json!(face));
                doc.replace_shape(wall, Shape::Opo(object));
            }
        }
        let mut processor = Processor::default();
        processor.submit(&mut doc, "walljoin");
        doc.select(&[wall_a, wall_b]);
        processor.submit(&mut doc, "");
        (doc, wall_a, wall_b, door_a, door_b)
    }

    /// The four ways two walls can meet end to end, each with a door 1 m along its own path. The
    /// joined wall keeps every door at its place in space, and both doors are in it.
    #[test]
    fn walls_drawn_either_way_join_and_keep_their_doors_in_place() {
        let cases = [
            (line(0.0, 3000.0), line(3000.0, 6000.0), 1000.0, 4000.0),
            (line(0.0, 3000.0), line(6000.0, 3000.0), 1000.0, 5000.0),
            (line(3000.0, 0.0), line(3000.0, 6000.0), 2000.0, 4000.0),
            (line(3000.0, 0.0), line(6000.0, 3000.0), 2000.0, 5000.0),
        ];
        for (a, b, want_a, want_b) in cases {
            let (doc, _, _, door_a, door_b) = join_two((a, None), (b, None));
            let joined = walls(&doc);
            assert_eq!(joined.len(), 1, "one wall after the join");
            assert!((door_x(&doc, joined[0], door_a) - want_a).abs() < 1e-6);
            assert!((door_x(&doc, joined[0], door_b) - want_b).abs() < 1e-6);
            assert_eq!(host_of(&doc, door_a).wall, joined[0]);
            assert_eq!(host_of(&doc, door_b).wall, joined[0]);
        }
    }

    /// Turned round, a face on one side reads as the other side: the faces line up and it joins.
    #[test]
    fn a_turned_wall_joins_when_its_faces_line_up() {
        let (doc, _, _, _, _) = join_two(
            (line(0.0, 3000.0), Some(Alignment::LeftFace.opo())),
            (line(6000.0, 3000.0), Some(Alignment::RightFace.opo())),
        );
        assert_eq!(walls(&doc).len(), 1, "the faces line up, so they join");
    }

    /// Turned round, the same face on both sides does not line up, so nothing is joined.
    #[test]
    fn a_turned_wall_whose_face_does_not_line_up_is_refused() {
        let (doc, _, _, _, _) = join_two(
            (line(0.0, 3000.0), Some(Alignment::LeftFace.opo())),
            (line(6000.0, 3000.0), Some(Alignment::LeftFace.opo())),
        );
        assert_eq!(walls(&doc).len(), 2, "the faces do not line up");
    }

    /// The joint tolerance is one millimetre in the document's unit: a metre document joins walls
    /// 0.5 mm apart and keeps apart walls 2 mm apart.
    #[test]
    fn the_joint_tolerance_is_one_millimetre_in_a_metre_document() {
        for (gap_m, joins) in [(0.0005, true), (0.002, false)] {
            let mut doc = Document::default();
            doc.set_unit(Unit::Metres, false);
            doc.add_opo(OpoObject::new(WALL).with_input(PATH, line(0.0, 3.0)));
            doc.add_opo(OpoObject::new(WALL).with_input(PATH, line(3.0 + gap_m, 6.0)));
            let both = walls(&doc);
            let mut processor = Processor::default();
            processor.submit(&mut doc, "walljoin");
            doc.select(&both);
            processor.submit(&mut doc, "");
            assert_eq!(walls(&doc).len() == 1, joins, "a gap of {gap_m} m");
        }
    }
}
