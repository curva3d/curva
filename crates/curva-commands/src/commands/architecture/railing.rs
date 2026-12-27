//! `Railing` (spec `docs/specs/railings.md`): click the points of the path and press Enter, or
//! choose `FromCurves` and pick open lines and polylines. The preview is the real railing.
//! Options: `Height` of the top rail, `Elevation` of the path above the level, `Alignment` of the
//! railing on the path with a sideways `Offset`, `Infill` (balusters, rails, glass or mesh) and the sizes of its parts.
//!
//! One railing object is made for each path, kept with its path and the values the options set;
//! the document builds it with `curva_architecture::builder`.

use super::wall::{ALIGNMENT, OFFSET, offset_run};
use super::wall_shapes::straight_run;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::railings::{
    self, Infill, PATH, RAILING_TYPE, RailingSettings, Values, post_size_mm,
};
use curva_architecture::stairs;
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::on_slab::{self, Gone, OnSlab, Side};
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point};

const FROM_CURVES: &str = "FromCurves";
const ON_OBJECT: &str = "OnObject";
const RE_SIDE: &str = "ReSide";
const INSET: &str = "Inset";
const START: &str = "prompt.railing.start";
const NEXT: &str = "prompt.railing.next";
const HEIGHT: &str = "Height";
const ELEVATION: &str = "BaseOffset";
const INFILL: &str = "Infill";
const POST_SIZE: &str = "PostSize";
const POST_SPACING: &str = "PostSpacing";
const RAIL_DIAMETER: &str = "RailDiameter";
const BALUSTER_DIAMETER: &str = "BalusterDiameter";
const BALUSTER_SPACING: &str = "BalusterSpacing";
const RAIL_LIFT: &str = "RailLift";
const RAIL_STOP_START: &str = "RailStopStart";
const RAIL_STOP_END: &str = "RailStopEnd";
const DELETE_INPUT: &str = "DeleteInput";
const LOAD_BEARING: &str = "LoadBearing";
/// Whether the railing has posts, a middle rail, and its top rail: the OPO inputs `with_posts`,
/// `middle_rail` and `top_rail`.
const POSTS: &str = "Posts";
const MIDDLE_RAIL: &str = "MiddleRail";
const TOP_RAIL: &str = "TopRail";
/// The choices of the top rail, as OPO's `top_rail` names them.
const TOP_RAILS: [&str; 3] = ["Auto", "Yes", "No"];

/// The alignments VisualARQ offers for a railing on its path.
const ALIGNMENTS: [&str; 3] = ["Centre", "Right", "Left"];

/// The options a path point or a curve pick offers.
const SETTINGS: [&str; 12] = [
    HEIGHT,
    ALIGNMENT,
    OFFSET,
    ELEVATION,
    INFILL,
    POST_SIZE,
    POST_SPACING,
    RAIL_DIAMETER,
    BALUSTER_DIAMETER,
    RAIL_LIFT,
    RAIL_STOP_START,
    RAIL_STOP_END,
];

/// The recipe.
#[derive(Default)]
pub struct Railing;

/// The straight runs of the curves picked for a railing, and the ids of those used. An error when
/// curves are picked but none is a straight run.
fn curve_paths(cx: &Context<'_>, used: &mut Vec<u64>) -> Result<Vec<Vec<Point>>, Message> {
    let mut paths = Vec::new();
    for &id in objects(cx, 0) {
        let curve = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve());
        if let Some(run) = curve.and_then(railing_run) {
            paths.push(run);
            used.push(id);
        }
    }
    if paths.is_empty() && !objects(cx, 0).is_empty() {
        return Err(Message::new("error.railing.straight"));
    }
    Ok(paths)
}

