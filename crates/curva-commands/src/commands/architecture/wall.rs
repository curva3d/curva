//! `Wall` (spec `docs/specs/opo-walls-and-doors.md` §3): drawn like a polyline, one wall for each
//! straight piece, joined at the corners by OPO. The preview is the real wall. Options: `Height`,
//! `Alignment` (which line of the build-up follows the clicks), `Flip` (which side the build-up
//! lies), `Close` and `Undo`.
//!
//! It adds one wall object for each straight side (#988), which the document builds with
//! `curva_architecture::builder`, joined where they meet. Walls stand upright on the height of
//! the first point.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run_with, run_points};
use curva_architecture::levels::values_on_level;
use curva_architecture::wall_types::{DEFAULT_NAME, wall_type_values, wall_types};
use curva_architecture::walls::{Alignment, Detail, Run, WALL_TYPE, WallSettings, build_runs};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

const CLOSE: &str = "Close";
const CHAIN: &str = "Chain";
pub(super) const HEIGHT: &str = "Height";
pub(super) const ALIGNMENT: &str = "Alignment";
pub(super) const FLIP: &str = "Flip";
const LOAD_BEARING: &str = "LoadBearing";
pub(super) const OFFSET: &str = "Offset";
pub(super) const BASE_OFFSET: &str = "BaseOffset";
pub(super) const TYPE: &str = "Type";
pub(super) const THICKNESS: &str = "Thickness";
pub(super) const TO_ABOVE: &str = "ToLevelAbove";

/// The names of the wall types the Type option offers, the default first.
pub(super) fn type_names() -> Vec<String> {
    wall_types().into_iter().map(|t| t.name).collect()
}

/// The recipe.
#[derive(Default)]
pub struct Wall;

/// The run moved sideways by `distance` (in the model's unit): to the left of its direction for
/// a positive distance and to the right for a negative one, with its corners kept sharp. A closed
/// run stays closed. Zero is the run itself. `None` when a side of the run reverses or vanishes, as a short side does when the offset
/// is larger than it: the walls would cross, so there is no wall to make.
pub(super) fn offset_run(run: &[Point], distance: f64) -> Option<Vec<Point>> {
    let out = offset_points(run, distance);
    collapsed_side(run, distance).is_none().then_some(out)
}

/// The first side of `run` that the offset turns round or leaves with no length, numbered from 1.
/// Each side of the offset run must keep its direction and have a length. Past the middle of a
/// closed run its sides turn round, and a short side turns round too whatever the run.
pub(super) fn collapsed_side(run: &[Point], distance: f64) -> Option<usize> {
    // A corner picked again at the same place is no side: it is dropped, not blamed on the offset.
    let mut run = run.to_vec();
    run.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9);
    if distance == 0.0 || run.len() < 2 {
        return None;
    }
    let out = offset_points(&run, distance);
    run.windows(2)
        .zip(out.windows(2))
        .position(|(a, b)| {
            let (d, e) = (
                [a[1][0] - a[0][0], a[1][1] - a[0][1]],
                [b[1][0] - b[0][0], b[1][1] - b[0][1]],
            );
            let (len, new_len) = (d[0].hypot(d[1]), e[0].hypot(e[1]));
            new_len <= 1e-9 * len || d[0] * e[0] + d[1] * e[1] <= 0.0
        })
        .map(|side| side + 1)
}

