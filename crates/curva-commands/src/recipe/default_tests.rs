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

    fn default_number(
        _doc: &Document,
        _values: &[Value],
        _options: &RunOptions<'_>,
        option: &str,
    ) -> Option<f64> {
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
        settings: &[],
        plane: None,
        held: None,
        previewing: false,
        answered: values.len(),
        cursor: None,
        set_aside: &[],
        flipped: &[],
        default_number: Starts::default_number,
        reading: None,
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
        reading: None,
        ..context(&doc, &[])
    };
    assert_eq!(cx.number("Size"), 1.0);
}

/// A recipe whose background spins until it is stopped, and records that it ended.
#[derive(Default)]
struct Spins;

static SPINS_ENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Recipe for Spins {
    const NAME: &'static str = "spinstest";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::number("prompt.offsetsrf.distance")]
    }

    fn make(&self, _cx: &Context<'_>) -> Result<Made, Message> {
        Ok(Made::default())
    }

    fn background(&self, _cx: &Context<'_>) -> Option<Background> {
        Some(Box::new(|_cx, stopping| {
            while !stopping() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            SPINS_ENDED.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(Made::default())
        }))
    }
}

#[test]
fn a_stopped_background_job_ends_soon_and_changes_nothing() {
    use crate::{Answer, Command, Step};
    let mut doc = Document::default();
    let before = doc.state().clone();
    let mut command = super::run::RecipeCommand::<Spins>::default();
    let Step::Working(working) = command.step(&mut doc, Some(Answer::Number(3.0))) else {
        panic!("the work should be on its own thread");
    };
    working.job.stop();
    let started = std::time::Instant::now();
    while !SPINS_ENDED.load(std::sync::atomic::Ordering::SeqCst) {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "the stopped job did not end"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(doc.state(), &before, "a stopped job changes nothing");
}

#[test]
fn run_options_give_the_number_last_typed_or_the_one_held() {
    let answers = [
        Settings {
            mode: None,
            options: vec![("Height", "2000".to_owned())],
        },
        Settings {
            mode: None,
            options: vec![("Height", "3000".to_owned())],
        },
    ];
    let typed = RunOptions {
        settings: &answers,
        held: None,
    };
    assert_eq!(typed.number("Height"), Some(3000.0));
    assert_eq!(typed.number("Steps"), None);
    let held = RunOptions {
        settings: &answers,
        held: Some(("Height", 2500.0)),
    };
    assert_eq!(held.number("Height"), Some(2500.0));
}