impl Recipe for Railing {
    const NAME: &'static str = "railing";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(HEIGHT, 1000.0, false),
        OptionDef::signed_distance(ELEVATION, 0.0),
        OptionDef::name(ALIGNMENT, "Centre"),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(INFILL, "Balusters"),
        OptionDef::distance(POST_SIZE, 50.0, false),
        OptionDef::distance(POST_SPACING, 1200.0, false),
        OptionDef::distance(RAIL_DIAMETER, 50.0, false),
        OptionDef::distance(BALUSTER_DIAMETER, 16.0, false),
        OptionDef::distance(BALUSTER_SPACING, 120.0, false),
        OptionDef::signed_distance(RAIL_LIFT, 0.0),
        OptionDef::distance(RAIL_STOP_START, 0.0, true),
        OptionDef::distance(RAIL_STOP_END, 0.0, true),
        OptionDef::toggle(DELETE_INPUT, false),
        OptionDef::toggle(LOAD_BEARING, false),
        OptionDef::toggle(POSTS, true),
        OptionDef::toggle(MIDDLE_RAIL, false),
        OptionDef::name(TOP_RAIL, "Auto"),
        OptionDef::mode(FROM_CURVES),
        OptionDef::mode(ON_OBJECT),
        OptionDef::mode(RE_SIDE),
        OptionDef::distance(INSET, 50.0, false),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            ALIGNMENT => Some(ALIGNMENTS.iter().map(|a| (*a).to_owned()).collect()),
            INFILL => Some(Infill::ALL.iter().map(|i| i.name().to_owned()).collect()),
            TOP_RAIL => Some(TOP_RAILS.iter().map(|t| (*t).to_owned()).collect()),
            _ => None,
        }
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut settings = SETTINGS.to_vec();
        settings.push(BALUSTER_SPACING);
        settings.push(LOAD_BEARING);
        settings.push(POSTS);
        settings.push(MIDDLE_RAIL);
        settings.push(TOP_RAIL);
        if cx.mode == Some(ON_OBJECT) {
            settings.push(INSET);
            return on_object_steps(cx, &settings);
        }
        if cx.mode == Some(RE_SIDE) {
            settings.push(INSET);
            return side_steps(cx.values, &settings);
        }
        if cx.mode == Some(FROM_CURVES) {
            settings.push(DELETE_INPUT);
            return vec![
                StepDef::objects("prompt.railing.curves")
                    .curves()
                    .offering(&settings),
            ];
        }
        let values = cx.values;
        // One step for each answer so far: a point, or the Enter that closed a railing's path.
        let mut steps: Vec<StepDef> = (0..values.len())
            .map(|i| {
                let starts = i == 0 || values[i - 1] == Value::Empty;
                StepDef::point(if starts { START } else { NEXT })
            })
            .collect();
        // An Enter with nothing drawn since the last railing's Enter ends the command.
        let ended = matches!(values.last(), Some(Value::Empty))
            && (values.len() == 1 || values[values.len() - 2] == Value::Empty);
        if ended {
            return steps;
        }
        let run = current_run(values);
        let pending = match values.last() {
            None => StepDef::point(START),
            // After a railing's Enter, a point starts the next one, and an Enter ends the command.
            Some(Value::Empty) => StepDef::point(START).optional(),
            Some(_) => {
                let mut step = StepDef::point(NEXT);
                if let Some(last) = run.last() {
                    step = step.from(*last);
                }
                if run.len() >= 2 {
                    step = step.optional();
                }
                step
            }
        };
        // The settings are offered whenever no railing is half drawn; while one is, only Undo.
        let offered: Vec<&'static str> =
            if values.is_empty() || matches!(values.last(), Some(Value::Empty)) {
                settings.push(FROM_CURVES);
                settings.push(ON_OBJECT);
                settings
            } else {
                vec!["Undo"]
            };
        steps.push(pending.offering(&offered));
        steps
    }

    fn accepts(&self, cx: &Context<'_>) -> bool {
        // A click back on the first point would close the path onto itself, which railing-guard
        // cannot take as a closed loop: the click is refused, and the command asks for the point again.
        let points = current_run(cx.values);
        let n = points.len();
        !(n >= 3 && (points[0][0] - points[n - 1][0]).hypot(points[0][1] - points[n - 1][1]) < 1e-6)
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(ON_OBJECT) {
            return on_object(cx);
        }
        if cx.mode == Some(RE_SIDE) {
            return re_side(cx);
        }
        if cx.mode == Some(FROM_CURVES) {
            let mut used = Vec::new();
            let paths = curve_paths(cx, &mut used)?;
            return railings_of(cx, paths, used);
        }
        // Enter with no path of two points: say why, unless this is only a preview.
        if !cx.previewing && runs_of(cx.values).iter().all(|(path, _)| path.len() < 2) {
            return Err(Message::new("error.railing.two_points"));
        }
        let mut made = Made::default();
        for (path, closed_at) in runs_of(cx.values) {
            let next = match closed_at {
                Some(index) => railings_of(&cx.placed(index), vec![path], Vec::new())?,
                None => railings_of(cx, vec![path], Vec::new())?,
            };
            made.add.extend(next.add);
            made.remove.extend(next.remove);
            made.message = next.message;
        }
        Ok(made)
    }
}

/// The path a railing follows along a picked curve: a line or polyline as it is, any other curve
/// (an arc, a circle, a spline) sampled into points.
fn railing_run(curve: &Curve) -> Option<Vec<Point>> {
    straight_run(curve).or_else(|| curve.sample().ok().filter(|points| points.len() >= 2))
}

/// The steps of a railing on a slab's sides: the slab, then the sides picked, each a point near it,
/// and an Enter that ends them. An Enter straight after the slab takes the whole outline.
fn on_object_steps(cx: &Context<'_>, settings: &[&'static str]) -> Vec<StepDef> {
    let mut steps = vec![StepDef::objects("prompt.railing.slab").hosts().one()];
    if !cx.values.is_empty() {
        steps.extend(side_steps(&cx.values[1..], settings));
    }
    steps
}

