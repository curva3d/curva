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
const START: &str = "prompt.ramp.start";
const NEXT: &str = "prompt.ramp.next";
/// The steepest slope a ramp may have, in percent.
const MAX_PERCENT: f64 = 12.0;

/// The ways of setting the rise, as `SetBy` names them.
const SET_BY_CHOICES: [&str; 2] = [SLOPE, RISE];

const OFFER_SLOPE: &[&str] = &[WIDTH, THICKNESS, SET_BY, SLOPE];
const OFFER_RISE: &[&str] = &[WIDTH, THICKNESS, SET_BY, RISE];
const OFFER_SLOPE_UNDO: &[&str] = &[WIDTH, THICKNESS, SET_BY, SLOPE, "Undo"];
const OFFER_RISE_UNDO: &[&str] = &[WIDTH, THICKNESS, SET_BY, RISE, "Undo"];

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

/// The rise in model units: the typed Rise, or the slope in percent over the run.
fn rise_of(cx: &Context<'_>, path: &[Point], width: f64) -> f64 {
    if set_by_rise(cx) {
        cx.number(RISE)
    } else {
        cx.number(SLOPE) / 100.0 * ramp_object::run(path, width)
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
        if set_by_rise(cx) {
            return Ok(());
        }
        let percent = cx.number(SLOPE);
        if !(percent > 0.0) {
            return Err(Message::new("error.ramp.slope.zero"));
        }
        if percent > MAX_PERCENT {
            let path = path_of(cx.values);
            let symbol = cx.doc.state().unit.symbol();
            let shortest = if path.len() >= 2 {
                let width = cx.number(WIDTH);
                let run = ramp_object::run(&path, width);
                // The rise a slope gives over the drawn run, and the run the slope needs at most.
                let rise = percent / 100.0 * run;
                rise / (MAX_PERCENT / 100.0)
            } else {
                0.0
            };
            return Err(Message::with(
                "error.ramp.slope",
                vec![format!("{shortest:.2} {symbol}")],
            ));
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
        let rise = rise_of(cx, &path, width);
        let model = ramp_object::new_values(width, thickness, rise);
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
