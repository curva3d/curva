//! An option that takes a point after it is chosen (`OptionKind::Aim`): the point is an answer
//! like any other, so Undo takes it back, and the points the curve goes through are not changed
//! by it.

use super::*;

/// Points, with an option that takes one point: `StartAim`.
#[derive(Default)]
struct Aimed;

impl Recipe for Aimed {
    const NAME: &'static str = "aimtest";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::aim("StartAim", "prompt.option.name"),
        OptionDef::undo(),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        point_run(cx, "prompt.option.name", "prompt.option.name", 2)
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let points = run_points(cx).len().to_string();
        let aim = cx
            .aim("StartAim")
            .map_or_else(|| "none".to_owned(), |p| format!("{p:?}"));
        Ok(Made {
            message: Some(Message::with("done.interpcrv", vec![points, aim])),
            ..Made::default()
        })
    }
}

/// The message's two words: the number of points and the aim given.
fn words(step: Step) -> Vec<String> {
    match step {
        Step::Done(Some(message)) => message.args,
        _ => panic!("expected the end"),
    }
}

#[test]
fn a_chosen_option_takes_the_next_point_as_its_aim() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Aimed>::default();
    command.step(&mut doc, None);
    assert!(matches!(
        command.step(&mut doc, Some(Answer::Option("StartAim"))),
        Step::Ask(_)
    ));
    assert!(matches!(
        command.step(&mut doc, Some(Answer::Point([1.0, 2.0, 0.0]))),
        Step::Ask(_)
    ));
    command.step(&mut doc, Some(Answer::Point([0.0, 0.0, 0.0])));
    command.step(&mut doc, Some(Answer::Point([10.0, 0.0, 0.0])));
    let made = words(command.step(&mut doc, Some(Answer::Empty)));
    assert_eq!(made, vec!["2".to_owned(), "[1.0, 2.0, 0.0]".to_owned()]);
}

#[test]
fn undo_takes_the_aim_back_like_a_point() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Aimed>::default();
    command.step(&mut doc, None);
    command.step(&mut doc, Some(Answer::Option("StartAim")));
    command.step(&mut doc, Some(Answer::Point([1.0, 2.0, 0.0])));
    command.step(&mut doc, Some(Answer::Option("Undo")));
    command.step(&mut doc, Some(Answer::Point([0.0, 0.0, 0.0])));
    command.step(&mut doc, Some(Answer::Point([10.0, 0.0, 0.0])));
    let made = words(command.step(&mut doc, Some(Answer::Empty)));
    assert_eq!(made, vec!["2".to_owned(), "none".to_owned()]);
}

#[test]
fn enter_while_the_aim_is_asked_gives_nothing_and_asks_again() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Aimed>::default();
    command.step(&mut doc, None);
    command.step(&mut doc, Some(Answer::Option("StartAim")));
    assert!(matches!(
        command.step(&mut doc, Some(Answer::Empty)),
        Step::Ask(_)
    ));
    command.step(&mut doc, Some(Answer::Point([0.0, 0.0, 0.0])));
    command.step(&mut doc, Some(Answer::Point([10.0, 0.0, 0.0])));
    let made = words(command.step(&mut doc, Some(Answer::Empty)));
    assert_eq!(made, vec!["2".to_owned(), "none".to_owned()]);
}