/// The steps picking sides: a point for each side so far, and one more while no Enter has ended them.
fn side_steps(values: &[Value], settings: &[&'static str]) -> Vec<StepDef> {
    let mut steps: Vec<StepDef> = values
        .iter()
        .map(|_| StepDef::point("prompt.railing.side").optional())
        .collect();
    if !values.iter().any(|v| *v == Value::Empty) {
        steps.push(
            StepDef::point("prompt.railing.side")
                .optional()
                .offering(settings),
        );
    }
    steps
}

/// The distance from `p` to the segment `a` `b`, in plan.
fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// The side of the rings nearest the point picked, in plan.
fn nearest_side(rings: &[Vec<Point>], pick: Point) -> Option<Side> {
    let mut best: Option<(f64, Side)> = None;
    for (r, ring) in rings.iter().enumerate() {
        let n = ring.len();
        for edge in 0..n {
            let d = distance_to_segment(pick, ring[edge], ring[(edge + 1) % n]);
            if best.is_none_or(|(known, _)| d < known) {
                best = Some((d, (r, edge)));
            }
        }
    }
    best.map(|(_, side)| side)
}

/// The sides picked, as runs: the sides of one ring next to each other make one, in ring order. A
/// ring with every side picked is one run of all its sides, starting at its first.
fn runs_of_sides(rings: &[Vec<Point>], sides: &[Side]) -> Vec<Vec<Side>> {
    let mut out = Vec::new();
    for (r, ring) in rings.iter().enumerate() {
        let n = ring.len();
        let mut edges: Vec<usize> = sides.iter().filter(|s| s.0 == r).map(|s| s.1).collect();
        edges.sort_unstable();
        edges.dedup();
        if edges.is_empty() {
            continue;
        }
        if edges.len() == n {
            out.push((0..n).map(|edge| (r, edge)).collect());
            continue;
        }
        let picked = |edge: usize| edges.binary_search(&edge).is_ok();
        for &start in &edges {
            if picked((start + n - 1) % n) {
                continue;
            }
            let mut run = vec![(r, start)];
            let mut edge = (start + 1) % n;
            while picked(edge) {
                run.push((r, edge));
                edge = (edge + 1) % n;
            }
            out.push(run);
        }
    }
    out
}

/// The railing switch a picked point of a stair means: a spiral's inner or outer side, by its
/// distance from the centre; a straight stair's left or right; a turning stair's inner side (the
/// side of its turn) or outer side. The side is the nearest piece of the stair's path.
fn switch_of(stair: &OpoObject, pick: Point) -> &'static str {
    let path = stair
        .inputs
        .get(stairs::PATH)
        .map_or(&[][..], Vec::as_slice);
    let dist = |a: Point, b: Point| (a[0] - b[0]).hypot(a[1] - b[1]);
    if stair.opo_type == stairs::SPIRAL && path.len() >= 2 {
        let (centre, start) = (path[0], path[1]);
        return if dist(pick, centre) < dist(start, centre) / 2.0 {
            "railing_inner"
        } else {
            "railing_outer"
        };
    }
    let Some(piece) = path.windows(2).min_by(|a, b| {
        distance_to_segment(pick, a[0], a[1]).total_cmp(&distance_to_segment(pick, b[0], b[1]))
    }) else {
        return "railing_left";
    };
    let (dx, dy) = (piece[1][0] - piece[0][0], piece[1][1] - piece[0][1]);
    let left = dx * (pick[1] - piece[0][1]) - dy * (pick[0] - piece[0][0]) > 0.0;
    let turn = stair.values.get("turn").and_then(|v| v.as_str());
    match turn {
        Some(turn) if left == (turn == "left") => "railing_inner",
        Some(_) => "railing_outer",
        None if left => "railing_left",
        None => "railing_right",
    }
}

/// A stair has its own railings, on its sides: the side picked is switched on.
fn on_stair(cx: &Context<'_>, id: u64) -> Result<Made, Message> {
    let Some(stair) = cx.doc.opo_object(id) else {
        return Ok(Made::default());
    };
    if stair.inputs.get(stairs::PATH).is_none_or(|p| p.len() < 2) {
        return Err(Message::new("error.railing.not_slab"));
    }
    let mut values = stair.values.clone();
    let mut picked = false;
    for pick in cx.values.iter().skip(1).filter_map(Value::point) {
        values.insert(switch_of(stair, pick).to_owned(), true.into());
        picked = true;
    }
    if !picked {
        return Err(Message::new("error.railing.stair_side"));
    }
    if cx.previewing {
        return Ok(Made::default());
    }
    let mut updated = stair.clone();
    updated.values = values;
    Ok(Made {
        replace: vec![(id, Shape::Opo(updated))],
        message: Some(Message::new("done.railing.stair")),
        ..Made::default()
    })
}

