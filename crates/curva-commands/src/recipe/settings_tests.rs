//! Each answer keeps the option values it was given with (`Context::setting_at`): an option
//! changed after one point does not change that point's record, undo drops the record with its
//! answer, and a command run again starts from the values then, not from an earlier run's records.

use super::*;
use std::cell::RefCell;

const FLAG: &str = "Flag";

thread_local! {
    /// What the probe's `make` saw: each answer's `Flag` record, as the command finished.
    static SEEN: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
}

/// Three points, with a `Flag` toggle and `Undo` offered at each: the make records each answer's
/// `Flag` as it stood then.
#[derive(Default)]
struct Probe;

impl Recipe for Probe {
    const NAME: &'static str = "settingsprobe";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(FLAG, false), OptionDef::undo()];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        (0..3)
            .map(|_| StepDef::point("prompt.sphere.centre").offering(&[FLAG, "Undo"]))
            .collect()
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let seen = (0..cx.values.len())
            .map(|i| cx.setting_at(i, FLAG).map(str::to_owned))
            .collect();
        SEEN.with(|s| *s.borrow_mut() = seen);
        Ok(Made::default())
    }
}

/// The records the last command's make saw, with `Yes`/`No` for each answer.
fn seen() -> Vec<Option<String>> {
    SEEN.with(|s| s.borrow().clone())
}

fn yes_no(values: &[&str]) -> Vec<Option<String>> {
    values.iter().map(|v| Some((*v).to_owned())).collect()
}

/// Gives each answer in order to a new run of the probe.
fn run(doc: &mut Document, answers: Vec<Answer>) {
    let mut command = RecipeCommand::<Probe>::default();
    command.step(doc, None);
    for answer in answers {
        command.step(doc, Some(answer));
    }
}

#[test]
fn an_option_changed_between_two_points_is_kept_by_each_point_as_it_was() {
    // The first point with Flag No, then Flag is chosen, and the next two points take Yes.
    let mut doc = Document::default();
    run(
        &mut doc,
        vec![
            Answer::Point([0.0; 3]),
            Answer::Option(FLAG),
            Answer::Point([1.0, 0.0, 0.0]),
            Answer::Point([2.0, 0.0, 0.0]),
        ],
    );
    assert_eq!(seen(), yes_no(&["No", "Yes", "Yes"]));
}

#[test]
fn undo_across_a_change_drops_the_undone_point_and_keeps_the_rest_aligned() {
    // Point 1 with Flag Yes is undone; Flag is then chosen back to No, and the two points that
    // follow take No. Had the undone record stayed, the second point's record would be Yes.
    let mut doc = Document::default();
    run(
        &mut doc,
        vec![
            Answer::Point([0.0; 3]),
            Answer::Option(FLAG),
            Answer::Point([1.0, 0.0, 0.0]),
            Answer::Option("Undo"),
            Answer::Option(FLAG),
            Answer::Point([2.0, 0.0, 0.0]),
            Answer::Point([3.0, 0.0, 0.0]),
        ],
    );
    assert_eq!(seen(), yes_no(&["No", "No", "No"]));
}

#[test]
fn a_command_run_again_starts_from_the_values_then_not_from_the_earlier_run() {
    // The first run ends with its first point at No. Flag, remembered as Yes, is what the second
    // run starts from, so its first point is Yes: not the earlier run's record.
    let mut doc = Document::default();
    run(
        &mut doc,
        vec![
            Answer::Point([0.0; 3]),
            Answer::Option(FLAG),
            Answer::Point([1.0, 0.0, 0.0]),
            Answer::Point([2.0, 0.0, 0.0]),
        ],
    );
    assert_eq!(seen(), yes_no(&["No", "Yes", "Yes"]));
    run(
        &mut doc,
        vec![
            Answer::Point([0.0; 3]),
            Answer::Point([1.0, 0.0, 0.0]),
            Answer::Point([2.0, 0.0, 0.0]),
        ],
    );
    assert_eq!(seen(), yes_no(&["Yes", "Yes", "Yes"]));
}
