//! A recipe that asks a point, then repeats an optional point until Enter, as Rhino's repeating
//! commands do (#849, #846). Drives the runner directly, without a registered name.

use super::*;
use crate::{Answer, Command};

/// One point, then any number of further points, each asked until Enter. Its result says how
/// many points it was given.
#[derive(Default)]
struct Repeats;

impl Recipe for Repeats {
    const NAME: &'static str = "repeatstest";

    // The steps come as a list up to the one asked next, indexed by the answers so far.
    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let ended = cx.values.last() == Some(&Value::Empty);
        let count = if ended {
            cx.values.len()
        } else {
            cx.values.len() + 1
        };
        (0..count)
            .map(|index| {
                if index == 0 {
                    StepDef::point("prompt.a")
                } else {
                    StepDef::point("prompt.more").optional()
                }
            })
            .collect()
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let points = cx.values.iter().filter(|v| v.point().is_some()).count();
        Ok(Made {
            message: Some(Message::with("done.repeats", vec![points.to_string()])),
            ..Made::default()
        })
    }
}

#[test]
fn points_repeat_until_enter_and_all_are_used() {
    let mut doc = Document::default();
    let mut command = Box::<RecipeCommand<Repeats>>::default();
    assert!(matches!(command.step(&mut doc, None), Step::Ask(_)));
    for at in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]] {
        assert!(matches!(
            command.step(&mut doc, Some(Answer::Point(at))),
            Step::Ask(_)
        ));
    }
    // Enter ends the repeat: the command finishes, having been given three points.
    let finished = command.step(&mut doc, Some(Answer::Empty));
    assert!(
        matches!(&finished, Step::Done(Some(m)) if m.key == "done.repeats"),
        "{finished:?}"
    );
}
