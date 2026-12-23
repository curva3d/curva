//! A number option's starting value from the model (`Recipe::default_number`): it is the value
//! until one is typed, and a value remembered for the document wins over it.

use super::*;

/// One number option whose starting value from the model is 7, whatever its own is.
#[derive(Default)]
struct Starts;

impl Recipe for Starts {
    const NAME: &'static str = "startstest";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::number("Size", 1.0)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        Vec::new()
    }

    fn default_number(_doc: &Document, _values: &[Value], option: &str) -> Option<f64> {
        (option == "Size").then_some(7.0)
    }

    fn make(&self, _cx: &Context<'_>) -> Result<Made, Message> {
        Ok(Made::default())
    }
}

fn context<'a>(doc: &'a Document, values: &'a [Value]) -> Context<'a> {
    Context {
        doc,
        values,
        mode: None,
        command: Starts::NAME,
        options: Starts::OPTIONS,
        plane: None,
        held: None,
        previewing: false,
        answered: values.len(),
        cursor: None,
        set_aside: &[],
        answered_by_selection: false,
        flipped: &[],
        default_number: Starts::default_number,
    }
}

#[test]
fn the_starting_value_from_the_model_is_the_number_until_one_is_typed() {
    let mut doc = Document::default();
    assert_eq!(context(&doc, &[]).number("Size"), 7.0);
    doc.remember("startstest.size", 3.0);
    assert_eq!(context(&doc, &[]).number("Size"), 3.0);
}

#[test]
fn a_recipe_that_gives_no_starting_value_keeps_the_option_default() {
    // A recipe that does not say a starting value: its option's own default stands.
    #[derive(Default)]
    struct Plain;
    impl Recipe for Plain {
        const NAME: &'static str = "plaintest";
        const OPTIONS: &'static [OptionDef] = &[OptionDef::number("Size", 1.0)];
        fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
            Vec::new()
        }
        fn make(&self, _cx: &Context<'_>) -> Result<Made, Message> {
            Ok(Made::default())
        }
    }
    let doc = Document::default();
    let cx = Context {
        command: Plain::NAME,
        options: Plain::OPTIONS,
        default_number: Plain::default_number,
        ..context(&doc, &[])
    };
    assert_eq!(cx.number("Size"), 1.0);
}
