//! `Ramp` (spec `docs/specs/ramps.md`): click the start of the ramp and each corner after it, and
//! press Enter. Each straight piece is a flight; each corner is a level landing. The rise comes from
//! `SetBy`: `Slope` (the default, 6 percent over the drawn path) or `Rise`. Only the chosen one is
//! offered. The object keeps its path and its rise; the slope is worked out from them. A corner the
//! ramp has no room for is not taken, and Enter is not offered while the ramp is too steep.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::ramp_object::{MAX_PERCENT, RAMP_TYPE, Ramp as Settings, Refusal};
use curva_architecture::ramp_path;
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

const WIDTH: &str = "Width";
const THICKNESS: &str = "Thickness";
const SET_BY: &str = "SetBy";
const RISE: &str = "Rise";
const SLOPE: &str = "Slope";
const LANDING_EVERY: &str = "LandingEvery";
const LANDING_LENGTH: &str = "LandingLength";
const START: &str = "prompt.ramp.start";
const NEXT: &str = "prompt.ramp.next";
/// Asked in place of [`NEXT`] while the path is too short for the rise.
const LONGER: &str = "prompt.ramp.longer";

/// The ways of setting the rise, as `SetBy` names them.
const SET_BY_CHOICES: [&str; 2] = [SLOPE, RISE];

const OFFER_SLOPE: &[&str] = &[
    WIDTH,
    THICKNESS,
    SET_BY,
    SLOPE,
    LANDING_EVERY,
    LANDING_LENGTH,
];
const OFFER_RISE: &[&str] = &[
    WIDTH,
    THICKNESS,
    SET_BY,
    RISE,
    LANDING_EVERY,
    LANDING_LENGTH,
];
const OFFER_SLOPE_UNDO: &[&str] = &[
    WIDTH,
    THICKNESS,
    SET_BY,
    SLOPE,
    LANDING_EVERY,
    LANDING_LENGTH,
    "Undo",
];
const OFFER_RISE_UNDO: &[&str] = &[
    WIDTH,
    THICKNESS,
    SET_BY,
    RISE,
    LANDING_EVERY,
    LANDING_LENGTH,
    "Undo",
];

/// The recipe.
#[derive(Default)]
pub struct Ramp;

/// The corners picked so far, up to the first Enter.
fn path_of(values: &[Value]) -> Vec<Point> {
    values
        .iter()
        .take_while(|value| **value != Value::Empty)
        .filter_map(Value::point)
        .collect()
}

/// Whether the rise is set by a typed Rise (rather than by the slope).
fn set_by_rise(cx: &Context<'_>) -> bool {
    cx.name(SET_BY).eq_ignore_ascii_case(RISE)
}

/// The ramp the options ask for along `path`, in model units. Without both a spacing and a length
/// there are no rest landings.
fn ramp_along(cx: &Context<'_>, path: &[Point]) -> Settings {
    let (every, length) = (cx.number(LANDING_EVERY), cx.number(LANDING_LENGTH));
    let mut ramp = Settings {
        width: cx.number(WIDTH),
        thickness: cx.number(THICKNESS),
        rise: cx.number(RISE),
        base_offset: 0.0,
        landing_every: every,
        landing_length: length,
    };
    if !set_by_rise(cx) {
        ramp.rise = ramp.rise_for(cx.number(SLOPE), path);
    }
    ramp
}

/// Why this ramp cannot be made, in words.
fn refused(refusal: Refusal, ramp: &Settings, cx: &Context<'_>) -> Message {
    match refusal {
        Refusal::TooSteep(_) => {
            let run = ramp.rise / (MAX_PERCENT / 100.0);
            let symbol = cx.doc.state().unit.symbol();
            Message::with("error.ramp.slope", vec![format!("{run:.2} {symbol}")])
        }
        Refusal::NoRoomForCorner => Message::new("error.ramp.corner"),
        Refusal::NoSize => Message::new("error.ramp.path"),
    }
}