/// The run moved sideways, as [`offset_run`] without the check for a collapsed closed run.
fn offset_points(run: &[Point], distance: f64) -> Vec<Point> {
    if distance == 0.0 || run.len() < 2 {
        return run.to_vec();
    }
    let closed = run.len() >= 4 && curva_kernel::gap(run[0], run[run.len() - 1]) < 1e-9;
    let pts: &[Point] = if closed { &run[..run.len() - 1] } else { run };
    let n = pts.len();
    // The segments' unit directions and left normals, in plan. A segment of no length is none.
    let segment = |a: Point, b: Point| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        (len > f64::EPSILON).then(|| ([dx / len, dy / len], [-dy / len, dx / len]))
    };
    let segs: Vec<Option<([f64; 2], [f64; 2])>> = (0..if closed { n } else { n - 1 })
        .map(|i| segment(pts[i], pts[(i + 1) % n]))
        .collect();
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let prev = if closed {
            segs[(i + n - 1) % n]
        } else {
            i.checked_sub(1).and_then(|j| segs[j])
        };
        let next = if closed {
            segs[i]
        } else {
            segs.get(i).copied().flatten()
        };
        let p = pts[i];
        let moved = match (prev, next) {
            (Some((u1, n1)), Some((u2, n2))) => {
                let cross = u1[0] * u2[1] - u1[1] * u2[0];
                if cross.abs() < 1e-12 {
                    // Parallel: the shared normal is the joint's.
                    [p[0] + distance * n1[0], p[1] + distance * n1[1]]
                } else {
                    // The two offset lines meet: the mitre.
                    let a1 = [p[0] + distance * n1[0], p[1] + distance * n1[1]];
                    let a2 = [p[0] + distance * n2[0], p[1] + distance * n2[1]];
                    let t = ((a2[0] - a1[0]) * u2[1] - (a2[1] - a1[1]) * u2[0]) / cross;
                    [a1[0] + t * u1[0], a1[1] + t * u1[1]]
                }
            }
            (Some((_, n1)), None) => [p[0] + distance * n1[0], p[1] + distance * n1[1]],
            (None, Some((_, n2))) => [p[0] + distance * n2[0], p[1] + distance * n2[1]],
            (None, None) => [p[0], p[1]],
        };
        out.push([moved[0], moved[1], p[2]]);
    }
    if closed {
        out.push(out[0]);
    }
    out
}

/// Whether the last point is back on the first, after at least two others.
fn closes_on_start(points: &[Point]) -> bool {
    points.len() >= 4 && curva_kernel::gap(points[0], points[points.len() - 1]) < 1e-9
}

impl Recipe for Wall {
    const NAME: &'static str = "wall";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::size(HEIGHT, 3000.0, false),
        OptionDef::size(THICKNESS, 200.0, false),
        OptionDef::name(ALIGNMENT, "Centre"),
        OptionDef::toggle(FLIP, false),
        OptionDef::toggle(LOAD_BEARING, true),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::signed_distance(BASE_OFFSET, 0.0),
        OptionDef::name(TYPE, DEFAULT_NAME),
        OptionDef::toggle(TO_ABOVE, true),
        OptionDef::toggle(CHAIN, true),
        OptionDef::finish(CLOSE),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        if option == TYPE {
            return Some(type_names());
        }
        (option == ALIGNMENT).then(|| Alignment::ALL.iter().map(|a| a.name().to_owned()).collect())
    }

    fn check_option(&self, cx: &Context<'_>, name: &str, value: f64) -> Result<(), Message> {
        if name != OFFSET {
            return Ok(());
        }
        match collapsed_side(&run_points(cx), value) {
            Some(side) => Err(Message::with("error.offset_side", vec![side.to_string()])),
            None => Ok(()),
        }
    }

    fn check_point(&self, cx: &Context<'_>, at: Point) -> Result<(), Message> {
        let mut run = run_points(cx);
        run.push(at);
        match collapsed_side(&run, cx.number(OFFSET)) {
            Some(side) => Err(Message::with("error.offset_side", vec![side.to_string()])),
            None => Ok(()),
        }
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = point_run_with(
            cx,
            "prompt.wall.start",
            "prompt.wall.next",
            "prompt.wall.more",
            2,
        );
        // Without Chain the command is one wall: it ends at the second point.
        let single = !cx.toggle(CHAIN) && run_points(cx).len() >= 2;
        if single || closes_on_start(&run_points(cx)) {
            steps.pop();
            return steps;
        }
        let offered: &[&'static str] = match run_points(cx).len() {
            0 => &[
                HEIGHT,
                ALIGNMENT,
                FLIP,
                OFFSET,
                BASE_OFFSET,
                TYPE,
                LOAD_BEARING,
                CHAIN,
            ],
            1 | 2 => &[
                HEIGHT,
                ALIGNMENT,
                FLIP,
                OFFSET,
                BASE_OFFSET,
                TYPE,
                LOAD_BEARING,
                "Undo",
            ],
            _ => &[
                HEIGHT,
                ALIGNMENT,
                FLIP,
                OFFSET,
                BASE_OFFSET,
                TYPE,
                CLOSE,
                "Undo",
            ],
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(&with_above(cx, offered));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut points = run_points(cx);
        if cx.mode == Some(CLOSE) && points.len() >= 3 {
            points.push(points[0]);
        }
        if points.len() < 2 {
            return Ok(Made::default());
        }
        walls_made(cx, vec![points])
    }
}

