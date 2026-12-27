//! `Stair` (spec `docs/specs/stairs.md`): click where the first riser is and where the stair
//! goes; each point after that bends it, with a landing at the corner or, in the `Balanced` style,
//! winders. The preview is the real stair, without its railings. Options: `Height` (the rise), `Tread` (0 shares the
//! drawn run between the treads), `Width`, `Elevation` (the bottom above the level), `Alignment`
//! (which part of the stair the drawn line is) and `Style`.
//!
//! The stair keeps its centre line, so Alignment only decides where the line is drawn.

use super::wall::offset_run;
use crate::Message;
use crate::recipe::{
    Context, Made, OptionDef, Recipe, RunOptions, StepDef, Value, point_run, run_points,
};
use curva_architecture::convert::MM;
use curva_architecture::stairs::{self, PATH, STRAIGHT, Size, Style, WALKLINE};
use curva_document::levels::OnLevel;
use curva_document::opo::OpoObject;
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

const HEIGHT: &str = "Height";
const TREAD: &str = "Tread";
const WIDTH: &str = "Width";
const ELEVATION: &str = "BaseOffset";
const ALIGNMENT: &str = "Alignment";
const STYLE: &str = "Style";
const STEPS: &str = "Steps";
const NUMBERS: &str = "Numbers";
const FIRST_NUMBER: &str = "FirstNumber";
/// The mode that makes a spiral stair from its centre and an edge pick.
const SPIRAL_MODE: &str = "Spiral";
/// The whole diameter of a spiral stair, typed; otherwise twice the edge pick's distance.
const OUTER: &str = "Outer";
/// Which way a spiral turns: `Left` is counter-clockwise, as OPO's own.
const TURN: &str = "Turn";
/// The turns a spiral stair offers.
const TURNS: [&str; 2] = ["Left", "Right"];
/// The landing of a straight stair: after this many risers; under 2 means no landing.
const LANDING_AFTER: &str = "LandingAfter";
/// The depth of the slab at the top floor and under the lower floor, for a stair of structure waist.
const TOP_SLAB: &str = "TopSlab";
const BOTTOM_SLAB: &str = "BottomSlab";
/// Whether the stair is linked to the current level: an unlinked stair has no level, and its `Elevation` is above the floor.
const LINK: &str = "Link";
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
/// The keys of a stair's comfort rule in its own values: the switch (on by default), and the lowest and highest
/// sum of twice the riser plus the going, in millimetres. A stair keeps them with its other settings.
const COMFORT_ON: &str = "comfort_on";
const COMFORT_MIN: &str = "comfort_min_mm";
const COMFORT_MAX: &str = "comfort_max_mm";

/// The range a stair's 2R+T is checked against, in millimetres, or `None` when its comfort rule is switched off.
/// On by default, at [`STEP_RULE`]; a typed lowest or highest replaces that end.
pub fn comfort_range(values: &stairs::Values) -> Option<(f64, f64)> {
    if values.get(COMFORT_ON).and_then(|v| v.as_bool()) == Some(false) {
        return None;
    }
    let min = values.get(COMFORT_MIN).and_then(|v| v.as_f64()).unwrap_or(STEP_RULE.0);
    let max = values.get(COMFORT_MAX).and_then(|v| v.as_f64()).unwrap_or(STEP_RULE.1);
    Some((min, max))
}

/// The level a stair is on: the current one when it is linked, none when it is not.
fn linked<T>(level: Option<T>, link: bool) -> Option<T> {
    if link { level } else { None }
}

