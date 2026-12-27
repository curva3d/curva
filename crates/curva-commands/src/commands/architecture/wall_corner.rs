//! Walls brought together by a pick on each: `Fillet` at radius 0 meets two walls at a corner,
//! `WallTrim` cuts a wall at another, and `WallExtendTo` reaches a wall from its end. Each moves
//! one end of a wall to where the two lines meet. A door or window the wall holds keeps its place
//! in the model, so its distance along the wall changes with the start, and a change that would
//! leave one hanging past the new end is refused with nothing changed.

use crate::Message;
use crate::commands::curve_at;
use crate::recipe::{Context, Made, ON_CURVE, Recipe, StepDef, Value};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Shape;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::{Curve, Point};

/// How the end of a wall is chosen once the lines meet.
#[derive(Clone, Copy, PartialEq)]
enum Rule {
    /// Corner: the piece that holds the pick stays; across the lines' meeting point, the other
    /// side goes. Where the meeting point lies past an end, that end moves.
    Corner,
    /// Trim: the part on the pick's side of the cutting wall goes.
    Trim,
    /// Extend: the end nearer the pick moves out to the meeting point.
    Extend,
}

/// A wall picked for a change: its id, its path and the point picked on it.
struct Hit {
    id: u64,
    path: Vec<Point>,
    pick: Point,
}

/// The distance in plan between a point and the segment from `a` to `b`.
fn distance_to_segment(at: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= f64::EPSILON {
        0.0
    } else {
        ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / length_squared
    }
    .clamp(0.0, 1.0);
    (at[0] - (a[0] + t * dx)).hypot(at[1] - (a[1] + t * dy))
}

/// The wall a point lies on, with its path.
fn wall_at(cx: &Context<'_>, at: Point) -> Option<Hit> {
    cx.doc.selectable().into_iter().find_map(|id| {
        let wall = cx.doc.opo_object(id).filter(|o| o.opo_type == WALL_TYPE)?;
        let path = wall.inputs.get(PATH)?;
        let on = path
            .windows(2)
            .any(|pair| distance_to_segment(at, pair[0], pair[1]) <= ON_CURVE);
        on.then(|| Hit {
            id,
            path: path.clone(),
            pick: at,
        })
    })
}

/// Where two lines given by a point and a unit direction in plan meet, if they are not parallel.
fn meet(p: Point, d: [f64; 2], q: Point, e: [f64; 2]) -> Option<[f64; 2]> {
    let cross = d[0] * e[1] - d[1] * e[0];
    if cross.abs() <= 1e-9 {
        return None;
    }
    let t = ((q[0] - p[0]) * e[1] - (q[1] - p[1]) * e[0]) / cross;
    Some([p[0] + t * d[0], p[1] + t * d[1]])
}

/// The length of a path in plan.
fn length_of(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum()
}

/// A wall's path, if it is one straight piece: its start, and the unit direction to its end.
fn straight(path: &[Point]) -> Option<(Point, [f64; 2])> {
    let [start, end] = path else {
        return None;
    };
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let length = dx.hypot(dy);
    (length > f64::EPSILON).then(|| (*start, [dx / length, dy / length]))
}