/// Each run with the command's settings and the values its wall object keeps: the wall type's
/// (its layers and others) with the command's own on top. The type's location line applies
/// unless an alignment has been typed; a typed alignment wins.
fn with_type(
    cx: &Context<'_>,
    flip: bool,
    unit: f64,
    runs: Vec<Vec<Point>>,
) -> Result<Vec<Run>, Message> {
    // A name typed in the command must be one Curva has; it is refused, not replaced by a default.
    let type_name = cx.name(TYPE);
    let stored = wall_type_values(&type_name);
    if cx.typed(TYPE) && stored.is_none() {
        return Err(Message::with("error.wall.type", vec![type_name]));
    }
    let mut values = stored.unwrap_or_default();
    // A style with layers of its own keeps them: a typed Thickness applies only to a plain wall.
    let styled = values.contains_key("layers");
    let alignment_name = cx.name(ALIGNMENT);
    let named = Alignment::named(&alignment_name);
    if cx.typed(ALIGNMENT) && named.is_none() {
        return Err(Message::with("error.wall.alignment", vec![alignment_name]));
    }
    let mut alignment = named.unwrap_or_default();
    if !cx.typed(ALIGNMENT) {
        let line = values
            .get("location_line")
            .and_then(|v| v.as_str())
            .and_then(Alignment::from_opo);
        if let Some(line) = line {
            alignment = line;
        }
    }
    let settings = WallSettings {
        height: cx.number(HEIGHT) * unit,
        alignment,
        flip,
    };
    values.extend(settings.values());
    if cx.typed(THICKNESS) && !styled {
        values.insert(
            "layers".into(),
            plain_layers(cx.number(THICKNESS) * unit / 1000.0),
        );
    }
    // A load-bearing wall is a structure the model keeps: the wall type says so.
    values.insert("load_bearing".into(), cx.toggle(LOAD_BEARING).into());
    values.insert(
        "base_offset".into(),
        (cx.number(BASE_OFFSET) * unit / 1000.0).into(),
    );
    Ok(runs
        .into_iter()
        .map(|run| (run, settings, values.clone()))
        .collect())
}

/// One layer of `metres` thickness, made from the layer the wall type defaults to, so its other
/// values stay as the type has them. A typed Thickness makes the wall of this one layer.
fn plain_layers(metres: f64) -> serde_json::Value {
    let defaults = curva_architecture::settings::parameters(WALL_TYPE)
        .into_iter()
        .find(|p| p.name == "layers")
        .map(|p| p.default)
        .unwrap_or_else(|| serde_json::json!([]));
    let mut layer = defaults
        .get(0)
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    layer["material"] = "plain".into();
    layer["thickness"] = metres.into();
    layer["function"] = "structure".into();
    layer["core"] = true.into();
    serde_json::json!([layer])
}

/// `offered`, with `ToLevelAbove` too when there is a level above the current one to reach.
pub(super) fn with_above(cx: &Context<'_>, offered: &[&'static str]) -> Vec<&'static str> {
    let levels = &cx.doc.state().levels;
    let mut offered = offered.to_vec();
    if !cx.name(TYPE).is_empty()
        && wall_type_values(&cx.name(TYPE)).is_some_and(|v| v.contains_key("layers"))
    {
        offered.retain(|o| *o != THICKNESS);
    } else if !offered.contains(&THICKNESS) {
        offered.push(THICKNESS);
    }
    if levels
        .current()
        .is_some_and(|l| levels.above(l.id).is_some())
    {
        offered.push(TO_ABOVE);
    }
    offered
}

/// The location line a wall type stores, when it is one Curva does not know: the default alignment
/// is used for it, and the line is kept as stored.
fn unknown_stored_line(type_name: &str) -> Option<String> {
    let values = wall_type_values(type_name)?;
    let line = values.get("location_line")?.as_str()?;
    Alignment::from_opo(line).is_none().then(|| line.to_owned())
}

/// The runs with every point at `height`.
fn at_height(mut runs: Vec<Vec<Point>>, height: f64) -> Vec<Vec<Point>> {
    for p in runs.iter_mut().flatten() {
        p[2] = height;
    }
    runs
}

