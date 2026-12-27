//! A repeating command reads each object's options as they stood when its answer closed it, so
//! that a width typed for the next object does not change the one before.

use super::*;

const WIDTH: &str = "Width";

/// A point for each object, with a width that can be typed between them; it makes nothing but the
/// widths each object was made with.
#[derive(Default)]
struct Repeats;

impl Recipe for Repeats {
    const NAME: &'static str = "repeatstest";
    const OPTIONS: &'static [OptionDef] =
        &[OptionDef::distance(WIDTH, 900.0, false), OptionDef::undo()];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps: Vec<StepDef> = (0..cx.values.len())
            .map(|_| StepDef::point("prompt.sphere.centre"))
            .collect();
        if !matches!(cx.values.last(), Some(Value::Empty)) {
            steps.push(StepDef::point("prompt.sphere.centre").optional());
        }
        steps
    }

    fn closes_object(&self, answer: &Value) -> bool {
        matches!(answer, Value::Point(_))
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let widths: Vec<String> = cx
            .values
            .iter()
            .enumerate()
            .filter(|(_, value)| matches!(value, Value::Point(_)))
            .map(|(index, _)| format!("{:.0}", cx.placed(index).number(WIDTH)))
            .collect();
        Ok(Made {
            message: Some(Message::with("done.sphere", widths)),
            ..Made::default()
        })
    }
}

fn widths_of(step: &Step) -> String {
    match step {
        Step::Done(Some(message)) => message.args.join(","),
        _ => panic!("expected the end"),
    }
}

#[test]
fn a_typed_width_applies_only_to_the_objects_placed_after_it() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Repeats>::default();
    command.step(&mut doc, None);
    command.step(&mut doc, Some(Answer::Point([0.0; 3])));
    command.step(&mut doc, Some(Answer::Option(WIDTH)));
    command.step(&mut doc, Some(Answer::Number(1200.0)));
    command.step(&mut doc, Some(Answer::Point([1.0, 0.0, 0.0])));
    let done = command.step(&mut doc, Some(Answer::Empty));
    assert_eq!(widths_of(&done), "900,1200");
}

#[test]
fn an_undone_placement_drops_its_copy_and_the_settings_stay() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Repeats>::default();
    command.step(&mut doc, None);
    command.step(&mut doc, Some(Answer::Point([0.0; 3])));
    command.step(&mut doc, Some(Answer::Option(WIDTH)));
    command.step(&mut doc, Some(Answer::Number(1200.0)));
    command.step(&mut doc, Some(Answer::Point([1.0, 0.0, 0.0])));
    command.step(&mut doc, Some(Answer::Option("Undo")));
    command.step(&mut doc, Some(Answer::Point([2.0, 0.0, 0.0])));
    let done = command.step(&mut doc, Some(Answer::Empty));
    assert_eq!(widths_of(&done), "900,1200");
}
