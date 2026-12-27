//! An option that starts a pick and fills a number option from it (`OptionKind::Pick`).

use super::*;
use curva_document::MeshPart;

/// One number option, and a pick that fills it with 4 whatever is picked.
#[derive(Default)]
struct Measured;

impl Recipe for Measured {
    const NAME: &'static str = "measuredtest";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::number("Low", 0.0),
        OptionDef::pick("PickLow", &["Low"], "prompt.extractmeshfaces.faces"),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::accepting_options(
            "prompt.collapsemeshfacesbyarea.options",
        )]
    }

    fn value_of_pick(
        &self,
        _cx: &Context<'_>,
        option: &'static str,
        _picked: (u64, MeshPart),
    ) -> Option<f64> {
        (option == "PickLow").then_some(4.0)
    }

    fn make(&self, _cx: &Context<'_>) -> Result<Made, Message> {
        Ok(Made::default())
    }
}

/// The option labels of a question.
fn labels(step: &Step) -> Vec<String> {
    let Step::Ask(request) = step else {
        panic!("expected a question");
    };
    request.option_labels.clone()
}

#[test]
fn a_pick_fills_its_number_option_and_the_options_come_back() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Measured>::default();
    let first = command.step(&mut doc, None);
    assert!(labels(&first).contains(&"Low=0".to_owned()));
    let asked = command.step(&mut doc, Some(Answer::Option("PickLow")));
    let Step::Ask(request) = &asked else {
        panic!("expected the pick");
    };
    assert_eq!(request.kind, Kind::MeshParts);
    let back = command.step(
        &mut doc,
        Some(Answer::MeshParts(vec![(1, MeshPart::Face(0))])),
    );
    assert!(labels(&back).contains(&"Low=4".to_owned()));
}

#[test]
fn escape_at_a_pick_goes_back_to_the_options_and_changes_nothing() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Measured>::default();
    command.step(&mut doc, None);
    command.step(&mut doc, Some(Answer::Option("PickLow")));
    let back = command
        .escape_back(&mut doc)
        .expect("Escape goes back at a pick");
    assert!(labels(&back).contains(&"Low=0".to_owned()));
}

#[test]
fn enter_at_a_pick_goes_back_and_escape_elsewhere_still_cancels() {
    let mut doc = Document::default();
    let mut command = RecipeCommand::<Measured>::default();
    command.step(&mut doc, None);
    assert!(
        command.escape_back(&mut doc).is_none(),
        "at the options Escape cancels"
    );
    command.step(&mut doc, Some(Answer::Option("PickLow")));
    let back = command.step(&mut doc, Some(Answer::Empty));
    assert!(labels(&back).contains(&"Low=0".to_owned()));
}
