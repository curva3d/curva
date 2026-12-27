//! `Ramp` (spec `docs/drafts/ramp.md`): click the start of the ramp and each corner after it, and
//! press Enter. Each straight piece is a flight; each corner is a level landing. Options: `Width`,
//! `Thickness` and `Rise`, and `Slope`: a typed slope sets the rise over the run. The object keeps
//! its path and its rise; the slope is worked out from them.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::ramp_object::{self, RAMP_TYPE};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

const WIDTH: &str = "Width";
const THICKNESS: &str = "Thickness";
const RISE: &str = "Rise";
const SLOPE: &str = "Slope";
const START: &str = "prompt.ramp.start";
/// The steepest slope a ramp may have, in percent.
const MAX_PERCENT: f64 = 12.0;
const NEXT: &str = "prompt.ramp.next";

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

impl Recipe for Ramp {
    const NAME: &'static str = "ramp";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::size(WIDTH, 1200.0, false),
        OptionDef::size(THICKNESS, 150.0, false),
        OptionDef::size(RISE, 3000.0, false),
        OptionDef::number(SLOPE, 6.0),
        OptionDef::undo(),
    ];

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
        let offered: &[&'static str] = if values.is_empty() {
            &[WIDTH, THICKNESS, RISE, SLOPE]
        } else {
            &[WIDTH, THICKNESS, RISE, SLOPE, "Undo"]
        };
        steps.push(pending.offering(offered));
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if !cx.typed(SLOPE) {
            return Ok(());
        }
        let percent = cx.number(SLOPE);
        if !(percent > 0.0) {
            return Err(Message::new("error.ramp.slope.zero"));
        }
        if percent > MAX_PERCENT {
            let unit = cx.doc.state().unit;
            let rise = cx.number(RISE);
            let shortest = rise / (MAX_PERCENT / 100.0);
            let symbol = unit.symbol();
            return Err(Message::with(
                "error.ramp.slope",
                vec![format!("{rise:.2} {symbol}"), format!("{shortest:.2} {symbol}")],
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
        let rise = if cx.typed(SLOPE) {
            cx.number(SLOPE) / 100.0 * ramp_object::run(&path, width)
        } else {
            cx.number(RISE)
        };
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
