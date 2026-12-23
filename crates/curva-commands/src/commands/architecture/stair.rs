//! `Stair` (spec `docs/specs/stairs.md`): click where the first riser is and where the stair
//! goes; each point after that bends it, with a landing at the corner or, in the `Balanced` style,
//! winders. The preview is the real stair, without its railings. Options: `Height` (the rise), `Tread` (0 shares the
//! drawn run between the treads), `Width`, `Elevation` (the bottom above the level), `Alignment`
//! (which part of the stair the drawn line is) and `Style`.
//!
//! The stair keeps its centre line, so Alignment only decides where the line is drawn.

use super::wall::offset_run;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, point_run, run_points};
use curva_architecture::stairs::{
    self, CURVED, L_SHAPED, PATH, SPIRAL, STRAIGHT, Size, Style, WALKLINE,
};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::OpoObject;
use curva_kernel::{Curve, Point};

const HEIGHT: &str = "Height";
const TREAD: &str = "Tread";
const WIDTH: &str = "Width";
const ELEVATION: &str = "Elevation";
const ALIGNMENT: &str = "Alignment";
const STYLE: &str = "Style";
const STEPS: &str = "Steps";
const NUMBERS: &str = "Numbers";
const FIRST_NUMBER: &str = "FirstNumber";
const SPIRAL_MODE: &str = "Spiral";
const CURVED_MODE: &str = "Curved";
const FROM_CURVE_MODE: &str = "FromCurve";
const U_MODE: &str = "UShaped";
const OUTER: &str = "Diameter";
const TURN: &str = "Turn";
/// The number of steps a stair starts with, whatever its height, as tried in VisualARQ 3.2: only
/// the riser changes.
const STEP_COUNT: u32 = 15;

/// The rise a stair starts with when no level is above the current one, in millimetres.
const STOREY: f64 = 3000.0;
/// The width a stair starts with, in millimetres.
const STAIR_WIDTH: f64 = 1000.0;
/// The range of twice the riser plus the tread that makes a comfortable step, in millimetres:
/// VisualARQ's default stair rule.
pub const STEP_RULE: (f64, f64) = (540.0, 700.0);
/// How far a turn may be from a right angle, in degrees, to be made as OPO's L-shaped stair.
const RIGHT_ANGLE: f64 = 1.0;

/// The names the `Alignment` option offers.
const ALIGNMENTS: [&str; 3] = ["Center", "Right", "Left"];
/// The names the `Style` option offers.
const STYLES: [&str; 2] = ["Default", "Balanced"];
/// The turns a spiral stair offers.
const TURNS: [&str; 2] = ["Left", "Right"];

/// The recipe.
#[derive(Default)]
pub struct Stair;