/// The names the `Alignment` option offers.
const ALIGNMENTS: [&str; 3] = ["Center", "Right", "Left"];
/// The names the `Style` option offers.
const STYLES: [&str; 2] = ["Default", "Balanced"];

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
        OptionDef::whole(LANDING_AFTER, 0, 0, 40),
        OptionDef::mode(SPIRAL_MODE),
        OptionDef::distance(OUTER, 0.0, true),
        OptionDef::name(TURN, "Left"),
        OptionDef::distance(TOP_SLAB, 0.0, true),
        OptionDef::distance(BOTTOM_SLAB, 0.0, true),
        OptionDef::toggle(LINK, true),
        OptionDef::undo(),
    ];

    /// The steps a stair starts with: the fewest its risers need under the limit, for the rise as
    /// the options give it (typed, else to the level above, else a storey), so the prompt shows it
    /// as the height is typed.
    fn default_number(
        doc: &Document,
        _values: &[Value],
        options: &RunOptions<'_>,
        option: &str,
    ) -> Option<f64> {
        if option != STEPS {
            return None;
        }
        let unit = doc.state().unit.millimetres();
        let rise = options.number(HEIGHT).unwrap_or_else(|| {
            let levels = &doc.state().levels;
            levels
                .current()
                .and_then(|current| {
                    let next = levels.above(current.id)?;
                    let rise = next.elevation - current.elevation;
                    (rise > 0.0).then_some(rise)
                })
                .unwrap_or(STOREY)
        });
        Some((rise * unit / stairs::MAX_RISER).ceil().max(2.0))
    }

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        // Balanced corners are not made on a walkline stair, so once the path is one only the
        // Default style is offered.
        let path = run_points(cx);
        let walkline = path.len() >= 3 && stairs::kind_for(&path) == WALKLINE;
        let names: &[&str] = match option {
            ALIGNMENT => &ALIGNMENTS,
            STYLE if walkline => &["Default"],
            STYLE => &STYLES,
            TURN => &TURNS,
            _ => return None,
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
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
                WIDTH,
                HEIGHT,
                STEPS,
                TREAD,
                ALIGNMENT,
                ELEVATION,
                LINK,
                TOP_SLAB,
                BOTTOM_SLAB,
                STYLE,
                NUMBERS,
                FIRST_NUMBER,
                LANDING_AFTER,
            ]
        } else {
            &[
                WIDTH,
                HEIGHT,
                STEPS,
                TREAD,
                ALIGNMENT,
                ELEVATION,
                LINK,
                TOP_SLAB,
                BOTTOM_SLAB,
                STYLE,
                NUMBERS,
                FIRST_NUMBER,
                LANDING_AFTER,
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
        let points = run_points(cx);
        if points.len() < 2
            || (points[0][0] - points[1][0]).hypot(points[0][1] - points[1][1]) < 1e-9
        {
            // Too few points for a stair: a preview shows the line drawn so far; a stair that is
            // asked for and cannot be made says why.
            if !cx.previewing {
                return Err(Message::new("error.stair.two_points"));
            }
            let side = Curve::polyline(points, false)
                .ok()
                .filter(|_| cx.previewing);
            return Ok(Made {
                add: side.map(Shape::Curve).into_iter().collect(),
                ..Made::default()
            });
        }
        let unit = cx.doc.state().unit.millimetres();
        let level = linked(cx.doc.state().levels.current(), cx.toggle(LINK));
        let set = settings(cx, unit);
        if let Some(refusal) = riser_refusal(&set) {
            return Err(refusal);
        }
        let mut set = set;
        let mut notes: Vec<Message> = fit_landing(points.len() == 2, &mut set)
            .into_iter()
            .collect();
        let elevation = level.map_or(0.0, |l| l.elevation);
        let mut stair = shaped(&points, &set, elevation, unit)
            .ok_or_else(|| Message::new("error.stair.points"))?;
        // The Balanced style's winders on a walkline stair need OPO's winder soffits, which have
        // no exact geometry yet (opo-format/opo-rs#205): such a stair is made in the Default style.
        if matches!(set.style, Style::Balanced) && stair.opo_type == WALKLINE {
            set.style = Style::Default;
            stair = shaped(&points, &set, elevation, unit)
                .ok_or_else(|| Message::new("error.stair.points"))?;
            notes.push(Message::new("done.stair.balanced_default"));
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
            Some((rule, true)) => {
                let (min, max) = comfort_range(&stair.values).unwrap_or(STEP_RULE);
                Message::with(
                    "done.stair.rule",
                    vec![format!("{rule:.0}"), format!("{min:.0}"), format!("{max:.0}")],
                )
            }
            _ => Message::new("done.stair"),
        };
        // A note about what was changed to make the stair says so in place of the usual line.
        let message = notes.into_iter().next().unwrap_or(message);
        Ok(Made {
            add: vec![Shape::Opo(stair)],
            message: Some(message),
            ..Made::default()
        })
    }
}

