//! `Stair` (spec `docs/specs/stairs.md`): click where the first riser is and where the stair
//! goes; each point after that bends it, with a landing at the corner or, in the `Balanced` style,
//! winders. The preview is the real stair, without its railings. Options: `Height` (the rise), `Tread` (0 shares the
//! drawn run between the treads), `Width`, `Elevation` (the bottom above the level), `Alignment`
//! (which part of the stair the drawn line is) and `Style`.
//!
//! The stair keeps its centre line, so Alignment only decides where the line is drawn.

use super::wall::offset_run;
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::convert::MM;
use curva_architecture::stairs::{self, L_SHAPED, PATH, STRAIGHT, Size, Style, WALKLINE};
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
/// Whether the stair is linked to the current level: an unlinked stair has no level, and its `Elevation` is above the floor.
const LINK: &str = "Link";
const START: &str = "prompt.stair.start";
const NEXT: &str = "prompt.stair.next";
const COMFORT_MIN: &str = "ComfortMin";
const COMFORT_MAX: &str = "ComfortMax";
const ARROWS: &str = "Arrows";
const UP_TEXT: &str = "UpText";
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
    /// An Enter closes a stair, which keeps the options it was closed with.
    fn closes_object(&self, answer: &Value) -> bool {
        matches!(answer, Value::Empty)
    }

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
        OptionDef::toggle(LINK, true),
        OptionDef::distance(COMFORT_MIN, STEP_RULE.0, false),
        OptionDef::distance(COMFORT_MAX, STEP_RULE.1, false),
        OptionDef::toggle(ARROWS, true),
        OptionDef::name(UP_TEXT, "UP"),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let names: &[&str] = match option {
            ALIGNMENT => &ALIGNMENTS,
            STYLE => &STYLES,
            _ => return None,
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let values = cx.values;
        // One step for each answer so far: a point, or the Enter that closed a stair's line.
        let mut steps: Vec<StepDef> = (0..values.len())
            .map(|i| {
                let starts = i == 0 || values[i - 1] == Value::Empty;
                StepDef::point(if starts { START } else { NEXT })
            })
            .collect();
        // An Enter with nothing drawn since the last stair's Enter ends the command.
        let ended = matches!(values.last(), Some(Value::Empty))
            && (values.len() == 1 || values[values.len() - 2] == Value::Empty);
        if ended {
            return steps;
        }
        let run = current_run(values);
        let pending = match values.last() {
            None => StepDef::point(START),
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
        let offered: &[&'static str] = if values.is_empty() {
            &[
                HEIGHT,
                STEPS,
                TREAD,
                WIDTH,
                ELEVATION,
                LINK,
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
                LINK,
                ALIGNMENT,
                STYLE,
                NUMBERS,
                FIRST_NUMBER,
                "Undo",
            ]
        };
        steps.push(pending.offering(offered));
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Self::one(cx, current_run(cx.values));
        }
        let mut made = Made::default();
        for (points, closed_at) in runs_of(cx.values) {
            // A stair closed by an Enter is made with the options it was closed with.
            let next = match closed_at {
                Some(index) => Self::one(&cx.placed(index), points)?,
                None => Self::one(cx, points)?,
            };
            made.add.extend(next.add);
            made.message = next.message;
        }
        Ok(made)
    }
}

/// The points of the stair being drawn: those since the last Enter.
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

/// Each stair's points, split at the Enter that closed it; a stair with fewer than two is left out.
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
        .filter(|(points, _)| points.len() >= 2)
        .collect()
}

impl Stair {
    /// The stair drawn by one line of points: its solids while previewing, the stair otherwise.
    fn one(cx: &Context<'_>, points: Vec<Point>) -> Result<Made, Message> {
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
        let level = linked(cx.doc.state().levels.current(), cx.toggle(LINK));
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
    /// The comfortable 2R+T range, in millimetres.
    comfort_mm: (f64, f64),
    /// Whether the plan draws the UP text, and what it says.
    arrows: bool,
    up_text: String,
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
        comfort_mm: (cx.number(COMFORT_MIN) * unit, cx.number(COMFORT_MAX) * unit),
        arrows: cx.toggle(ARROWS),
        up_text: cx.name(UP_TEXT),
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
        (set.rise / set.steps / MM * (1.0 + 1e-9)).into(),
    );
    if set.elevation.abs() > 1e-9 {
        object
            .values
            .insert("base_offset".to_owned(), (set.elevation * unit / MM).into());
    }
    object
        .values
        .insert("comfort_min_mm".to_owned(), set.comfort_mm.0.into());
    object
        .values
        .insert("comfort_max_mm".to_owned(), set.comfort_mm.1.into());
    object
        .values
        .insert("plan_arrows".to_owned(), set.arrows.into());
    object
        .values
        .insert("plan_up_text".to_owned(), set.up_text.clone().into());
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
    let mm = metres.as_f64()? * MM;
    let low = stair
        .values
        .get("comfort_min_mm")
        .and_then(|v| v.as_f64())
        .unwrap_or(STEP_RULE.0);
    let high = stair
        .values
        .get("comfort_max_mm")
        .and_then(|v| v.as_f64())
        .unwrap_or(STEP_RULE.1);
    Some((mm, mm < low - 0.5 || mm > high + 0.5))
}

#[cfg(test)]
#[path = "stair_tests.rs"]
mod tests;

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    fn the_stair(doc: &Document) -> curva_document::opo::OpoObject {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .find(|o| o.opo_type.starts_with("stair-"))
            .cloned()
            .expect("a stair")
    }

    #[test]
    fn a_typed_comfort_range_is_kept_on_the_stair() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "stair",
                "comfortmin",
                "500",
                "comfortmax",
                "800",
                "0,1000",
                "4000,1000",
                "",
            ],
        );
        let stair = the_stair(&doc);
        assert_eq!(stair.values["comfort_min_mm"].as_f64(), Some(500.0));
        assert_eq!(stair.values["comfort_max_mm"].as_f64(), Some(800.0));
    }

    #[test]
    fn the_arrow_text_can_be_changed_and_turned_off() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["stair", "uptext", "UP 1", "0,1000", "4000,1000", "", ""],
        );
        assert_eq!(
            the_stair(&doc).values["plan_up_text"].as_str(),
            Some("UP 1")
        );
    }
}
