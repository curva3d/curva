//! The `Helix` command.

use super::support::*;
use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_kernel::Curve;

/// `Helix`: the start and end of its axis, then its radius; `Turns` sets how many times round.
/// As in Rhino 8 (measured), `Diameter` takes the size as a diameter and `ReverseTwist` winds
/// clockwise about the axis.
#[derive(Default)]
pub struct Helix;

impl Recipe for Helix {
    const NAME: &'static str = "helix";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number(TURNS, 10.0),
        OptionDef::toggle("Diameter", false),
        OptionDef::toggle("ReverseTwist", false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::point("prompt.helix.start")];
        if let Some(a) = point(cx, 0) {
            steps.push(StepDef::point("prompt.helix.end").from(a));
            if let Some(b) = point(cx, 1) {
                steps.push(
                    StepDef::number(if cx.toggle("Diameter") {
                        "prompt.helix.diameter"
                    } else {
                        "prompt.helix.radius"
                    })
                    .from(b),
                );
            }
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(a), Some(b), Some(r)) = (point(cx, 0), point(cx, 1), number(cx, 2)) else {
            return Ok(Made::default());
        };
        let [x, _] = cx.plane();
        let turns = cx.number(TURNS).max(0.1);
        let r = if cx.toggle("Diameter") { r / 2.0 } else { r };
        let turns = if cx.toggle("ReverseTwist") {
            -turns
        } else {
            turns
        };
        let points = turning(a, b, x, r, r, turns, false)
            .ok_or_else(|| Message::new("error.reference_point"))?;
        added(Curve::interpolated(points, false), "done.helix")
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    fn samples(answers: &[&str]) -> Vec<[f64; 3]> {
        let mut doc = Document::default();
        run(&mut doc, answers);
        doc.state().objects[0].curve().unwrap().sample().unwrap()
    }

    /// As Rhino 8: a helix winds anticlockwise about its axis, or clockwise with `ReverseTwist`,
    /// and `Diameter` halves the size typed.
    #[test]
    fn diameter_and_reverse_twist() {
        for (command, sizes) in [("helix", &["10"][..]), ("spiral", &["10", "4"][..])] {
            let mut steps = vec![command, "0,0,0", "0,0,20", "diameter"];
            steps.extend_from_slice(sizes);
            let plain = samples(&steps);
            assert!(
                (plain[0][0] - 5.0).abs() < 1e-9,
                "{command}: {:?}",
                plain[0]
            );
            assert!(plain[1][1] > 0.0, "{command}: {:?}", plain[1]);
            steps.insert(3, "reversetwist");
            let reversed = samples(&steps);
            assert!(reversed[1][1] < 0.0, "{command}: {:?}", reversed[1]);
        }
    }
}
