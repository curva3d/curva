//! `Shaft`: a closed outline made a shaft, from `Base` to `Top`, which cuts every slab it reaches
//! (lifts, stairs, risers). Click its corners and press Enter, as the Slab command takes its
//! outline, or choose `Curves` and pick a closed polyline. The shaft is a new curve, marked with
//! its span, and the slabs' holes follow it. An untyped `Top` is the top face of the highest slab
//! under the outline; a typed `Top` at or below `Base` is refused. Several outlines take one typed
//! span, so they need a typed `Top`.

use super::slab::outlines;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_document::shafts::{SHAFT_KEY, format_span};
use curva_kernel::{Curve, Point};

const BASE: &str = "Base";
const TOP: &str = "Top";
/// The mode that takes closed curves instead of corners.
const CURVES: &str = "Curves";
const START: &str = "prompt.shaft.start";
const NEXT: &str = "prompt.shaft.next";

/// The recipe.
#[derive(Default)]
pub struct Shaft;

impl Recipe for Shaft {
    const NAME: &'static str = "shaft";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(BASE, 0.0, true),
        OptionDef::distance(TOP, 0.0, true),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(CURVES) {
            return vec![StepDef::objects("prompt.shaft.curve").curves()];
        }
        let values = cx.values;
        // One step for each answer so far: a corner, or the Enter that closed an outline.
        let mut steps: Vec<StepDef> = (0..values.len())
            .map(|i| {
                let starts = i == 0 || values[i - 1] == Value::Empty;
                StepDef::point(if starts { START } else { NEXT })
            })
            .collect();
        let ended = matches!(values.last(), Some(Value::Empty))
            && (values.len() == 1 || values[values.len() - 2] == Value::Empty);
        if ended {
            return steps;
        }
        let run = values
            .iter()
            .rev()
            .take_while(|v| **v != Value::Empty)
            .count();
        let pending = match values.last() {
            None => StepDef::point(START),
            Some(Value::Empty) => StepDef::point(START).optional(),
            Some(_) => {
                let step = StepDef::point(NEXT);
                if run >= 3 { step.optional() } else { step }
            }
        };
        let offered: &[&'static str] = if values.is_empty() {
            &[CURVES]
        } else {
            &["Undo"]
        };
        steps.push(pending.offering(offered));
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let unit = cx.doc.state().unit.millimetres();
        let to_metres = unit / 1000.0;
        let base = cx.number(BASE) * to_metres;
        let typed_top = cx.number(TOP) * to_metres;
        let typed = cx.typed(TOP);
        if typed && typed_top <= base {
            return Err(Message::new("error.shaft.top_below_base"));
        }
        let rings = outline_rings(cx)?;
        if rings.is_empty() {
            return if cx.previewing || cx.values.is_empty() {
                Ok(Made::default())
            } else {
                Err(Message::new("error.shaft.not_closed"))
            };
        }
        if rings.len() > 1 && !typed {
            return Err(Message::new("error.shaft.one_top"));
        }
        let mut add = Vec::new();
        for ring in &rings {
            let top = if typed {
                typed_top
            } else {
                cx.doc
                    .top_of_slabs_under(ring)
                    .ok_or_else(|| Message::new("error.shaft.no_slab"))?
            };
            if base >= top {
                return Err(Message::new("error.shaft.top_below_base"));
            }
            let curve = Curve::polyline(ring.clone(), true)
                .map_err(|_| Message::new("error.shaft.not_closed"))?;
            add.push(Shape::Curve(curve));
        }
        if cx.previewing {
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let mut touched: Vec<u64> = rings
            .iter()
            .flat_map(|ring| cx.doc.slabs_touched_by(ring))
            .collect();
        touched.sort_unstable();
        touched.dedup();
        let message = if touched.is_empty() {
            Message::new("done.shaft")
        } else {
            let names = touched
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            Message::with("done.shaft.touched", vec![names])
        };
        Ok(Made {
            add,
            edits: vec![Edit::UserTextNew(
                SHAFT_KEY.to_owned(),
                format_span(base, typed_top_or(typed, typed_top, &rings, cx)),
            )],
            message: Some(message),
            ..Made::default()
        })
    }
}

/// The outlines the command makes shafts from: the picked closed curves, or the corners drawn
/// so far. An error when a picked object is not a closed curve.
fn outline_rings(cx: &Context<'_>) -> Result<Vec<Vec<Point>>, Message> {
    if cx.mode != Some(CURVES) {
        return Ok(outlines(cx.values)
            .into_iter()
            .filter(|outline| outline.len() >= 3)
            .collect());
    }
    let mut rings = Vec::new();
    for &id in objects(cx, 0) {
        let Some(curve) = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
        else {
            return Err(Message::new("error.shaft.not_a_curve"));
        };
        match (curve.control_points(), curve.is_closed()) {
            (Ok(points), Ok(true)) => rings.push(without_repeat(points)),
            _ => return Err(Message::new("error.shaft.not_closed")),
        }
    }
    Ok(rings)
}

/// The top a single shaft gets, for its span text: the typed one, or the top of the slab under
/// its only outline (checked by `make`).
fn typed_top_or(typed: bool, typed_top: f64, rings: &[Vec<Point>], cx: &Context<'_>) -> f64 {
    if typed {
        return typed_top;
    }
    rings
        .first()
        .and_then(|ring| cx.doc.top_of_slabs_under(ring))
        .unwrap_or(0.0)
}

/// The corners of a closed curve without its repeated last point.
fn without_repeat(mut points: Vec<Point>) -> Vec<Point> {
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    points
}