/// The railings of a slab's sides picked, each a run of them, following the slab.
fn on_object(cx: &Context<'_>) -> Result<Made, Message> {
    let Some(Value::Objects(slabs)) = cx.values.first() else {
        return Ok(Made::default());
    };
    let Some(&slab) = slabs.first() else {
        return Ok(Made::default());
    };
    if cx
        .doc
        .opo_object(slab)
        .is_some_and(|o| stairs::is_stair(&o.opo_type))
    {
        return on_stair(cx, slab);
    }
    let rings = on_slab::rings(cx.doc, slab);
    if rings.is_empty() {
        return if cx.previewing {
            Ok(Made::default())
        } else {
            Err(Message::new("error.railing.not_slab"))
        };
    }
    let picks: Vec<Side> = cx
        .values
        .iter()
        .skip(1)
        .filter_map(Value::point)
        .filter_map(|p| nearest_side(&rings, p))
        .collect();
    // Nothing picked, with an Enter: the whole outline.
    let sides: Vec<Side> = if picks.is_empty() {
        (0..rings[0].len()).map(|edge| (0, edge)).collect()
    } else {
        picks
    };
    let unit = cx.doc.state().unit.millimetres();
    let values = values_of(cx, unit);
    let level = cx.doc.opo_object(slab).and_then(|o| o.level);
    let mut add = Vec::new();
    for sides in runs_of_sides(&rings, &sides) {
        let on = OnSlab {
            slab,
            sides,
            inset: cx.number(INSET),
            base: cx.number(ELEVATION),
            lost: false,
        };
        let path = on_slab::path_of(cx.doc, &on).map_err(|gone| match gone {
            Gone::Slab | Gone::Side => Message::new("error.railing.not_slab"),
            Gone::Collapsed => Message::new("error.offset_collapsed"),
        })?;
        if cx.previewing {
            add.extend(preview(&path, &values, unit)?);
            continue;
        }
        let mut railing = OpoObject::new(RAILING_TYPE).with_input(PATH, path);
        railing.values.clone_from(&values);
        railing.level = level;
        railing.on_slab = Some(on);
        add.push(Shape::Opo(railing));
    }
    Ok(Made {
        add,
        message: (!cx.previewing).then(|| Message::new("done.railing")),
        ..Made::default()
    })
}

/// The values a railing keeps from the options `cx` gives: its settings, and the posts and rails.
fn values_of(cx: &Context<'_>, unit: f64) -> Values {
    let settings = settings(cx);
    // The values the person typed; a default never replaces the railing's own numbers.
    let mut values = Values::new();
    values.extend(settings.values(unit));
    // Load-bearing is kept as the wall keeps it: the value is on the railing, on or off.
    values.insert("load_bearing".into(), cx.toggle(LOAD_BEARING).into());
    // The posts, the middle rail and the top rail are the object's own inputs, typed or left as they start.
    values.insert("with_posts".into(), cx.toggle(POSTS).into());
    values.insert("middle_rail".into(), cx.toggle(MIDDLE_RAIL).into());
    values.insert(
        "top_rail".into(),
        cx.name(TOP_RAIL).to_ascii_lowercase().into(),
    );
    values
}

/// The selected railing that lost its slab's side is put on new sides of its slab: the new railings
/// take its settings, and it is removed.
fn re_side(cx: &Context<'_>) -> Result<Made, Message> {
    let Some(&old) = cx.doc.selection().first() else {
        return Err(Message::new("error.railing.not_on_slab"));
    };
    let Some(on) = cx.doc.opo_object(old).and_then(|o| o.on_slab.clone()) else {
        return Err(Message::new("error.railing.not_on_slab"));
    };
    let rings = on_slab::rings(cx.doc, on.slab);
    if rings.is_empty() {
        return Err(Message::new("error.railing.not_slab"));
    }
    let values = cx.values.iter().filter_map(Value::point);
    let picks: Vec<Side> = values.filter_map(|p| nearest_side(&rings, p)).collect();
    let sides: Vec<Side> = if picks.is_empty() {
        (0..rings[0].len()).map(|edge| (0, edge)).collect()
    } else {
        picks
    };
    let unit = cx.doc.state().unit.millimetres();
    let kept = cx
        .doc
        .opo_object(old)
        .map(|o| o.values.clone())
        .unwrap_or_default();
    let level = cx.doc.opo_object(on.slab).and_then(|o| o.level);
    let mut add = Vec::new();
    for sides in runs_of_sides(&rings, &sides) {
        let on = OnSlab {
            slab: on.slab,
            sides,
            inset: cx.number(INSET),
            base: cx.number(ELEVATION),
            lost: false,
        };
        let path = on_slab::path_of(cx.doc, &on).map_err(|gone| match gone {
            Gone::Slab | Gone::Side => Message::new("error.railing.not_slab"),
            Gone::Collapsed => Message::new("error.offset_collapsed"),
        })?;
        if cx.previewing {
            add.extend(preview(&path, &values_of(cx, unit), unit)?);
            continue;
        }
        let mut railing = OpoObject::new(RAILING_TYPE).with_input(PATH, path);
        railing.values.clone_from(&kept);
        railing.level = level;
        railing.on_slab = Some(on);
        add.push(Shape::Opo(railing));
    }
    Ok(Made {
        add,
        remove: if cx.previewing { Vec::new() } else { vec![old] },
        message: (!cx.previewing).then(|| Message::new("done.railing")),
        ..Made::default()
    })
}