/// The straight sides of a run (in the model's unit) that become walls: those shorter than a
/// millimetre are none, as the builder has it.
fn sides(run: &[Point], unit: f64) -> impl Iterator<Item = [Point; 2]> {
    run.windows(2)
        .map(|pair| [pair[0], pair[1]])
        .filter(move |[a, b]| (b[0] - a[0]).hypot(b[1] - a[1]) * unit >= 1.0)
}

/// One wall object for each straight side of each run, so each side has its own values. The
/// document builds them from their paths and values, joining those that meet. A path runs the
/// way the build-up lies, so flipping is drawing the other way.
fn wall_objects(runs: Vec<Run>, flip: bool, unit: f64, level: Option<OnLevel>) -> Vec<Shape> {
    let mut walls = Vec::new();
    for (run, _, values) in runs {
        for mut path in sides(&run, unit) {
            if flip {
                path.reverse();
            }
            let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, path.to_vec());
            wall.values.clone_from(&values);
            wall.level = level;
            walls.push(Shape::Opo(wall));
        }
    }
    walls
}

/// Walls along `runs` (in the model's unit) with the command's `Height`, `Alignment`, `Flip` and
/// `Type`: one wall object for each straight side, or for the preview the same walls built here as plain
/// solids, before there are objects. Shared by `Wall`, `WallRectangle` and `WallFromCurves`.
pub(super) fn walls_made(cx: &Context<'_>, runs: Vec<Vec<Point>>) -> Result<Made, Message> {
    // OPO and the building model work in millimetres; the model may not.
    let unit = cx.doc.state().unit.millimetres();
    let flip = cx.toggle(FLIP);
    // Offset moves each drawn line before it is handed over (the model's unit).
    let offset = cx.number(OFFSET);
    let runs: Vec<Vec<Point>> = runs
        .iter()
        .map(|run| offset_run(run, offset))
        .collect::<Option<_>>()
        .ok_or_else(|| Message::new("error.offset_collapsed"))?;
    let pieces: usize = runs.iter().map(|r| sides(r, unit).count()).sum();
    // A side under a millimetre is no wall: nothing made says why, and a few made say how many were left out.
    let tiny = runs
        .iter()
        .map(|r| r.len().saturating_sub(1))
        .sum::<usize>()
        - pieces;
    if pieces == 0 && tiny > 0 {
        if cx.previewing {
            return Ok(Made::default());
        }
        return Err(Message::new("error.wall.tiny"));
    }
    let key = if pieces == 1 {
        "done.wall.one"
    } else {
        "done.wall"
    };
    // Walls are drawn on the current level, at its height.
    let level = cx.doc.state().levels.current();
    let runs = match level {
        Some(level) => at_height(runs, level.elevation),
        None => runs,
    };
    let on_level = level.map(|level| OnLevel {
        id: level.id,
        reaches_above: cx.toggle(TO_ABOVE),
    });
    // A location line the type stores that Curva does not know is kept as stored; the reply says so.
    let unknown_line = (!cx.typed(ALIGNMENT))
        .then(|| unknown_stored_line(&cx.name(TYPE)))
        .flatten();
    let message = Some(if tiny > 0 {
        Message::with("done.wall.tiny", vec![pieces.to_string(), tiny.to_string()])
    } else {
        match unknown_line {
            Some(line) => Message::with("done.wall.kept_line", vec![pieces.to_string(), line]),
            None => Message::with(key, vec![pieces.to_string()]),
        }
    });
    let failed = |e: &dyn std::fmt::Display| Message::with("error.geometry", vec![e.to_string()]);
    let typed = with_type(cx, flip, unit, runs)?;
    if !cx.previewing {
        let add = wall_objects(typed, flip, unit, on_level);
        return Ok(Made {
            add,
            message,
            ..Made::default()
        });
    }
    let built_runs: Vec<Run> = typed
        .into_iter()
        .map(|(run, settings, values)| {
            let mm: Vec<Point> = run.iter().map(|p| p.map(|c| c * unit)).collect();
            let base = mm.first().map_or(0.0, |p| p[2]);
            let levels = &cx.doc.state().levels;
            let values = values_on_level(levels, unit, on_level, &values, base);
            (mm, settings, values)
        })
        .collect();
    let built = build_runs(&built_runs, &[], Detail::Medium).map_err(|e| failed(&e))?;
    Ok(Made {
        add: to_model_unit(built.solids, unit).map_err(|e| failed(&e))?,
        message,
        ..Made::default()
    })
}

