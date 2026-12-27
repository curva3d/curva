//! `Ramp` (spec `docs/drafts/ramp.md`): click the start of the ramp and each corner after it, and
//! press Enter. Each straight piece is a flight; each corner is a level landing. The rise comes from
//! `SetBy`: `Slope` (the default, 6 percent over the drawn path) or `Rise`. Only the chosen one is
//! offered. The object keeps its path and its rise; the slope is worked out from them.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::ramp_object::{self, RAMP_TYPE};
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
/// The steepest slope a ramp may have, in percent.
const MAX_PERCENT: f64 = 12.0;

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

/// The rest landings in model units: a landing after each `LandingEvery` of slope, `LandingLength`
/// long. Without a positive length there are none.
fn landing_settings(cx: &Context<'_>) -> (f64, f64) {
    let length = cx.number(LANDING_LENGTH);
    let every = cx.number(LANDING_EVERY);
    if length > 0.0 && every > 0.0 {
        (every, length)
    } else {
        (0.0, 0.0)
    }
}

/// The ramp's values in model units, with this rise and the landing settings.
fn model_values(cx: &Context<'_>, rise: f64) -> ramp_object::Values {
    let (every, length) = landing_settings(cx);
    let mut values = ramp_object::new_values(cx.number(WIDTH), cx.number(THICKNESS), rise);
    ramp_object::set_landings(&mut values, every, length);
    values
}

/// The rise in model units: the typed Rise, or the slope in percent over the sloped length.
fn rise_of(cx: &Context<'_>, path: &[Point], values: &ramp_object::Values) -> f64 {
    if set_by_rise(cx) {
        cx.number(RISE)
    } else {
        cx.number(SLOPE) / 100.0 * ramp_object::sloped_of(values, path)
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
                let mut step = StepDef::point(NEXT).from(last);
                // Two corners make a path, so the Enter that ends it is offered after them.
                if points.len() >= 2 {
                    step = step.optional();
                }
                step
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

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        let path = path_of(cx.values);
        let values = model_values(cx, 0.0);
        let sloped = ramp_object::sloped_of(&values, &path);
        // The path to draw: the sloped run the rise needs, plus the corners and landings already in it.
        let beyond_sloped = ramp_object::drawn_length(&values, &path) - sloped;
        let shortest_for = |rise: f64| {
            let symbol = cx.doc.state().unit.symbol();
            let drawn = rise / (MAX_PERCENT / 100.0) + beyond_sloped;
            Message::with("error.ramp.slope", vec![format!("{drawn:.2} {symbol}")])
        };
        if set_by_rise(cx) {
            let rise = cx.number(RISE);
            if sloped > 0.0 && rise / sloped * 100.0 > MAX_PERCENT {
                return Err(shortest_for(rise));
            }
            return Ok(());
        }
        let percent = cx.number(SLOPE);
        if !(percent > 0.0) {
            return Err(Message::new("error.ramp.slope.zero"));
        }
        if percent > MAX_PERCENT {
            return Err(shortest_for(cx.number(RISE)));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut path = path_of(cx.values);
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
        let unit = cx.doc.state().unit.millimetres();
        // The model's own numbers, for the bodies; the settings keep millimetres.
        let width = cx.number(WIDTH);
        let thickness = cx.number(THICKNESS);
        // A corner that turns back too sharply leaves a flight with no run: refused, not drawn.
        if !ramp_object::corners_fit(&path, width) {
            return Err(Message::new("error.ramp.corner"));
        }
        let rise = rise_of(cx, &path, &model_values(cx, 0.0));
        let model = model_values(cx, rise);
        let bodies = match ramp_object::bodies_of(&model, &path) {
            Some(Ok(bodies)) => bodies,
            Some(Err(error)) => {
                return Err(Message::with("error.geometry", vec![error.to_string()]));
            }
            None => return Err(Message::new("error.ramp.path")),
        };
        if cx.previewing {
            return Ok(Made {
                add: bodies.into_iter().map(Shape::Body).collect(),
                ..Made::default()
            });
        }
        let mut ramp = OpoObject::new(RAMP_TYPE).with_input(PATH, path);
        ramp.values = ramp_object::new_values(width * unit, thickness * unit, rise * unit);
        let (every, length) = landing_settings(cx);
        ramp_object::set_landings(&mut ramp.values, every * unit, length * unit);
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