impl Recipe for Ramp {
    const NAME: &'static str = "ramp";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::size(WIDTH, 1200.0, false),
        OptionDef::size(THICKNESS, 150.0, false),
        OptionDef::name(SET_BY, SLOPE),
        OptionDef::size(RISE, 3000.0, false),
        OptionDef::number(SLOPE, 6.0),
        OptionDef::size(LANDING_EVERY, 0.0, true),
        OptionDef::size(LANDING_LENGTH, 1500.0, false),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == SET_BY).then(|| SET_BY_CHOICES.iter().map(|c| (*c).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let values = cx.values;
        let mut steps: Vec<StepDef> = (0..values.len())
            .map(|i| StepDef::point(if i == 0 { START } else { NEXT }))
            .collect();
        // An Enter ends the ramp once it has a path.
        if matches!(values.last(), Some(Value::Empty)) {
            return steps;
        }
        let points = path_of(values);
        let pending = match points.last().copied() {
            None => StepDef::point(START),
            Some(last) => {
                // Two points make a path, so the Enter that ends it is offered after them, once the
                // path is long enough for the rise.
                let steep = ramp_along(cx, &points).check(&points);
                if points.len() >= 2 && matches!(steep, Err(Refusal::TooSteep(_))) {
                    StepDef::point(LONGER).from(last)
                } else if points.len() >= 2 {
                    StepDef::point(NEXT).from(last).optional()
                } else {
                    StepDef::point(NEXT).from(last)
                }
            }
        };
        let rise = set_by_rise(cx);
        let offered = match (rise, values.is_empty()) {
            (false, true) => OFFER_SLOPE,
            (true, true) => OFFER_RISE,
            (false, false) => OFFER_SLOPE_UNDO,
            (true, false) => OFFER_RISE_UNDO,
        };
        steps.push(pending.offering(offered));
        steps
    }

    fn accepts(&self, cx: &Context<'_>) -> Result<(), Message> {
        if ramp_path::corners_fit(&path_of(cx.values), cx.number(WIDTH)) {
            Ok(())
        } else {
            Err(Message::new("error.ramp.corner"))
        }
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        let percent = cx.number(SLOPE);
        if set_by_rise(cx) {
            Ok(())
        } else if percent <= 0.0 {
            Err(Message::new("error.ramp.slope.zero"))
        } else if percent > MAX_PERCENT {
            Err(Message::new("error.ramp.slope.most"))
        } else {
            Ok(())
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut path = path_of(cx.values);
        path.dedup();
        if path.len() < 2 {
            return if cx.previewing {
                Ok(Made::default())
            } else {
                Err(Message::new("error.ramp.path"))
            };
        }
        // The path lies on the current level, at its height.
        let level = cx.doc.state().levels.current();
        if let Some(level) = level {
            path.iter_mut().for_each(|p| p[2] = level.elevation);
        }
        let settings = ramp_along(cx, &path);
        match settings.check(&path) {
            // While it is drawn, a ramp still too short for its rise shows as it is.
            Err(Refusal::TooSteep(_)) if cx.previewing => {}
            Err(refusal) => return Err(refused(refusal, &settings, cx)),
            Ok(()) => {}
        }
        if cx.previewing {
            let bodies = settings
                .bodies(&path)
                .map_err(|error| Message::with("error.geometry", vec![error.to_string()]))?;
            return Ok(Made {
                add: bodies.into_iter().map(Shape::Body).collect(),
                ..Made::default()
            });
        }
        let mut ramp = OpoObject::new(RAMP_TYPE).with_input(PATH, path);
        ramp.values = settings.values(cx.doc.state().unit.millimetres());
        ramp.level = level.map(|level| OnLevel {
            id: level.id,
            reaches_above: false,
        });
        Ok(Made {
            add: vec![Shape::Opo(ramp)],
            message: Some(Message::new("done.ramp")),
            ..Made::default()
        })
    }
}