/// options as they stood then.
fn railings_of(cx: &Context<'_>, paths: Vec<Vec<Point>>, used: Vec<u64>) -> Result<Made, Message> {
    if paths.is_empty() {
        // Nothing picked to follow: a preview stays silent, a railing asked for says why.
        return if cx.previewing {
            Ok(Made::default())
        } else {
            Err(Message::new("error.railing.no_curves"))
        };
    }
    let unit = cx.doc.state().unit.millimetres();
    let values = values_of(cx, unit);
    // The railing lies on the path by half its post, to the side the alignment says, and
    // `Offset` moves it further.
    let side = match cx.name(ALIGNMENT).to_ascii_lowercase().as_str() {
        "right" => -0.5,
        "left" => 0.5,
        _ => 0.0,
    };
    let post = post_size_mm(&values) / unit;
    let sideways = side * post + cx.number(OFFSET);
    // Railings are drawn on the current level, `Elevation` above it.
    let level = cx.doc.state().levels.current();
    let height = level.map(|l| l.elevation);
    let mut add = Vec::new();
    for path in paths {
        let mut path =
            offset_run(&path, sideways).ok_or_else(|| Message::new("error.offset_collapsed"))?;
        for p in &mut path {
            p[2] = height.unwrap_or(p[2]) + cx.number(ELEVATION);
        }
        if cx.previewing {
            add.extend(preview(&path, &values, unit)?);
            continue;
        }
        let mut railing = OpoObject::new(RAILING_TYPE).with_input(PATH, path);
        railing.values.clone_from(&values);
        railing.level = level.map(|level| OnLevel {
            id: level.id,
            reaches_above: false,
        });
        add.push(Shape::Opo(railing));
    }
    let remove = if cx.toggle(DELETE_INPUT) && !cx.previewing {
        used
    } else {
        Vec::new()
    };
    Ok(Made {
        add,
        remove,
        message: (!cx.previewing).then(|| Message::new("done.railing")),
        ..Made::default()
    })
}

/// What the preview of a path shows: the real railing, or the path alone when it is not one.
fn preview(path: &[Point], values: &railings::Values, unit: f64) -> Result<Vec<Shape>, Message> {
    let solids = railings::solids(path, values, unit)
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    if solids.is_empty() {
        let line = Curve::polyline(path.to_vec(), false).ok();
        return Ok(line.map(Shape::Curve).into_iter().collect());
    }
    Ok(solids.into_iter().map(Shape::Body).collect())
}

/// The settings the options ask for: only what was typed differs from the type's own.
fn settings(cx: &Context<'_>) -> RailingSettings {
    let typed = |name: &str| cx.typed(name).then(|| cx.number(name));
    RailingSettings {
        infill: Infill::named(&cx.name(INFILL)).unwrap_or_default(),
        height: typed(HEIGHT),
        post_size: typed(POST_SIZE),
        rail_diameter: typed(RAIL_DIAMETER),
        baluster_diameter: typed(BALUSTER_DIAMETER),
        baluster_spacing: typed(BALUSTER_SPACING),
        post_spacing: typed(POST_SPACING),
        rail_lift: typed(RAIL_LIFT),
        rail_stop_start: typed(RAIL_STOP_START),
        rail_stop_end: typed(RAIL_STOP_END),
    }
}

/// The points of the railing being drawn: those since the last Enter.
fn current_run(values: &[Value]) -> Vec<Point> {
    let mut run: Vec<Point> = values
        .iter()
        .rev()
        .take_while(|v| **v != Value::Empty)
        .filter_map(|v| match v {
            Value::Point(p) => Some(*p),
            _ => None,
        })
        .collect();
    run.reverse();
    run
}