/// The built solids in the model's unit: they are built in millimetres, scaled back by `unit`.
fn to_model_unit(
    solids: Vec<curva_kernel::Body>,
    unit: f64,
) -> Result<Vec<Shape>, curva_kernel::KernelError> {
    let back = 1.0 / unit;
    let scale = [
        [back, 0.0, 0.0, 0.0],
        [0.0, back, 0.0, 0.0],
        [0.0, 0.0, back, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    solids
        .into_iter()
        .map(|body| {
            Ok(Shape::Body(if (unit - 1.0).abs() < f64::EPSILON {
                body
            } else {
                body.transformed(scale)?
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::offset_run;
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::Shape;
    use curva_document::opo::OpoObject;
    use curva_document::opo::PATH;

    /// The volumes of the solids the wall objects are built of.
    fn volumes(doc: &Document) -> Vec<f64> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| o.shape.as_instance())
            .flat_map(|i| doc.instance_shapes(&i))
            .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
            .collect()
    }

    #[test]
    fn after_two_corners_the_prompt_says_enter_ends_the_wall() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["wall", "0,0", "5000,0"]);
        let question = processor.question().unwrap_or_default();
        assert!(question.contains("Press Enter"), "{question}");
    }

    #[test]
    fn enter_after_one_corner_says_a_wall_needs_a_second_corner() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["wall", "0,0", ""]);
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("A wall needs a second corner.")),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn a_piece_under_a_millimetre_is_refused_with_a_reason() {
        // 0.5 mm long, in a millimetre model: under the 1 mm a wall needs, so nothing is made.
        let mut doc = Document::default();
        let processor = run(&mut doc, &["wall", "0,0", "0.5,0", ""]);
        assert!(doc.state().objects.is_empty());
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("at least a millimetre")),
            "{:?}",
            processor.log()
        );
    }

    #[test]
    fn a_wall_meeting_another_at_a_t_leaves_the_through_wall_whole() {
        // Decision 0026: cores join core, so the through wall is not cut, and the other ends on it.
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "10000,0", ""]);
        run(&mut doc, &["wall", "5000,-3000", "5000,0", ""]);
        assert_eq!(
            paths(&doc),
            vec![
                vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]],
                vec![[5000.0, -3000.0, 0.0], [5000.0, 0.0, 0.0]],
            ]
        );
    }

    #[test]
    fn a_cross_keeps_both_walls_whole() {
        // Decision 0026: the cores join, so both walls stay as drawn: two walls, not four.
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "10000,0", ""]);
        run(&mut doc, &["wall", "5000,-3000", "5000,3000", ""]);
        assert_eq!(paths(&doc).len(), 2);
        assert_eq!(
            paths(&doc)[1],
            vec![[5000.0, -3000.0, 0.0], [5000.0, 3000.0, 0.0]]
        );
    }

    #[test]
    fn escape_halfway_leaves_nothing_behind() {
        // The model after the first wall is the model the cancelled command leaves.
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "10000,0", ""]);
        let finished = doc.state().clone();
        let mut processor = run(&mut doc, &["wall", "0,0", "0,5000"]);
        processor.cancel(&mut doc);
        assert_eq!(doc.state(), &finished);
    }

    #[test]
    fn walls_of_different_height_keep_their_own_heights_where_they_meet() {
        // OPO keeps a height in metres: 2000 mm is 2.0 and 3000 mm is 3.0.
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2000", "0,0", "10000,0", ""]);
        run(
            &mut doc,
            &["wall", "height", "3000", "10000,0", "10000,5000", ""],
        );
        let heights: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .map(|w| w.values["unconnected_height"].as_f64().unwrap())
            .collect();
        assert_eq!(heights, vec![2.0, 3.0]);
    }

    #[test]
    fn two_clicks_make_one_wall() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        assert!(!processor.is_running());
        assert!(
            processor.log().iter().any(|l| l.contains("Made 1 wall.")),
            "{:?}",
            processor.log()
        );
        // A wall object, kept with its path and values.
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 1);
        assert!(doc.opo_object(objects[0].id).is_some());
        let v = volumes(&doc);
        assert_eq!(v.len(), 1);
        // The library wall is 230 mm thick; 3 m high by default.
        assert!((v[0] - 5000.0 * 230.0 * 3000.0).abs() < 5e5, "{v:?}");
    }

    #[test]
    fn a_closed_run_makes_four_joined_walls() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "0,0", "4000,0", "4000,3000", "0,3000", "close"],
        );
        let v = volumes(&doc);
        assert_eq!(v.len(), 4);
        // Mitred corners: the walls fill the centreline length once, 14 m.
        let total: f64 = v.iter().sum();
        assert!((total - 14000.0 * 230.0 * 3000.0).abs() < 2e6, "{total}");
    }

    /// The path of every wall object, in the order made.
    fn paths(doc: &Document) -> Vec<Vec<[f64; 3]>> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .map(|w| w.inputs[PATH].clone())
            .collect()
    }

    #[test]
    fn each_straight_side_is_its_own_wall_and_one_undo_takes_all() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "4000,0", "4000,3000", ""]);
        assert_eq!(
            paths(&doc),
            vec![
                vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]],
                vec![[4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]],
            ]
        );
        assert!(doc.undo(), "one undo step");
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn a_flipped_run_reverses_each_side() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "flip", "0,0", "4000,0", "4000,3000", ""],
        );
        assert_eq!(
            paths(&doc),
            vec![
                vec![[4000.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
                vec![[4000.0, 3000.0, 0.0], [4000.0, 0.0, 0.0]],
            ]
        );
    }

    #[test]
    fn an_offset_open_corner_meets_at_its_mitre() {
        // Left of +x is +y, left of +y is -x: the corner at (5000,0) moves to (4000,1000).
        let run = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]];
        assert_eq!(
            offset_run(&run, 1000.0).expect("a run"),
            vec![
                [0.0, 1000.0, 0.0],
                [4000.0, 1000.0, 0.0],
                [4000.0, 4000.0, 0.0]
            ]
        );
        assert_eq!(offset_run(&run, 0.0).expect("a run"), run.to_vec());
    }

    #[test]
    fn an_offset_closed_square_shrinks_inwards_and_stays_closed() {
        // Counter-clockwise, its left side is inside.
        let square = [
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
            [0.0, 0.0, 0.0],
        ];
        assert_eq!(
            offset_run(&square, 1000.0).expect("a run"),
            vec![
                [1000.0, 1000.0, 0.0],
                [3000.0, 1000.0, 0.0],
                [3000.0, 3000.0, 0.0],
                [1000.0, 3000.0, 0.0],
                [1000.0, 1000.0, 0.0],
            ]
        );
    }

    #[test]
    fn offset_moves_the_drawn_wall_to_its_left() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "offset", "1000", "0,0", "5000,0", ""]);
        let wall = doc
            .state()
            .objects
            .iter()
            .find_map(|o| doc.opo_object(o.id).filter(|w| w.opo_type == WALL_TYPE))
            .expect("a wall");
        let path = wall.inputs.get(PATH).cloned().expect("a path");
        assert_eq!(path, vec![[0.0, 1000.0, 0.0], [5000.0, 1000.0, 0.0]]);
    }

    #[test]
    fn without_chain_the_command_ends_after_one_wall() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["wall", "chain", "0,0", "5000,0"]);
        assert!(!processor.is_running());
        assert_eq!(volumes(&doc).len(), 1);
    }

    #[test]
    fn enter_on_the_defaults_makes_the_same_wall_in_a_metre_model() {
        let mut millimetres = Document::default();
        run(&mut millimetres, &["wall", "0,0", "2000,0", ""]);
        let mut metres = Document::default();
        metres.set_unit(curva_document::Unit::Metres, false);
        run(&mut metres, &["wall", "0,0", "2,0", ""]);
        let (mm, m) = (volumes(&millimetres)[0], volumes(&metres)[0] * 1e9);
        assert!((mm - m).abs() < 1e-6 * mm, "{mm} {m}");
    }

    #[test]
    fn height_is_an_option() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "2000,0", ""]);
        let v = volumes(&doc);
        assert!((v[0] - 2000.0 * 230.0 * 3000.0).abs() < 5e5, "{v:?}");
    }

    #[test]
    fn load_bearing_is_an_option_that_starts_on_and_is_kept_by_the_wall() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "2000,0", ""]);
        let kept = |doc: &Document| {
            doc.state().objects.iter().find_map(|o| match &o.shape {
                Shape::Opo(opo) if opo.opo_type == WALL_TYPE => {
                    opo.values.get("load_bearing").and_then(|v| v.as_bool())
                }
                _ => None,
            })
        };
        assert_eq!(
            kept(&doc),
            Some(true),
            "it starts on, as the wall type does"
        );
        let mut doc = Document::default();
        run(&mut doc, &["wall", "LoadBearing=No", "0,0", "2000,0", ""]);
        assert_eq!(
            kept(&doc),
            Some(false),
            "a wall drawn with it off is not load-bearing"
        );
        // Typing the option's name alone flips it, so the wall is not load-bearing either.
        let mut doc = Document::default();
        run(&mut doc, &["wall", "loadbearing", "0,0", "2000,0", ""]);
        assert_eq!(
            kept(&doc),
            Some(false),
            "typing the name alone turns it off too"
        );
    }

    #[test]
    fn typed_lengths_work_and_undo_takes_back_a_point() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "900,900", "undo", "3000<0", ""]);
        let v = volumes(&doc);
        assert_eq!(v.len(), 1);
        assert!((v[0] - 3000.0 * 230.0 * 3000.0).abs() < 5e5, "{v:?}");
    }

    #[test]
    fn the_preview_is_the_wall() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["wall", "0,0", "5000,0"]);
        assert!(processor.is_running());
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn a_negative_offset_moves_the_drawn_wall_to_its_right() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "offset", "-1000", "0,0", "5000,0", ""]);
        let path = doc
            .state()
            .objects
            .iter()
            .find_map(|o| doc.opo_object(o.id).filter(|w| w.opo_type == WALL_TYPE))
            .and_then(|w| w.inputs.get(PATH).cloned())
            .expect("a path");
        assert_eq!(path, vec![[0.0, -1000.0, 0.0], [5000.0, -1000.0, 0.0]]);
    }

    #[test]
    fn a_negative_offset_at_a_corner_meets_at_its_mitre_on_the_right() {
        // Right of +x is -y, right of +y is +x: the corner at (5000,0) moves to (6000,-1000).
        let run = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]];
        assert_eq!(
            offset_run(&run, -1000.0).expect("a run"),
            vec![
                [0.0, -1000.0, 0.0],
                [6000.0, -1000.0, 0.0],
                [6000.0, 4000.0, 0.0]
            ]
        );
    }

    #[test]
    fn a_negative_offset_of_a_closed_square_grows_it_and_stays_closed() {
        let square = [
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
            [0.0, 0.0, 0.0],
        ];
        let grown = offset_run(&square, -1000.0).expect("grows");
        assert_eq!(grown.first(), grown.last());
        assert_eq!(grown[0], [-1000.0, -1000.0, 0.0]);
        assert_eq!(grown[2], [5000.0, 5000.0, 0.0]);
    }

    #[test]
    fn a_closed_run_that_collapses_has_no_offset() {
        let square = [
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
            [0.0, 0.0, 0.0],
        ];
        assert!(
            offset_run(&square, 1999.0).is_some(),
            "just short of the middle"
        );
        assert!(offset_run(&square, 2000.0).is_none(), "shrunk to nothing");
        assert!(offset_run(&square, 2500.0).is_none(), "turned inside out");
    }

    #[test]
    fn an_open_run_with_a_short_middle_side_is_refused_when_the_offset_is_too_large() {
        // Up 4000, a 100 mm step across, then back: the step's offset turns round at 150 mm,
        // and the walls would cross.
        let run = [
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 100.0, 0.0],
            [0.0, 100.0, 0.0],
        ];
        assert!(offset_run(&run, 20.0).is_some(), "small enough");
        assert!(offset_run(&run, 150.0).is_none(), "the step turns round");
    }

    #[test]
    fn a_collapsed_closed_run_makes_no_wall_and_says_so() {
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &[
                "wall",
                "offset",
                "2000",
                "0,0",
                "4000,0",
                "4000,4000",
                "0,4000",
                "close",
            ],
        );
        assert!(doc.state().objects.is_empty(), "no wall");
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("no wall was made")),
            "{:?}",
            processor.log()
        );
    }

    /// The values of the wall object stored in the document.
    fn wall_object(doc: &Document) -> &OpoObject {
        doc.state()
            .objects
            .iter()
            .find_map(|o| doc.opo_object(o.id).filter(|w| w.opo_type == WALL_TYPE))
            .expect("a wall")
    }

    /// The first layer's thickness of each wall, in metres, in the order the walls were made.
    fn thicknesses(doc: &Document) -> Vec<f64> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id).filter(|w| w.opo_type == WALL_TYPE))
            .map(|w| {
                w.values["layers"][0]["thickness"]
                    .as_f64()
                    .expect("thickness")
            })
            .collect()
    }

    #[test]
    fn a_typed_thickness_is_not_a_style_and_a_picked_style_wins() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "Thickness", "250", "0,0", "3000,0", ""]);
        // A style picked for the next wall is the value, not the 250 typed for the last one.
        run(
            &mut doc,
            &["wall", "type", "Concrete 200", "3000,0", "6000,0", ""],
        );
        // The style picked stays for the next wall (names are remembered), so it is 200 again.
        run(&mut doc, &["wall", "6000,0", "9000,0", ""]);
        // The plain default type takes the typed thickness that was remembered.
        run(
            &mut doc,
            &["wall", "type", "Default", "9000,0", "12000,0", ""],
        );
        let t = thicknesses(&doc);
        assert_eq!(t.len(), 4, "{t:?}");
        assert!((t[0] - 0.25).abs() < 1e-9, "{t:?}");
        assert!((t[1] - 0.2).abs() < 1e-9, "the picked style, {t:?}");
        assert!((t[2] - 0.2).abs() < 1e-9, "the style stays, {t:?}");
        assert!((t[3] - 0.25).abs() < 1e-9, "the default takes 250, {t:?}");
    }

    #[test]
    fn a_type_sets_the_layers_of_the_wall() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "type", "Concrete 200", "0,0", "5000,0", ""],
        );
        let layers = wall_object(&doc).values["layers"]
            .as_array()
            .expect("layers")
            .len();
        assert_eq!(layers, 1, "Concrete 200 is one layer");
        // 200 mm thick, 3000 high, 5 m long: the type's layers are the wall.
        let v = volumes(&doc);
        assert!((v[0] - 5000.0 * 200.0 * 3000.0).abs() < 5e5, "{v:?}");
    }

    #[test]
    fn base_offset_is_the_walls_value_and_the_path_stays() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "baseoffset", "500", "0,0", "5000,0", ""],
        );
        let wall = doc
            .state()
            .objects
            .iter()
            .find_map(|o| doc.opo_object(o.id).filter(|w| w.opo_type == WALL_TYPE))
            .expect("a wall");
        let path = wall.inputs.get(PATH).cloned().expect("a path");
        assert_eq!(path, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        assert_eq!(wall.values["base_offset"], 0.5);
        // The wall keeps its height: 3000 high, 230 thick, 5 m long.
        let v = volumes(&doc);
        assert_eq!(v.len(), 1);
        assert!((v[0] - 5000.0 * 230.0 * 3000.0).abs() < 5e5, "{v:?}");
    }

    #[test]
    fn a_type_location_line_applies_unless_an_alignment_is_typed() {
        let ext = "External, concrete 200 + 120 insulation and render";
        let mut untyped = Document::default();
        run(&mut untyped, &["wall", "type", ext, "0,0", "5000,0", ""]);
        assert_eq!(wall_object(&untyped).values["location_line"], "core_centre");
        let mut typed = Document::default();
        run(
            &mut typed,
            &[
                "wall",
                "alignment",
                "Centre",
                "type",
                ext,
                "0,0",
                "5000,0",
                "",
            ],
        );
        assert_eq!(
            wall_object(&typed).values["location_line"],
            "wall_centre",
            "a typed alignment wins"
        );
    }
}

#[cfg(test)]
mod repeated_corner_tests {
    use super::collapsed_side;

    #[test]
    fn a_corner_picked_again_is_not_blamed_on_the_offset() {
        let run = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        assert_eq!(collapsed_side(&run, 150.0), None);
    }
}
