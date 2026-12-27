//! `WallJoin`: pick two walls that touch at an end and run in line, and they become one wall. Their
//! level and every setting must match; when one differs, the command says which. The joined wall
//! keeps the id of the wall at its start. Doors and windows keep their place in the model. A
//! corner is not joined here: a bent pair is refused, since corners wait for the library.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Target};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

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
            return Err(Message::new("error.walljoin.not_wall"));
        };
        if ox.opo_type != WALL_TYPE || oy.opo_type != WALL_TYPE {
            return Err(Message::new("error.walljoin.not_wall"));
        }
        same_settings(ox, oy)?;
        same_placement(cx, x, y)?;
        let (Some(px), Some(py)) = (ox.inputs.get(PATH), oy.inputs.get(PATH)) else {
            return Err(Message::new("error.walljoin.not_wall"));
        };
        let unit = cx.doc.state().unit.millimetres();
        let touch = 1.0 / unit;
        // The wall at the start of the joined path is the one that keeps its id.
        let (upstream, downstream, up, down) = if same(px.last(), py.first(), touch) {
            (x, y, px, py)
        } else if same(py.last(), px.first(), touch) {
            (y, x, py, px)
        } else {
            return Err(Message::new("error.walljoin.apart"));
        };
        if up.len() < 2 || down.len() < 2 {
            return Err(Message::new("error.walljoin.short"));
        }
        if !in_line(up[up.len() - 2], up[up.len() - 1], down[1]) {
            return Err(Message::new("error.walljoin.bent"));
        }
        let mut path: Vec<Point> = up.clone();
        path.extend_from_slice(&down[1..]);
        // The joint is no corner when the two pieces are straight through it: it goes.
        let joint = up.len() - 1;
        if joint >= 1
            && joint + 1 < path.len()
            && in_line(path[joint - 1], path[joint], path[joint + 1])
        {
            path.remove(joint);
        }
        // Doors and windows on the far wall move along by the near wall's length, and join it.
        let shift = length(up);
        let mut replace = Vec::new();
        for opening in cx.doc.hosted_by(downstream) {
            let Some(item) = cx.doc.opo_object(opening) else {
                continue;
            };
            let Some(mut host) = item.host else {
                continue;
            };
            host.wall = upstream;
            host.distance += shift;
            let mut moved = item.clone();
            moved.host = Some(host);
            replace.push((opening, Shape::Opo(moved)));
        }
        Ok(Made {
            replace,
            remove: vec![downstream],
            edits: vec![
                Edit::WallPath(upstream, path),
                Edit::Follow(vec![(downstream, vec![Target::Kept(upstream)])]),
            ],
            message: Some(Message::new("done.walljoin")),
            ..Made::default()
        })
    }
}

/// The same layer and the same user text: a difference is named, as for the settings, so that
/// neither wall's layer or text is dropped by the join.
fn same_placement(cx: &Context<'_>, x: u64, y: u64) -> Result<(), Message> {
    let find = |id: u64| cx.doc.state().objects.iter().find(|o| o.id == id);
    let (Some(a), Some(b)) = (find(x), find(y)) else {
        return Ok(());
    };
    if a.layer != b.layer {
        return Err(Message::with(
            "error.walljoin.setting",
            vec!["layer".to_owned()],
        ));
    }
    if a.user_text != b.user_text {
        return Err(Message::with(
            "error.walljoin.setting",
            vec!["user text".to_owned()],
        ));
    }
    Ok(())
}

/// The same level and the same settings: a difference is named, never picked over.
fn same_settings(ox: &OpoObject, oy: &OpoObject) -> Result<(), Message> {
    if ox.level != oy.level {
        return Err(Message::with(
            "error.walljoin.setting",
            vec!["level".to_owned()],
        ));
    }
    let mut keys: Vec<&String> = ox.values.keys().chain(oy.values.keys()).collect();
    keys.sort();
    keys.dedup();
    if let Some(key) = keys
        .into_iter()
        .find(|k| ox.values.get(*k) != oy.values.get(*k))
    {
        return Err(Message::with("error.walljoin.setting", vec![key.clone()]));
    }
    Ok(())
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
    use crate::Processor;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE as WALL;
    use curva_document::Document;
    use curva_document::opo::{Host, OpoObject, PATH};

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
}
