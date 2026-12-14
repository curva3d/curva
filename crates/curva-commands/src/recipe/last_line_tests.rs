//! `OptionKind::LastLine`: the line that a command's two points made is offered once one is
//! remembered, and choosing it answers both points.

use super::*;

const AXIS: &str = "Axis";

/// A command that takes two points, with the line between them as its option.
#[derive(Default)]
struct Lined;

impl Recipe for Lined {
    const NAME: &'static str = "linedtest";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::last_line(AXIS)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::point("prompt.rotate3d.start").offering(&[AXIS])];
        if !cx.values.is_empty() {
            steps.push(StepDef::point("prompt.rotate3d.end").offering(&[]));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(start), Some(end)) = (
            cx.values.first().and_then(Value::point),
            cx.values.get(1).and_then(Value::point),
        ) else {
            return Ok(Made::default());
        };
        Ok(Made {
            message: Some(Message::with(
                "done.rotate",
                vec![format!("{start:?} {end:?}")],
            )),
            ..Made::default()
        })
    }
}

#[test]
fn a_line_is_offered_only_once_a_command_has_made_one() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Lined>::default();
    let Step::Ask(request) = command.step(&mut doc, None) else {
        panic!("expected a question");
    };
    assert!(!request.options.contains(&AXIS));
    let mut command = RecipeCommand::<Lined>::default();
    command.step(&mut doc, None);
    command.step(&mut doc, Some(Answer::Point([0.0, 1.0, 0.0])));
    assert!(matches!(
        command.step(&mut doc, Some(Answer::Point([0.0, 2.0, 0.0]))),
        Step::Done(_)
    ));
    let mut command = RecipeCommand::<Lined>::default();
    let Step::Ask(request) = command.step(&mut doc, None) else {
        panic!("expected a question");
    };
    assert!(request.options.contains(&AXIS));
}

#[test]
fn choosing_the_line_answers_both_points() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Lined>::default();
    command.step(&mut doc, None);
    command.step(&mut doc, Some(Answer::Point([0.0, 1.0, 0.0])));
    command.step(&mut doc, Some(Answer::Point([0.0, 2.0, 0.0])));
    let mut command = RecipeCommand::<Lined>::default();
    command.step(&mut doc, None);
    match command.step(&mut doc, Some(Answer::Option(AXIS))) {
        Step::Done(Some(message)) => assert_eq!(
            message.args,
            vec![format!("{:?} {:?}", [0.0, 1.0, 0.0], [0.0, 2.0, 0.0])]
        ),
        _ => panic!("expected the end"),
    }
}