/// The distance in plan from a point to a point of plan.
fn dist(a: Point, b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Whether the wall's start end is the one to move, for a corner at `corner`.
fn moved_start(hit: &Hit, corner: [f64; 2], rule: Rule) -> Result<bool, Message> {
    let (start, d) =
        straight(&hit.path).ok_or_else(|| Message::new("error.wallcorner.straight"))?;
    let length = length_of(&hit.path);
    let at = (corner[0] - start[0]) * d[0] + (corner[1] - start[1]) * d[1];
    let picked = (hit.pick[0] - start[0]) * d[0] + (hit.pick[1] - start[1]) * d[1];
    let inside = (0.0..=length).contains(&at);
    match rule {
        Rule::Corner => Ok(if inside { picked > at } else { at < 0.0 }),
        Rule::Trim if inside => Ok(picked < at),
        Rule::Trim => Err(Message::new("error.walltrim.outside")),
        Rule::Extend => {
            let end = [start[0] + d[0] * length, start[1] + d[1] * length];
            Ok(dist(hit.pick, [start[0], start[1]]) <= dist(hit.pick, end))
        }
    }
}

/// The wall moved so that its start, or its last end, is at `corner`, with the doors and windows
/// it holds moved along with it. Refused when one would hang past the new end, or when
/// `grow_only` is set and the change would shorten the wall.
fn move_end(
    cx: &Context<'_>,
    hit: &Hit,
    start: bool,
    corner: [f64; 2],
    grow_only: bool,
) -> Result<Vec<(u64, Shape)>, Message> {
    let (origin, d) =
        straight(&hit.path).ok_or_else(|| Message::new("error.wallcorner.straight"))?;
    let length = length_of(&hit.path);
    let (end_point, out) = if start {
        (origin, [-d[0], -d[1]])
    } else {
        let end = [
            origin[0] + d[0] * length,
            origin[1] + d[1] * length,
            origin[2],
        ];
        (end, d)
    };
    // How far past the end the corner lies: negative when the wall is trimmed.
    let beyond = (corner[0] - end_point[0]) * out[0] + (corner[1] - end_point[1]) * out[1];
    if grow_only && beyond < -1e-9 {
        return Err(Message::new("error.wallextend.shorter"));
    }
    let new_length = length + beyond;
    let mut changed = Vec::new();
    for door in cx.doc.hosted_by(hit.id) {
        let Some(opening) = cx.doc.opo_object(door) else {
            continue;
        };
        let Some(host) = opening.host.as_ref() else {
            continue;
        };
        // A start that moves by `beyond` moves every distance measured from it by the same.
        let distance = if start {
            host.distance + beyond
        } else {
            host.distance
        };
        if distance < 0.0 || distance > new_length {
            return Err(Message::new("error.wallcorner.door"));
        }
        let mut moved = opening.clone();
        if let Some(host) = moved.host.as_mut() {
            host.distance = distance;
        }
        changed.push((door, Shape::Opo(moved)));
    }
    let object: &OpoObject = cx
        .doc
        .opo_object(hit.id)
        .ok_or_else(|| Message::new("error.wallcorner.straight"))?;
    let mut path = hit.path.clone();
    let index = if start { 0 } else { path.len() - 1 };
    path[index] = [corner[0], corner[1], end_point[2]];
    let mut moved_wall = object.clone();
    moved_wall.inputs.insert(PATH.to_owned(), path);
    changed.push((hit.id, Shape::Opo(moved_wall)));
    Ok(changed)
}

/// The two walls picked at `a` and `b`, when both points are on a wall.
fn two_walls(cx: &Context<'_>, a: Point, b: Point) -> Option<(Hit, Hit)> {
    Some((wall_at(cx, a)?, wall_at(cx, b)?))
}

/// The meeting point of two picked walls' lines, when they are straight and not parallel.
fn meeting(first: &Hit, second: &Hit) -> Result<[f64; 2], Message> {
    let (p, d) = straight(&first.path).ok_or_else(|| Message::new("error.wallcorner.straight"))?;
    let (q, e) = straight(&second.path).ok_or_else(|| Message::new("error.wallcorner.straight"))?;
    meet(p, d, q, e).ok_or_else(|| Message::new("error.wallcorner.parallel"))
}

/// Two walls brought to a corner, both moved, for `Fillet` at radius 0. `None` when either point
/// is not on a wall, so the caller goes on with curves.
pub(crate) fn corner(cx: &Context<'_>, a: Point, b: Point) -> Option<Result<Made, Message>> {
    let (first, second) = two_walls(cx, a, b)?;
    Some(corner_of(cx, &first, &second))
}

fn corner_of(cx: &Context<'_>, first: &Hit, second: &Hit) -> Result<Made, Message> {
    if first.id == second.id {
        return Err(Message::new("error.wallcorner.same"));
    }
    let point = meeting(first, second)?;
    let mut replace = Vec::new();
    for hit in [first, second] {
        let start = moved_start(hit, point, Rule::Corner)?;
        replace.extend(move_end(cx, hit, start, point, false)?);
    }
    Ok(Made {
        replace,
        ..Made::default()
    })
}

/// A line a wall is trimmed or extended to: a wall's path, or a straight line.
enum Cutter {
    Wall(Hit),
    Line(Point, [f64; 2]),
}

/// The straight line picked at `at`, as a point on it and its unit direction.
fn line_at(cx: &Context<'_>, at: Point) -> Option<(Point, [f64; 2])> {
    let Ok(Some((_, curve))) = curve_at(cx.doc, at, ON_CURVE) else {
        return None;
    };
    let Curve::Line { start, end } = curve else {
        return None;
    };
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let length = dx.hypot(dy);
    (length > f64::EPSILON).then(|| (start, [dx / length, dy / length]))
}

/// The wall or straight line picked at `at`.
fn cutter_at(cx: &Context<'_>, at: Point) -> Option<Cutter> {
    wall_at(cx, at)
        .map(Cutter::Wall)
        .or_else(|| line_at(cx, at).map(|(start, dir)| Cutter::Line(start, dir)))
}

/// Where a wall's line meets the cutter's, refused when the cutter is the wall itself or when
/// the two are parallel.
fn cut_point(part: &Hit, cutter: &Cutter) -> Result<[f64; 2], Message> {
    let (p, d) = straight(&part.path).ok_or_else(|| Message::new("error.wallcorner.straight"))?;
    let (q, e) = match cutter {
        Cutter::Wall(hit) if hit.id == part.id => {
            return Err(Message::new("error.wallcorner.same"));
        }
        Cutter::Wall(hit) => {
            straight(&hit.path).ok_or_else(|| Message::new("error.wallcorner.straight"))?
        }
        Cutter::Line(start, dir) => (*start, *dir),
    };
    meet(p, d, q, e).ok_or_else(|| Message::new("error.wallcorner.parallel"))
}

/// The part of a wall picked at `a` cut off at the wall or line picked at `b`.
fn trim(cx: &Context<'_>, a: Point, b: Point) -> Option<Result<Made, Message>> {
    let part = wall_at(cx, a)?;
    let cutter = cutter_at(cx, b)?;
    Some(trim_of(cx, &part, &cutter))
}

fn trim_of(cx: &Context<'_>, part: &Hit, cutter: &Cutter) -> Result<Made, Message> {
    let point = cut_point(part, cutter)?;
    let start = moved_start(part, point, Rule::Trim)?;
    Ok(Made {
        replace: move_end(cx, part, start, point, false)?,
        ..Made::default()
    })
}

/// The wall picked at `a` reaching the wall or line picked at `b`, from the end nearer `a`.
fn extend(cx: &Context<'_>, a: Point, b: Point) -> Option<Result<Made, Message>> {
    let wall = wall_at(cx, a)?;
    let cutter = cutter_at(cx, b)?;
    Some(extend_of(cx, &wall, &cutter))
}

fn extend_of(cx: &Context<'_>, wall: &Hit, cutter: &Cutter) -> Result<Made, Message> {
    let point = cut_point(wall, cutter)?;
    let start = moved_start(wall, point, Rule::Extend)?;
    Ok(Made {
        replace: move_end(cx, wall, start, point, true)?,
        ..Made::default()
    })
}

/// `WallTrim`: pick the part of a wall to remove, then the wall to cut it at.
#[derive(Default)]
pub struct WallTrim;

impl Recipe for WallTrim {
    const NAME: &'static str = "WallTrim";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::pick_curve_or_wall("prompt.walltrim.part"),
            StepDef::pick_curve_or_wall("prompt.walltrim.cutter"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        trim(cx, a, b).unwrap_or_else(|| Err(Message::new("error.wallcorner.notwalls")))
    }
}

/// `WallExtendTo`: pick the end of a wall to extend, then the wall it reaches.
#[derive(Default)]
pub struct WallExtendTo;

impl Recipe for WallExtendTo {
    const NAME: &'static str = "WallExtendTo";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::pick_curve_or_wall("prompt.wallextend.wall"),
            StepDef::pick_curve_or_wall("prompt.wallextend.target"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        extend(cx, a, b).unwrap_or_else(|| Err(Message::new("error.wallcorner.notwalls")))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;

    use curva_document::Document;
    use curva_document::opo::PATH;
    use curva_kernel::Point;

    /// The path of the wall with `id`.
    fn path_of(doc: &Document, id: u64) -> Vec<Point> {
        doc.opo_object(id)
            .and_then(|o| o.inputs.get(PATH).cloned())
            .expect("a wall path")
    }

    fn near(p: Point, x: f64, y: f64) -> bool {
        (p[0] - x).abs() < 1e-6 && (p[1] - y).abs() < 1e-6
    }

    /// Two walls: one along x from 0 to 4000, one vertical at x = 2000 from -1000 to 1000.
    fn crossing() -> (Document, u64, u64) {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        run(&mut doc, &["wall", "2000,-1000", "2000,1000", ""]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        (doc, ids[0], ids[1])
    }

    /// Runs a command with its options typed and its picks clicked, as a person makes them: a pick
    /// is a wall or line on screen, so it is clicked, not typed.
    fn pick(doc: &mut Document, command: &str, options: &[&str], picks: &[Point]) {
        let mut processor = crate::Processor::default();
        processor.submit(doc, command);
        for option in options {
            processor.submit(doc, option);
        }
        for &at in picks {
            processor.click(doc, at);
        }
    }

    /// The preview of a trim or extend after its first pick, before the wall is cut: the command
    /// shows it, and the model is unchanged until the second pick.
    #[test]
    fn trim_and_extend_show_a_preview_and_change_nothing_until_the_second_pick() {
        for command in ["walltrim", "wallextendto"] {
            let (mut doc, across, _) = if command == "walltrim" {
                crossing()
            } else {
                short_of_the_boundary()
            };
            let before = path_of(&doc, across);
            let mut processor = crate::Processor::default();
            processor.submit(&mut doc, command);
            // The end nearer the boundary: a trim takes the part picked, an extend the end picked.
            let first = if command == "walltrim" {
                [500.0, 0.0, 0.0]
            } else {
                [1400.0, 0.0, 0.0]
            };
            processor.click(&mut doc, first);
            let shown = processor.preview(&doc, Some([2000.0, 500.0, 0.0]), "");
            assert!(!shown.is_empty(), "{command} shows no preview");
            assert_eq!(
                path_of(&doc, across),
                before,
                "{command} changed the wall early"
            );
        }
    }

    /// A wall from the origin that stops at x = 1500, with a wall across at x = 2000 for it to reach.
    fn short_of_the_boundary() -> (Document, u64, u64) {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "1500,0", ""]);
        run(&mut doc, &["wall", "2000,-1000", "2000,1000", ""]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        (doc, ids[0], ids[1])
    }

    #[test]
    fn extending_to_where_the_wall_already_ends_refuses_and_shows_no_preview() {
        let (mut doc, across, _) = crossing();
        let before = path_of(&doc, across);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallextendto");
        processor.click(&mut doc, [500.0, 0.0, 0.0]);
        let shown = processor.preview(&doc, Some([4000.0, 500.0, 0.0]), "");
        assert!(shown.is_empty(), "a refused extend showed a preview");
        processor.click(&mut doc, [4000.0, 500.0, 0.0]);
        assert_eq!(
            path_of(&doc, across),
            before,
            "a refused extend changed the wall"
        );
    }

    #[test]
    fn a_wall_is_picked_by_the_thickness_of_its_own_layers() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        let wall = doc.state().objects[0].id;
        // Two layers of 150 mm: 300 mm in all, where the library wall is 230 mm.
        let mut layers =
            curva_architecture::settings::parameters(curva_architecture::walls::WALL_TYPE)
                .into_iter()
                .find(|p| p.name == "layers")
                .expect("the wall type has layers")
                .default;
        let template = layers[0].clone();
        let list = layers.as_array_mut().expect("a list of layers");
        list.clear();
        for _ in 0..2 {
            let mut layer = template.clone();
            layer["thickness"] = 0.15.into();
            list.push(layer);
        }
        doc.edit_opo(wall, |o| {
            o.values.insert("layers".into(), layers.clone());
        });
        // 190 mm from the path: inside 150 mm + 50 mm, outside 115 mm + 50 mm.
        assert!(
            crate::commands::wall_point_at(&doc, [2000.0, -190.0, 2000.0], 50.0).is_some(),
            "a 300 mm wall is not picked 190 mm from its path"
        );
        assert!(
            crate::commands::wall_point_at(&doc, [2000.0, -210.0, 2000.0], 50.0).is_none(),
            "a click 210 mm from the path of a 300 mm wall picked it"
        );
    }

    /// The same 300 mm wall in a metre model: the path and the click are in metres, so the 190 mm and
    /// 210 mm of the millimetre test are 0.19 m and 0.21 m, and a click a metre off is not the wall.
    #[test]
    fn a_wall_in_a_metre_model_is_picked_within_its_thickness_and_reach_only() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        run(&mut doc, &["wall", "0,0", "4,0", ""]);
        let wall = doc.state().objects[0].id;
        let mut layers =
            curva_architecture::settings::parameters(curva_architecture::walls::WALL_TYPE)
                .into_iter()
                .find(|p| p.name == "layers")
                .expect("the wall type has layers")
                .default;
        let template = layers[0].clone();
        let list = layers.as_array_mut().expect("a list of layers");
        list.clear();
        for _ in 0..2 {
            let mut layer = template.clone();
            layer["thickness"] = 0.15.into();
            list.push(layer);
        }
        doc.edit_opo(wall, |o| {
            o.values.insert("layers".into(), layers.clone());
        });
        assert!(
            crate::commands::wall_point_at(&doc, [2.0, -0.19, 2.0], 50.0).is_some(),
            "a 300 mm wall in metres is not picked 0.19 m from its path"
        );
        assert!(
            crate::commands::wall_point_at(&doc, [2.0, -0.21, 2.0], 50.0).is_none(),
            "a click 0.21 m from the path of a 300 mm wall picked it"
        );
        assert!(
            crate::commands::wall_point_at(&doc, [2.0, -1.0, 2.0], 50.0).is_none(),
            "a click a metre off the wall picked it"
        );
    }

    #[test]
    fn a_click_on_a_walls_body_at_any_height_picks_it_at_its_path() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        let _wall = doc.state().objects[0].id;
        let half = 115.0;
        let on = crate::commands::wall_point_at(&doc, [2000.0, -half, 2000.0], 50.0)
            .expect("the wall, clicked on its face at 2 m height");
        assert!(near(on, 2000.0, 0.0), "{on:?}");
        assert!(
            crate::commands::wall_point_at(&doc, [2000.0, -half - 60.0, 2000.0], 50.0).is_none(),
            "a click 60 mm outside the face picked the wall"
        );
    }

    #[test]
    fn walls_that_cross_keep_the_side_each_was_picked_on() {
        let (mut doc, across, up) = crossing();
        pick(
            &mut doc,
            "fillet",
            &["Radius=0"],
            &[[3000.0, 0.0, 0.0], [2000.0, 500.0, 0.0]],
        );
        let kept = path_of(&doc, across);
        assert!(near(kept[0], 2000.0, 0.0) && near(kept[1], 4000.0, 0.0));
        let kept = path_of(&doc, up);
        assert!(near(kept[0], 2000.0, 0.0) && near(kept[1], 2000.0, 1000.0));
    }

    #[test]
    fn the_other_side_of_a_crossing_is_kept_when_picked_there() {
        let (mut doc, across, _) = crossing();
        pick(
            &mut doc,
            "fillet",
            &["Radius=0"],
            &[[1000.0, 0.0, 0.0], [2000.0, 500.0, 0.0]],
        );
        let kept = path_of(&doc, across);
        assert!(near(kept[0], 0.0, 0.0) && near(kept[1], 2000.0, 0.0));
    }

    #[test]
    fn parallel_walls_have_no_corner_and_nothing_changes() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        run(&mut doc, &["wall", "0,1000", "4000,1000", ""]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let before = (path_of(&doc, ids[0]), path_of(&doc, ids[1]));
        pick(
            &mut doc,
            "fillet",
            &["Radius=0"],
            &[[3000.0, 0.0, 0.0], [3000.0, 1000.0, 0.0]],
        );
        assert_eq!((path_of(&doc, ids[0]), path_of(&doc, ids[1])), before);
    }

    #[test]
    fn walls_meet_in_a_sharp_corner_at_any_radius() {
        let (mut sharp, across, up) = crossing();
        pick(
            &mut sharp,
            "fillet",
            &["Radius=0"],
            &[[3000.0, 0.0, 0.0], [2000.0, 500.0, 0.0]],
        );
        let (mut rounded, across_r, up_r) = crossing();
        pick(
            &mut rounded,
            "fillet",
            &["Radius=500"],
            &[[3000.0, 0.0, 0.0], [2000.0, 500.0, 0.0]],
        );
        assert_eq!(path_of(&rounded, across_r), path_of(&sharp, across));
        assert_eq!(path_of(&rounded, up_r), path_of(&sharp, up));
    }

    #[test]
    fn one_undo_takes_the_corner_back() {
        let (mut doc, across, _) = crossing();
        let before = path_of(&doc, across);
        pick(
            &mut doc,
            "fillet",
            &["Radius=0"],
            &[[3000.0, 0.0, 0.0], [2000.0, 500.0, 0.0]],
        );
        doc.undo();
        assert_eq!(path_of(&doc, across), before);
    }

    #[test]
    fn a_wall_trimmed_at_a_wall_keeps_its_door_where_it_stands() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        run(&mut doc, &["wall", "1000,-1000", "1000,1000", ""]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let (wall, cutter) = (ids[0], ids[1]);
        run(&mut doc, &["door", "2000,0"]);
        let door = doc.hosted_by(wall)[0];
        let before = doc
            .opo_object(door)
            .and_then(|o| o.host.as_ref())
            .map(|h| h.distance);
        pick(
            &mut doc,
            "walltrim",
            &[],
            &[[500.0, 0.0, 0.0], [1000.0, 500.0, 0.0]],
        );
        let path = path_of(&doc, wall);
        assert!(near(path[0], 1000.0, 0.0), "{path:?}");
        let after = doc
            .opo_object(door)
            .and_then(|o| o.host.as_ref())
            .map(|h| h.distance);
        // The start moved 1000 inward, so the door's distance from it is 1000 less.
        assert_eq!(after.zip(before).map(|(a, b)| b - a), Some(1000.0));
        assert!(doc.opo_object(cutter).is_some());
    }

    #[test]
    fn a_door_that_would_hang_past_the_new_end_refuses_the_trim_and_nothing_changes() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        run(&mut doc, &["wall", "1000,-1000", "1000,1000", ""]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        run(&mut doc, &["door", "500,0"]);
        let door = doc.hosted_by(ids[0])[0];
        let distance = |doc: &Document| {
            doc.opo_object(door)
                .and_then(|o| o.host.as_ref())
                .map(|h| h.distance)
        };
        let before = (path_of(&doc, ids[0]), distance(&doc));
        pick(
            &mut doc,
            "walltrim",
            &[],
            &[[200.0, 0.0, 0.0], [1000.0, 500.0, 0.0]],
        );
        assert_eq!((path_of(&doc, ids[0]), distance(&doc)), before);
    }

    #[test]
    fn a_wall_extended_to_a_wall_reaches_it_from_the_end_nearer_the_pick() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        run(&mut doc, &["wall", "6000,-1000", "6000,1000", ""]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        pick(
            &mut doc,
            "wallextendto",
            &[],
            &[[3500.0, 0.0, 0.0], [6000.0, 500.0, 0.0]],
        );
        let path = path_of(&doc, ids[0]);
        assert!(near(path[1], 6000.0, 0.0), "{path:?}");
        assert!(near(path[0], 0.0, 0.0));
    }

    #[test]
    fn a_wall_trimmed_to_a_straight_line_keeps_the_part_picked() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        let wall = doc.state().objects[0].id;
        doc.add(curva_kernel::Curve::line([1000.0, -1000.0, 0.0], [1000.0, 1000.0, 0.0]).unwrap());
        pick(
            &mut doc,
            "walltrim",
            &[],
            &[[500.0, 0.0, 0.0], [1000.0, 500.0, 0.0]],
        );
        let path = path_of(&doc, wall);
        assert!(near(path[0], 1000.0, 0.0), "{path:?}");
    }

    #[test]
    fn a_curve_only_pick_refuses_a_wall_and_asks_again() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "trim");
        let asked = processor.prompt();
        processor.click(&mut doc, [500.0, 0.0, 0.0]);
        assert_eq!(
            processor.prompt(),
            asked,
            "a wall was taken by a curve-only pick"
        );
    }

    #[test]
    fn a_wall_extended_to_a_straight_line_reaches_it() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", ""]);
        let wall = doc.state().objects[0].id;
        doc.add(curva_kernel::Curve::line([6000.0, -1000.0, 0.0], [6000.0, 1000.0, 0.0]).unwrap());
        pick(
            &mut doc,
            "wallextendto",
            &[],
            &[[3500.0, 0.0, 0.0], [6000.0, 500.0, 0.0]],
        );
        let path = path_of(&doc, wall);
        assert!(near(path[1], 6000.0, 0.0), "{path:?}");
    }
}
