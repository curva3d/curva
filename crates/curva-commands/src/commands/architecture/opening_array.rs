//! `OpeningArray` (VisualARQ's opening array, along a wall): copies a picked opening along its wall
//! at a steady spacing. Each copy is an opening of its own in the same wall; a copy that would run
//! past the wall's end is left out, and the count is reported.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::kinds::OPENING_NICHE;
use curva_document::Shape;
use curva_document::opo::{Host, OpoObject, PATH};
use serde_json::Value;

const COUNT: &str = "Count";
const SPACING: &str = "Spacing";

/// The places of the copies after the picked opening, at `first`: `count - 1` places, each
/// `spacing` further than the one before. A place is kept when it lies within `margin` of either
/// end of the wall's length. Returns the kept places and how many were left out.
fn places(first: f64, spacing: f64, count: usize, length: f64, margin: f64) -> (Vec<f64>, usize) {
    let mut kept = Vec::new();
    let mut left_out = 0;
    for step in 1..count {
        let at = first + spacing * step as f64;
        if at >= margin && at <= length - margin {
            kept.push(at);
        } else {
            left_out += 1;
        }
    }
    (kept, left_out)
}

/// The recipe.
#[derive(Default)]
pub struct OpeningArray;

impl Recipe for OpeningArray {
    const NAME: &'static str = "openingarray";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::whole(COUNT, 3, 2, 100),
        OptionDef::distance(SPACING, 1000.0, false),
        OptionDef::undo(),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.openingarray.opening")
                .one()
                .offering(&[COUNT, SPACING]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&id) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        if cx.previewing {
            return Ok(Made::default());
        }
        let source = cx
            .doc
            .opo_object(id)
            .filter(|o| o.opo_type == OPENING_NICHE)
            .ok_or_else(|| Message::new("error.openingarray.not_opening"))?;
        let host = source
            .host
            .ok_or_else(|| Message::new("error.openingarray.not_opening"))?;
        let path = cx
            .doc
            .opo_object(host.wall)
            .and_then(|wall| wall.inputs.get(PATH))
            .ok_or_else(|| Message::new("error.openingarray.not_opening"))?;
        let length: f64 = path
            .windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
            .sum();
        // The same margin as a placed opening keeps: half its width and 50 mm, in model units.
        let unit = cx.doc.state().unit.millimetres();
        let width_mm = source
            .values
            .get("width")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            * 1000.0;
        let margin = ((width_mm / 2.0 + 50.0) / unit).min(length / 2.0);
        let count = cx.number(COUNT).round() as usize;
        let (kept, left_out) = places(host.distance, cx.number(SPACING), count, length, margin);
        let add: Vec<Shape> = kept
            .iter()
            .map(|&at| {
                let mut copy = OpoObject::new(OPENING_NICHE).hosted(Host {
                    distance: at,
                    at: None,
                    ..host
                });
                copy.values = source.values.clone();
                Shape::Opo(copy)
            })
            .collect();
        Ok(Made {
            message: Some(Message::with(
                "done.openingarray",
                vec![add.len().to_string(), left_out.to_string()],
            )),
            add,
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::places;

    #[test]
    fn copies_step_along_the_wall_and_the_ones_past_its_end_are_left_out() {
        let (kept, left_out) = places(1000.0, 1500.0, 5, 6000.0, 500.0);
        assert_eq!(kept, vec![2500.0, 4000.0, 5500.0]);
        assert_eq!(left_out, 1);
    }

    #[test]
    fn a_count_of_two_makes_one_copy() {
        let (kept, left_out) = places(1000.0, 1200.0, 2, 6000.0, 500.0);
        assert_eq!(kept, vec![2200.0]);
        assert_eq!(left_out, 0);
    }
}
