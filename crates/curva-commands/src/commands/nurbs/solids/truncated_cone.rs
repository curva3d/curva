//! The `TruncatedCone` command: a cone with its top cut off, on the same base as `Cone`.

use super::primitives::{
    DIRECTION_CONSTRAINT, DIRECTIONS, SOLID, around_base, circle_guide, growth, made, number, plus,
    round_base, round_steps, side, sketched, spun,
};
use super::round_ways::{Base, THREE_POINT, TWO_POINT};
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_kernel::dot;

/// `TruncatedCone`: its base circle (centre and radius, `2Point` or `3Point`), then its height,
/// then the radius at the top. `DirectionConstraint` sets the way to the top as for `Cone`.
#[derive(Default)]
pub struct TruncatedCone;

/// The base a truncated cone stands on, set the way `DirectionConstraint` sets it, and the index
/// of its height.
fn truncated_base(cx: &Context<'_>) -> Option<(Base, usize)> {
    if cx.name(DIRECTION_CONSTRAINT) == "AroundCurve" {
        around_base(cx)
    } else {
        round_base(cx)
    }
}

impl Recipe for TruncatedCone {
    const NAME: &'static str = "truncatedcone";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(DIRECTION_CONSTRAINT, "None"),
        OptionDef::mode(TWO_POINT),
        OptionDef::mode(THREE_POINT),
        OptionDef::toggle(SOLID, true),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == DIRECTION_CONSTRAINT).then(|| DIRECTIONS.iter().map(|&c| c.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let prompts = [
            "prompt.cone.centre",
            "prompt.cone.radius",
            "prompt.truncatedcone.height",
        ];
        let mut steps = round_steps(cx, prompts, &[SOLID]);
        if let Some((base, next)) = truncated_base(cx)
            && cx.values.len() > next
            && let Some((axis, high)) = growth(cx, &base, next)
        {
            let top = plus(base.centre, axis, high);
            steps.push(StepDef::number("prompt.truncatedcone.top").from(top));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some((base, next)) = truncated_base(cx) else {
            return Ok(Made::default());
        };
        let guide = || circle_guide(base.centre, base.r, base.x, base.y);
        let Some((axis, high)) = growth(cx, &base, next) else {
            return Ok(guide());
        };
        let Some(top) = number(cx, next + 1) else {
            return Ok(guide());
        };
        // The walls of a truncated cone are only drawn straight up from the base circle.
        if dot(axis, base.up()).abs() < 1.0 - 1e-9 {
            return Err(Message::with(
                "error.geometry",
                vec!["a truncated cone stands straight up from its base".to_owned()],
            ));
        }
        if cx.previewing {
            let frame = (base.x, base.y, axis);
            return Ok(sketched(
                base.centre,
                frame,
                &[&[(base.r, 0.0), (top, high)]],
            ));
        }
        let body = if cx.toggle(SOLID) {
            let profile = [(0.0, 0.0), (base.r, 0.0), (top, high), (0.0, high)];
            spun(base.centre, base.x, axis, &profile)
        } else {
            side(base.centre, base.x, axis, &[(base.r, 0.0), (top, high)])
        };
        made(body, "done.cone")
    }
}