impl Recipe for Stair {
    const NAME: &'static str = "stair";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(HEIGHT, STOREY, false),
        OptionDef::whole(STEPS, STEP_COUNT, 2, 200),
        OptionDef::distance(TREAD, 0.0, true),
        OptionDef::distance(WIDTH, STAIR_WIDTH, false),
        OptionDef::signed_distance(ELEVATION, 0.0),
        OptionDef::name(ALIGNMENT, "Center"),
        OptionDef::name(STYLE, "Default"),
        OptionDef::toggle(NUMBERS, false),
        OptionDef::whole(FIRST_NUMBER, 1, 0, 999),
        OptionDef::mode(SPIRAL_MODE),
        OptionDef::mode(CURVED_MODE),
        OptionDef::mode(FROM_CURVE_MODE),
        OptionDef::mode(U_MODE),
        OptionDef::distance(OUTER, 0.0, true),
        OptionDef::name(TURN, "Left"),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let names: &[&str] = match option {
            ALIGNMENT => &ALIGNMENTS,
            TURN => &TURNS,
            STYLE => &STYLES,
            _ => return None,
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(U_MODE) {
            let mut steps = point_run(
                cx,
                "prompt.stair.ushaped.start",
                "prompt.stair.ushaped.next",
                2,
            );
            if let Some(last) = steps.last_mut() {
                *last = last.clone().offering(&[HEIGHT, WIDTH, ELEVATION, TURN]);
            }
            return steps;
        }
        if cx.mode == Some(FROM_CURVE_MODE) {
            return vec![StepDef::objects("prompt.stair.fromcurve.curve").curves()];
        }
        if cx.mode == Some(CURVED_MODE) {
            let mut steps = point_run(
                cx,
                "prompt.stair.curved.start",
                "prompt.stair.curved.next",
                3,
            );
            if let Some(last) = steps.last_mut() {
                *last = last.clone().offering(&[HEIGHT, WIDTH, ELEVATION]);
            }
            return steps;
        }
        if cx.mode == Some(SPIRAL_MODE) {
            let mut steps = point_run(
                cx,
                "prompt.stair.spiral.centre",
                "prompt.stair.spiral.edge",
                2,
            );
            if let Some(last) = steps.last_mut() {
                *last = last.clone().offering(&[OUTER, TURN]);
            }
            return steps;
        }
        let mut steps = point_run(cx, "prompt.stair.start", "prompt.stair.next", 2);
        let offered: &[&'static str] = if run_points(cx).is_empty() {
            &[
                HEIGHT,
                STEPS,
                TREAD,
                WIDTH,
                ELEVATION,
                ALIGNMENT,
                STYLE,
                NUMBERS,
                FIRST_NUMBER,
            ]
        } else {
            &[
                HEIGHT,
                STEPS,
                TREAD,
                WIDTH,
                ELEVATION,
                ALIGNMENT,
                STYLE,
                NUMBERS,
                FIRST_NUMBER,
                "Undo",
            ]
        };
        if let Some(last) = steps.last_mut() {
            *last = last.clone().offering(offered);
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.mode == Some(SPIRAL_MODE) {
            return spiral(cx);
        }
        if cx.mode == Some(U_MODE) {
            return ushaped(cx);
        }
        if cx.mode == Some(FROM_CURVE_MODE) {
            return from_curve(cx);
        }
        if cx.mode == Some(CURVED_MODE) {
            return curved(cx);
        }
        let points = run_points(cx);
        if points.len() < 2
            || (points[0][0] - points[1][0]).hypot(points[0][1] - points[1][1]) < 1e-9
        {
            // Too few points for a stair: the preview shows the line drawn so far.
            let side = Curve::polyline(points, false)
                .ok()
                .filter(|_| cx.previewing);
            return Ok(Made {
                add: side.map(Shape::Curve).into_iter().collect(),
                ..Made::default()
            });
        }
        let unit = cx.doc.state().unit.millimetres();
        let level = cx.doc.state().levels.current();
        let set = settings(cx, unit);
        let stair = shaped(&points, &set, level.map_or(0.0, |l| l.elevation), unit)
            .ok_or_else(|| Message::new("error.stair.points"))?;
        // The Balanced style's winders on a walkline stair need OPO's winder soffits, which have
        // no exact geometry yet (opo-format/opo-rs#205).
        if matches!(set.style, Style::Balanced) && stair.opo_type == WALKLINE {
            return Err(Message::new("error.stair.balanced_walkline"));
        }
        // The preview is built on every mouse move, so it leaves the railings out; the stair made
        // keeps them.
        let values = if cx.previewing {
            stairs::without_railings(&stair.values)
        } else {
            stair.values.clone()
        };
        let built = stairs::solids(&stair.opo_type, &stair.inputs[PATH], &values, unit)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        if cx.previewing {
            return Ok(Made {
                add: built.into_iter().map(Shape::Body).collect(),
                ..Made::default()
            });
        }
        let mut stair = stair;
        stair.level = level.map(|level| OnLevel {
            id: level.id,
            reaches_above: false,
        });
        let message = match step_rule(&stair, unit) {
            Some((rule, true)) => Message::with("done.stair.rule", vec![format!("{rule:.0}")]),
            _ => Message::new("done.stair"),
        };
        Ok(Made {
            add: vec![Shape::Opo(stair)],
            message: Some(message),
            ..Made::default()
        })
    }
}

/// What the options ask for, in the model's unit unless it says millimetres.
struct Settings {
    rise: f64,
    going: Option<f64>,
    width: f64,
    elevation: f64,
    /// How far the stair's centre line is to the left of the drawn line, in the model's unit.
    shift: f64,
    style: Style,
    /// The number of steps, from the risers: the riser is the rise over it. At least two.
    steps: f64,
    /// Whether the plan numbers the treads, and the number of the first.
    numbers: bool,
    first_number: f64,
}

fn settings(cx: &Context<'_>, unit: f64) -> Settings {
    // Without a Height typed, a stair climbs to the level above the current one.
    let above = cx.doc.state().levels.current().and_then(|current| {
        let next = cx.doc.state().levels.above(current.id)?;
        Some(next.elevation - current.elevation)
    });
    let rise = match above {
        Some(rise) if !cx.typed(HEIGHT) && rise > 0.0 => rise,
        _ => cx.number(HEIGHT),
    };
    let width = cx.number(WIDTH);
    let shift = match cx.name(ALIGNMENT).to_ascii_lowercase().as_str() {
        // The drawn line on the right edge puts the centre to its left.
        "right" => width / 2.0,
        "left" => -width / 2.0,
        _ => 0.0,
    };
    let tread = cx.number(TREAD);
    Settings {
        rise: rise * unit,
        going: (tread > 0.0).then_some(tread * unit),
        width: width * unit,
        elevation: cx.number(ELEVATION),
        shift,
        style: if cx.name(STYLE).eq_ignore_ascii_case("balanced") {
            Style::Balanced
        } else {
            Style::Default
        },
        steps: cx.number(STEPS).round().max(2.0),
        numbers: cx.toggle(NUMBERS),
        first_number: cx.number(FIRST_NUMBER).round().max(0.0),
    }
}

/// The stair object for the points drawn: straight for two, L-shaped for a right-angled turn, and
/// along its walkline for any other bend. `floor` is the height of the level, in the model's unit.
/// `None` when the alignment folds the line over itself.
fn shaped(points: &[Point], set: &Settings, floor: f64, unit: f64) -> Option<OpoObject> {
    let mut path = offset_run(points, set.shift)?;
    path.iter_mut().for_each(|p| p[2] = floor);
    let turn = turn(&path);
    let opo_type = match (path.len(), turn) {
        (2, _) => STRAIGHT,
        (3, Some((degrees, _))) if (degrees.abs() - 90.0).abs() < RIGHT_ANGLE => L_SHAPED,
        _ => WALKLINE,
    };
    let size = Size {
        rise: set.rise,
        width: set.width,
        // A typed Tread sets the going; otherwise the stair's run is the drawn one.
        going: set.going.or_else(|| drawn_going(&path, set, unit)),
    };
    let mut object = OpoObject::new(opo_type).with_input(PATH, path);
    object.values = stairs::values(size, set.style, turn.map(|(_, left)| left));
    if set.numbers {
        stairs::set_plan_numbers(&mut object.values, set.first_number);
    }
    // The riser is the rise over the chosen number of steps. The limit is one hair above it, so
    // OPO's own rounding gives that number and not one more.
    object.values.insert(
        "max_riser".to_owned(),
        (set.rise / set.steps / 1000.0 * (1.0 + 1e-9)).into(),
    );
    if set.elevation.abs() > 1e-9 {
        object.values.insert(
            "base_offset".to_owned(),
            (set.elevation * unit / 1000.0).into(),
        );
    }
    Some(object)
}

/// The going that makes a straight stair's run the drawn length: the treads share it. A stair
/// that bends takes its walkline's, and an L-shaped one OPO's own.
fn drawn_going(path: &[Point], set: &Settings, unit: f64) -> Option<f64> {
    if path.len() != 2 {
        return None;
    }
    let length = (path[1][0] - path[0][0]).hypot(path[1][1] - path[0][1]) * unit;
    let risers = set.steps;
    // The top floor is the last tread, so there is one tread fewer than risers.
    Some(length / (risers - 1.0))
}

/// The first turn of the path: its angle in degrees (positive to the left) and whether it is to
/// the left. `None` for a straight run.
fn turn(path: &[Point]) -> Option<(f64, bool)> {
    let [a, b, c] = [path.first()?, path.get(1)?, path.get(2)?];
    let first = (b[1] - a[1]).atan2(b[0] - a[0]);
    let second = (c[1] - b[1]).atan2(c[0] - b[0]);
    let mut degrees = (second - first).to_degrees();
    while degrees > 180.0 {
        degrees -= 360.0;
    }
    while degrees < -180.0 {
        degrees += 360.0;
    }
    Some((degrees, degrees > 0.0))
}

/// The stair's 2R+T in millimetres, and whether it is outside [`STEP_RULE`].
#[must_use]
pub fn step_rule(stair: &OpoObject, unit: f64) -> Option<(f64, bool)> {
    let path = stair.inputs.get(PATH)?;
    let metres = stairs::value(&stair.opo_type, path, &stair.values, unit, "step_rule").ok()?;
    let mm = metres.as_f64()? * 1000.0;
    Some((mm, mm < STEP_RULE.0 - 0.5 || mm > STEP_RULE.1 + 0.5))
}

#[cfg(test)]
#[path = "stair_tests.rs"]
mod tests;

/// A spiral stair from its centre and its edge pick: the edge gives the start direction and, with
/// the typed diameter, the outer radius. Its turn is `Left` for counter-clockwise. It is not drawn
/// in the preview, whose solids wait for the engine.
fn spiral(cx: &Context<'_>) -> Result<Made, Message> {
    let points = run_points(cx);
    if points.len() < 2 || (points[0][0] - points[1][0]).hypot(points[0][1] - points[1][1]) < 1e-9 {
        return Ok(Made::default());
    }
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let floor = level.map_or(0.0, |l| l.elevation);
    let set = settings(cx, unit);
    let typed = cx.typed(OUTER).then(|| cx.number(OUTER) * unit);
    let outer = stairs::spiral_diameter(points[0], points[1], typed, unit);
    let counter_clockwise = cx.name(TURN).eq_ignore_ascii_case("left");
    let path: Vec<[f64; 3]> = points.iter().map(|p| [p[0], p[1], floor]).collect();
    if cx.previewing {
        let centre = [points[0][0], points[0][1], floor];
        let radius = outer / 2.0 / unit;
        let mut add: Vec<Shape> = Vec::new();
        if let Ok(circle) = Curve::circle(centre, radius) {
            add.push(Shape::Curve(circle));
        }
        if let Ok(line) = Curve::line(centre, [points[1][0], points[1][1], floor]) {
            add.push(Shape::Curve(line));
        }
        return Ok(Made {
            add,
            ..Made::default()
        });
    }
    let mut stair = OpoObject::new(SPIRAL).with_input(PATH, path);
    stair.values = stairs::spiral_values(set.rise, outer, None, counter_clockwise);
    if set.elevation.abs() > 1e-9 {
        stair.values.insert(
            "base_offset".to_owned(),
            (set.elevation * unit / 1000.0).into(),
        );
    }
    stair.level = level.map(|level| OnLevel {
        id: level.id,
        reaches_above: false,
    });
    Ok(Made {
        add: vec![Shape::Opo(stair)],
        message: Some(Message::new("done.stair")),
        ..Made::default()
    })
}

/// A curved stair along the three picks: its start, a point on the walkline and its end, which
/// make one piece. The walkline is stored as points, as [`stairs::pieces_to_points`] writes them,
/// and its arc is built from them when the engine opens it. Not drawn in the preview.
fn curved(cx: &Context<'_>) -> Result<Made, Message> {
    let points = run_points(cx);
    if points.len() < 3 {
        return Ok(Made::default());
    }
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let floor = level.map_or(0.0, |l| l.elevation);
    let set = settings(cx, unit);
    let plane = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    if cx.previewing {
        let on_floor = points
            .iter()
            .map(|p| [p[0], p[1], floor])
            .collect::<Vec<_>>();
        let arc = crate::commands::nurbs::curves::arc::three_point(
            on_floor[0],
            on_floor[1],
            on_floor[2],
            plane,
        )
        .and_then(|(centre, from, to)| Curve::arc(centre, from, to, plane[0], plane[1]).ok());
        return Ok(Made {
            add: arc.map(Shape::Curve).into_iter().collect(),
            ..Made::default()
        });
    }
    let piece = [points[0], points[1], points[2]].map(|p| [p[0], p[1], floor]);
    let path =
        stairs::pieces_to_points(&[piece]).ok_or_else(|| Message::new("error.stair.points"))?;
    let size = Size {
        rise: set.rise,
        width: set.width,
        going: None,
    };
    let mut stair = OpoObject::new(CURVED).with_input(PATH, path);
    stair.values = stairs::values(size, set.style, None);
    stair.level = level.map(|level| OnLevel {
        id: level.id,
        reaches_above: false,
    });
    Ok(Made {
        add: vec![Shape::Opo(stair)],
        message: Some(Message::new("done.stair")),
        ..Made::default()
    })
}

/// A curved stair along the picked curve: its lines and arcs, stored as its walkline's points. A
/// curve that is not lines and arcs is refused in plain words.
fn from_curve(cx: &Context<'_>) -> Result<Made, Message> {
    let Some(&id) = objects(cx, 0).first() else {
        return Ok(Made::default());
    };
    let curve = cx
        .doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| o.shape.curve())
        .ok_or_else(|| Message::new("error.stair.not_a_curve"))?;
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let floor = level.map_or(0.0, |l| l.elevation);
    let set = settings(cx, unit);
    if cx.previewing {
        return Ok(Made::default());
    }
    let pieces: Vec<stairs::Piece> = stairs::curve_pieces(curve)
        .map_err(|why| Message::with("error.stair.curve", vec![why.to_owned()]))?
        .into_iter()
        .map(|piece| piece.map(|p| [p[0], p[1], floor]))
        .collect();
    let path =
        stairs::pieces_to_points(&pieces).ok_or_else(|| Message::new("error.stair.points"))?;
    let size = Size {
        rise: set.rise,
        width: set.width,
        going: None,
    };
    let mut stair = OpoObject::new(CURVED).with_input(PATH, path);
    stair.values = stairs::values(size, set.style, None);
    stair.level = level.map(|level| OnLevel {
        id: level.id,
        reaches_above: false,
    });
    Ok(Made {
        add: vec![Shape::Opo(stair)],
        message: Some(Message::new("done.stair")),
        ..Made::default()
    })
}

/// A U-shaped stair along the two picks: two flights and a landing turned round, to the side the
/// Turn option names. Not drawn in the preview, since its solids wait for the engine.
fn ushaped(cx: &Context<'_>) -> Result<Made, Message> {
    let points = run_points(cx);
    if points.len() < 2 || (points[0][0] - points[1][0]).hypot(points[0][1] - points[1][1]) < 1e-9 {
        return Ok(Made::default());
    }
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let floor = level.map_or(0.0, |l| l.elevation);
    let set = settings(cx, unit);
    if cx.previewing {
        return Ok(Made::default());
    }
    let path: Vec<[f64; 3]> = points.iter().map(|p| [p[0], p[1], floor]).collect();
    let size = Size {
        rise: set.rise,
        width: set.width,
        going: None,
    };
    let left = cx.name(TURN).eq_ignore_ascii_case("left");
    let mut stair = OpoObject::new(U_SHAPED).with_input(PATH, path);
    stair.values = stairs::values(size, set.style, Some(left));
    stair.level = level.map(|level| OnLevel {
        id: level.id,
        reaches_above: false,
    });
    Ok(Made {
        add: vec![Shape::Opo(stair)],
        message: Some(Message::new("done.stair")),
        ..Made::default()
    })
}