/// A spiral stair from its centre and an edge pick: the edge gives the start direction and the
/// radius, unless a diameter is typed. The turn is `Left` for counter-clockwise, as OPO's own. The
/// preview is the stair itself, made by the engine.
fn spiral(cx: &Context<'_>) -> Result<Made, Message> {
    let points = run_points(cx);
    let unit = cx.doc.state().unit.millimetres();
    let level = cx.doc.state().levels.current();
    let floor = level.map_or(0.0, |l| l.elevation);
    let too_few =
        points.len() < 2 || (points[0][0] - points[1][0]).hypot(points[0][1] - points[1][1]) < 1e-9;
    if too_few {
        if cx.previewing {
            return Ok(Made::default());
        }
        return Err(Message::new("error.stair.spiral.two_points"));
    }
    if points.len() > 2 {
        if cx.previewing {
            return Ok(Made::default());
        }
        return Err(Message::new("error.stair.spiral.points"));
    }
    let set = settings(cx, unit);
    let typed = cx.typed(OUTER).then(|| cx.number(OUTER) * unit);
    let outer = stairs::spiral_diameter(points[0], points[1], typed, unit);
    let counter_clockwise = cx.name(TURN).eq_ignore_ascii_case("left");
    let path: Vec<[f64; 3]> = points.iter().map(|p| [p[0], p[1], floor]).collect();
    let mut stair = OpoObject::new(stairs::SPIRAL).with_input(PATH, path.clone());
    stair.values = stairs::spiral_values(set.rise, outer, None, counter_clockwise);
    if set.elevation.abs() > 1e-9 {
        stair
            .values
            .insert("base_offset".to_owned(), (set.elevation * unit / MM).into());
    }
    let values = if cx.previewing {
        stairs::without_railings(&stair.values)
    } else {
        stair.values.clone()
    };
    let built = stairs::solids(stairs::SPIRAL, &path, &values, unit)
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    if cx.previewing {
        return Ok(Made {
            add: built.into_iter().map(Shape::Body).collect(),
            ..Made::default()
        });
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

/// What the options ask for, in the model's unit unless it says millimetres.
struct Settings {
    rise: f64,
    going: Option<f64>,
    width: f64,
    elevation: f64,
    /// The slab depth at the top floor and at the lower floor, in the model's unit; 0 keeps the waist.
    top_slab: f64,
    bottom_slab: f64,
    /// How far the stair's centre line is to the left of the drawn line, in the model's unit.
    shift: f64,
    style: Style,
    /// The number of steps, from the risers: the riser is the rise over it. At least two.
    steps: f64,
    /// Whether the plan numbers the treads, and the number of the first.
    numbers: bool,
    first_number: f64,
    /// The risers below the landing of a straight stair; 0 when it has none.
    landing_after: f64,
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
        top_slab: cx.number(TOP_SLAB).max(0.0),
        bottom_slab: cx.number(BOTTOM_SLAB).max(0.0),
        shift,
        style: if cx.name(STYLE).eq_ignore_ascii_case("balanced") {
            Style::Balanced
        } else {
            Style::Default
        },
        // Not typed: the fewest steps whose risers stay within the limit, so the count follows the height.
        steps: if cx.typed(STEPS) {
            cx.number(STEPS).round().max(2.0)
        } else {
            (rise * unit / stairs::MAX_RISER).ceil().max(2.0)
        },
        numbers: cx.toggle(NUMBERS),
        first_number: cx.number(FIRST_NUMBER).round().max(0.0),
        landing_after: cx.number(LANDING_AFTER).round().max(0.0),
    }
}

/// A riser over the limit is refused, with the steps that would keep it within it.
fn riser_refusal(set: &Settings) -> Option<Message> {
    if set.rise / set.steps <= stairs::MAX_RISER + 1e-6 {
        return None;
    }
    let needed = (set.rise / stairs::MAX_RISER).ceil();
    Some(Message::with(
        "error.stair.riser",
        vec![
            format!("{:.0}", set.rise),
            format!("{:.0}", set.steps),
            format!("{needed:.0}"),
        ],
    ))
}

/// A straight stair's landing needs at least two risers on each side of it. One that does not fit
/// moves to the nearest place it can be, and the note says so; under four steps it is dropped.
fn fit_landing(straight: bool, set: &mut Settings) -> Option<Message> {
    if !straight
        || set.landing_after <= 0.0
        || (set.landing_after >= 2.0 && set.landing_after <= set.steps - 2.0)
    {
        return None;
    }
    if set.steps < 4.0 {
        set.landing_after = 0.0;
        return Some(Message::new("done.stair.landing_none"));
    }
    set.landing_after = set.landing_after.clamp(2.0, set.steps - 2.0);
    Some(Message::with(
        "done.stair.landing_moved",
        vec![format!("{:.0}", set.landing_after)],
    ))
}

/// The stair object for the points drawn: straight for two, L-shaped for a right-angled turn, and
/// along its walkline for any other bend. `floor` is the height of the level, in the model's unit.
/// `None` when the alignment folds the line over itself.
fn shaped(points: &[Point], set: &Settings, floor: f64, unit: f64) -> Option<OpoObject> {
    let mut path = offset_run(points, set.shift)?;
    path.iter_mut().for_each(|p| p[2] = floor);
    let turn = turn(&path);
    let opo_type = stairs::kind_for(&path);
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
    // A straight stair with a landing takes it after the risers given; a walkline keeps its own.
    if opo_type == STRAIGHT && set.landing_after >= 2.0 {
        object.values.insert("landing".to_owned(), true.into());
        object.values.insert(
            "landing_after".to_owned(),
            (set.landing_after as u64).into(),
        );
    }
    // The riser is the rise over the chosen number of steps. The limit is one hair above it, so
    // OPO's own rounding gives that number and not one more.
    object.values.insert(
        "max_riser".to_owned(),
        (set.rise / set.steps / MM * (1.0 + 1e-9)).into(),
    );
    if set.elevation.abs() > 1e-9 {
        object
            .values
            .insert("base_offset".to_owned(), (set.elevation * unit / MM).into());
    }
    // The slab depths at the two floors, in metres: the walkline's top_thickness and bottom_thickness.
    if set.top_slab > 1e-9 {
        object.values.insert(
            "top_thickness".to_owned(),
            (set.top_slab * unit / MM).into(),
        );
    }
    if set.bottom_slab > 1e-9 {
        object.values.insert(
            "bottom_thickness".to_owned(),
            (set.bottom_slab * unit / MM).into(),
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
    let (min, max) = comfort_range(&stair.values)?;
    let mm = if stair.opo_type == stairs::SPIRAL {
        // OPO derives no step rule for a spiral. Its going is measured on the walking line, where OPO
        // gives it, so the rule is 2R + G there: R the riser, G the tread's going on that line.
        let riser = stairs::value(&stair.opo_type, path, &stair.values, unit, "riser").ok()?;
        let going =
            stairs::value(&stair.opo_type, path, &stair.values, unit, "tread_going").ok()?;
        (2.0 * riser.as_f64()? + going.as_f64()?) * MM
    } else {
        let metres = stairs::value(&stair.opo_type, path, &stair.values, unit, "step_rule").ok()?;
        metres.as_f64()? * MM
    };
    Some((mm, mm < min - 0.5 || mm > max + 0.5))
}

#[cfg(test)]
#[path = "stair_tests.rs"]
mod tests;