/// Each railing's points, split at the Enter that closed it; a railing with fewer than two is left out.
/// Each railing's path, split at the Enter that closed it, with that Enter's index.
fn runs_of(values: &[Value]) -> Vec<(Vec<Point>, Option<usize>)> {
    let mut runs: Vec<(Vec<Point>, Option<usize>)> = vec![(Vec::new(), None)];
    for (index, value) in values.iter().enumerate() {
        match value {
            Value::Empty => {
                if let Some(run) = runs.last_mut() {
                    run.1 = Some(index);
                }
                runs.push((Vec::new(), None));
            }
            Value::Point(p) => {
                if let Some(run) = runs.last_mut() {
                    run.0.push(*p);
                }
            }
            _ => {}
        }
    }
    runs.into_iter()
        .filter(|(path, _)| path.len() >= 2)
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::railings::RAILING_TYPE;
    use curva_document::Document;
    use curva_document::opo::OpoObject;
    use curva_kernel::Curve;

    fn railings(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == RAILING_TYPE)
            .cloned()
            .collect()
    }

    #[test]
    fn points_and_enter_make_a_railing_of_the_types_own() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["railing", "0,0", "3000,0", "3000,2000", "", ""]);
        assert!(!processor.is_running());
        let made = railings(&doc);
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].inputs["path"].len(), 3);
        assert!(made[0].values.is_empty(), "{:?}", made[0].values);
        assert!(made[0].built.is_some());
    }

    #[test]
    fn load_bearing_is_an_option_kept_with_the_railing() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["railing", "LoadBearing", "yes", "0,0", "3000,0", ""],
        );
        assert_eq!(railings(&doc)[0].values["load_bearing"], true);
    }

    #[test]
    fn posts_middle_rail_and_top_rail_are_set_as_the_objects_inputs() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "railing",
                "Posts",
                "no",
                "MiddleRail",
                "yes",
                "TopRail",
                "no",
                "0,0",
                "3000,0",
                "",
            ],
        );
        let railing = &railings(&doc)[0];
        assert_eq!(railing.values["with_posts"], false);
        assert_eq!(railing.values["middle_rail"], true);
        assert_eq!(railing.values["top_rail"], "no");
    }

    #[test]
    fn posts_are_on_with_no_middle_rail_and_an_automatic_top_rail_as_they_start() {
        let mut doc = Document::default();
        run(&mut doc, &["railing", "0,0", "3000,0", ""]);
        let railing = &railings(&doc)[0];
        assert_eq!(railing.values["with_posts"], true);
        assert_eq!(railing.values["middle_rail"], false);
        assert_eq!(railing.values["top_rail"], "auto");
    }

    #[test]
    fn height_and_elevation_are_kept_with_the_railing() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "railing",
                "height",
                "1100",
                "elevation",
                "250",
                "0,0",
                "3000,0",
                "",
            ],
        );
        let made = railings(&doc);
        assert_eq!(made[0].values["height"], 1.1);
        assert_eq!(made[0].inputs["path"][0][2], 250.0);
    }

    #[test]
    fn alignment_and_offset_move_the_railing_off_the_path() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "railing",
                "alignment",
                "left",
                "offset",
                "100",
                "0,0",
                "3000,0",
                "",
            ],
        );
        // Left of a path along x is +y: half the 50 mm post, then the offset.
        let path = &railings(&doc)[0].inputs["path"];
        assert!((path[0][1] - 125.0).abs() < 1e-6, "{path:?}");
        let mut doc = Document::default();
        run(
            &mut doc,
            &["railing", "alignment", "right", "0,0", "3000,0", ""],
        );
        let path = &railings(&doc)[0].inputs["path"];
        assert!((path[0][1] + 25.0).abs() < 1e-6, "{path:?}");
    }

    #[test]
    fn from_curves_makes_a_railing_for_each_curve() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [4000.0, 0.0, 0.0]).unwrap());
        let poly = doc.add(
            Curve::polyline(
                vec![
                    [0.0, 3000.0, 0.0],
                    [2000.0, 3000.0, 0.0],
                    [2000.0, 5000.0, 0.0],
                ],
                false,
            )
            .unwrap(),
        );
        let circle = doc.add(Curve::circle([0.0, -9000.0, 0.0], 1000.0).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "fromcurves");
        processor.submit(&mut doc, "deleteinput");
        doc.select(&[line, poly, circle]);
        processor.submit(&mut doc, "");
        assert_eq!(railings(&doc).len(), 3);
        let left: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        assert!(!left.contains(&circle) && !left.contains(&line) && !left.contains(&poly));
    }

    #[test]
    fn a_railing_is_drawn_on_the_current_level_and_moves_with_it() {
        let mut doc = Document::default();
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        doc.set_current_level(first);
        run(
            &mut doc,
            &["railing", "elevation", "100", "0,0", "3000,0", ""],
        );
        let railing = railings(&doc).remove(0);
        assert_eq!(railing.level.map(|l| l.id), Some(first));
        assert_eq!(railing.inputs["path"][0][2], 3100.0);
        doc.set_level_elevation(first, 3500.0);
        assert_eq!(railings(&doc)[0].inputs["path"][1][2], 3600.0);
    }

    #[test]
    fn the_preview_shows_the_railing_before_it_is_made() {
        let mut doc = Document::default();
        let mut processor = crate::Processor::default();
        for typed in ["railing", "0,0"] {
            processor.submit(&mut doc, typed);
        }
        let shown = processor.preview(&doc, Some([3000.0, 0.0, 0.0]), "");
        assert!(!shown.is_empty());
        assert!(doc.state().objects.is_empty());
    }

    #[test]
    fn a_click_back_on_the_first_point_is_refused_and_the_path_stays_open() {
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &["railing", "0,0", "3000,0", "3000,2000", "0,0", ""],
        );
        let made = railings(&doc);
        assert_eq!(made.len(), 1);
        assert_eq!(
            made[0].inputs["path"].len(),
            3,
            "the closing click is not added"
        );
        assert!(
            processor
                .log()
                .iter()
                .any(|line| line.contains("can't be used here")),
            "the history says why: {:?}",
            processor.log()
        );
    }

    #[test]
    fn an_enter_after_a_railing_starts_the_next_and_an_empty_enter_ends_the_command() {
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &[
                "railing",
                "0,0",
                "3000,0",
                "",
                "0,5000",
                "3000,5000",
                "",
                "",
            ],
        );
        assert!(!processor.is_running());
        assert_eq!(railings(&doc).len(), 2, "one railing for each path");
    }

    #[test]
    fn a_height_typed_after_a_railing_is_not_given_to_it() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "railing",
                "0,0",
                "3000,0",
                "",
                "height",
                "1100",
                "0,2000",
                "3000,2000",
                "",
                "",
            ],
        );
        let railings: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|opo| opo.opo_type == RAILING_TYPE)
            .collect();
        assert_eq!(railings.len(), 2);
        let height = |opo: &OpoObject| opo.values.get("height").and_then(|v| v.as_f64());
        assert!(height(railings[0]).is_some_and(|h| (h - 1.1).abs() > 1e-9));
        assert!(height(railings[1]).is_some_and(|h| (h - 1.1).abs() < 1e-9));
    }

    const RECT: [[f64; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [4000.0, 0.0, 0.0],
        [4000.0, 3000.0, 0.0],
        [0.0, 3000.0, 0.0],
    ];

    fn slab_on(doc: &mut Document, ring: &[[f64; 3]]) -> u64 {
        doc.add_opo(
            OpoObject::new(curva_architecture::slabs::SLAB_TYPE)
                .with_input(curva_document::opo::BOUNDARY, ring.to_vec()),
        )
    }

    fn length_of(path: &[[f64; 3]]) -> f64 {
        path.windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum()
    }

    #[test]
    fn a_railing_on_three_sides_of_a_slab_stands_inside_them_by_the_inset() {
        let mut doc = Document::default();
        let slab = slab_on(&mut doc, &RECT);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "onobject");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "2000,0");
        processor.submit(&mut doc, "4000,1500");
        processor.submit(&mut doc, "2000,3000");
        processor.submit(&mut doc, "");
        let made = railings(&doc);
        assert_eq!(made.len(), 1, "one run of three adjacent sides");
        let path = &made[0].inputs["path"];
        assert_eq!(path.len(), 4, "{path:?}");
        assert!(
            (path[0][0]).abs() < 1e-6 && (path[0][1] - 50.0).abs() < 1e-6,
            "{path:?}"
        );
        // The free ends stand on the slab's left edge, 50 mm in from the bottom and top sides; each
        // corner is a mitre 50 mm in from both of its sides.
        let expect = [[0.0, 50.0], [3950.0, 50.0], [3950.0, 2950.0], [0.0, 2950.0]];
        for (p, e) in path.iter().zip(expect) {
            assert!(
                (p[0] - e[0]).abs() < 1e-6 && (p[1] - e[1]).abs() < 1e-6,
                "{path:?}"
            );
        }
        // Sides 4 + 3 + 4 m, each corner shortening both of its sides by 50 mm: 10.8 m.
        assert!(
            (length_of(path) - 10_800.0).abs() < 1e-6,
            "{}",
            length_of(path)
        );
        assert_eq!(made[0].on_slab.as_ref().map(|o| o.slab), Some(slab));
    }

    #[test]
    fn the_whole_outline_with_an_enter_is_a_closed_railing_inside_the_slab() {
        let mut doc = Document::default();
        let slab = slab_on(&mut doc, &RECT);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "onobject");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "");
        let made = railings(&doc);
        assert_eq!(made.len(), 1);
        let path = &made[0].inputs["path"];
        assert_eq!(path.len(), 5, "{path:?}");
        assert_eq!(path[0], path[4], "closed");
        assert!(
            (length_of(path) - 13_600.0).abs() < 1e-6,
            "{}",
            length_of(path)
        );
    }

    #[test]
    fn moving_the_slab_moves_its_railing_with_it() {
        let mut doc = Document::default();
        let slab = slab_on(&mut doc, &RECT);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "onobject");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "2000,0");
        processor.submit(&mut doc, "4000,1500");
        processor.submit(&mut doc, "2000,3000");
        processor.submit(&mut doc, "");
        let wider = [
            [0.0, 0.0, 0.0],
            [5000.0, 0.0, 0.0],
            [5000.0, 3000.0, 0.0],
            [0.0, 3000.0, 0.0],
        ];
        doc.edit_opo(slab, |o| {
            o.inputs
                .insert(curva_document::opo::BOUNDARY.to_owned(), wider.to_vec());
        });
        let path = railings(&doc)[0].inputs["path"].clone();
        // Sides 5 + 3 + 5 m with the same corners: 12.8 m, the free ends on the left edge.
        assert!(
            (length_of(&path) - 12_800.0).abs() < 1e-6,
            "{}",
            length_of(&path)
        );
        assert!(
            (path[1][0] - 4950.0).abs() < 1e-6 && path[3][0].abs() < 1e-6,
            "{path:?}"
        );
        assert!(!railings(&doc)[0].on_slab.as_ref().is_some_and(|o| o.lost));
    }

    #[test]
    fn a_side_that_goes_keeps_the_last_path_and_is_marked_lost() {
        let mut doc = Document::default();
        let slab = slab_on(&mut doc, &RECT);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "onobject");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "0,1500");
        processor.submit(&mut doc, "");
        let before = railings(&doc)[0].inputs["path"].clone();
        let triangle = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [2000.0, 3000.0, 0.0]];
        doc.edit_opo(slab, |o| {
            o.inputs
                .insert(curva_document::opo::BOUNDARY.to_owned(), triangle.to_vec());
        });
        let now = railings(&doc);
        assert_eq!(now[0].inputs["path"], before, "the last path stays");
        assert!(now[0].on_slab.as_ref().is_some_and(|o| o.lost));
    }

    #[test]
    fn a_slab_that_goes_leaves_its_railing_free_and_undo_brings_it_back() {
        let mut doc = Document::default();
        let slab = slab_on(&mut doc, &RECT);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "onobject");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "");
        let path = railings(&doc)[0].inputs["path"].clone();
        doc.remove(&[slab]);
        let free = railings(&doc);
        assert_eq!(free.len(), 1, "the railing stays where it is");
        assert!(free[0].on_slab.is_none());
        assert_eq!(free[0].inputs["path"], path);
        assert!(doc.undo());
        let back = railings(&doc);
        assert_eq!(back[0].on_slab.as_ref().map(|o| o.slab), Some(slab));
    }

    #[test]
    fn a_lost_railing_is_put_on_new_sides_by_reside_and_the_old_one_goes() {
        let mut doc = Document::default();
        let slab = slab_on(&mut doc, &RECT);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "onobject");
        doc.select(&[slab]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "0,1500");
        processor.submit(&mut doc, "");
        let triangle = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [2000.0, 3000.0, 0.0]];
        doc.edit_opo(slab, |o| {
            o.inputs
                .insert(curva_document::opo::BOUNDARY.to_owned(), triangle.to_vec());
        });
        let lost = railings(&doc);
        assert!(lost[0].on_slab.as_ref().is_some_and(|s| s.lost));
        let old = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == RAILING_TYPE)
            })
            .expect("the railing");
        doc.select(&[old]);
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "reside");
        processor.submit(&mut doc, "2000,0");
        processor.submit(&mut doc, "");
        let now = railings(&doc);
        assert_eq!(now.len(), 1, "the old railing is replaced");
        assert!(
            now[0]
                .on_slab
                .as_ref()
                .is_some_and(|s| !s.lost && s.slab == slab)
        );
    }

    #[test]
    fn a_picked_stair_side_switches_its_railing_on() {
        let mut doc = Document::default();
        run(&mut doc, &["stair", "0,0", "4000,0", ""]);
        let stair = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| curva_architecture::stairs::is_stair(&o.opo_type))
            })
            .expect("a stair");
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "railing");
        processor.submit(&mut doc, "onobject");
        doc.select(&[stair]);
        processor.submit(&mut doc, "");
        // Left of a stair running along +x is +y.
        processor.submit(&mut doc, "2000,800");
        processor.submit(&mut doc, "");
        let switched = doc.opo_object(stair).expect("the stair");
        assert_eq!(switched.values["railing_left"], true);
    }

    #[test]
    fn a_stair_side_is_its_left_or_right_railing_when_straight_and_inner_or_outer_when_it_turns() {
        let path =
            |a: Point, b: Point| OpoObject::new(stairs::STRAIGHT).with_input(PATH, vec![a, b]);
        let straight = path([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        assert_eq!(switch_of(&straight, [2000.0, 800.0, 0.0]), "railing_left");
        assert_eq!(switch_of(&straight, [2000.0, -800.0, 0.0]), "railing_right");
        let mut turning = path([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        turning.opo_type = stairs::L_SHAPED.to_owned();
        turning.values.insert("turn".to_owned(), "left".into());
        assert_eq!(switch_of(&turning, [2000.0, 800.0, 0.0]), "railing_inner");
        assert_eq!(switch_of(&turning, [2000.0, -800.0, 0.0]), "railing_outer");
        let spiral = OpoObject::new(stairs::SPIRAL)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
        assert_eq!(switch_of(&spiral, [500.0, 0.0, 0.0]), "railing_inner");
        assert_eq!(switch_of(&spiral, [1800.0, 0.0, 0.0]), "railing_outer");
    }
}
