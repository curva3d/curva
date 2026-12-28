//! A run of points after a step of the command's own (a choice or a typed number, the first
//! `answered` values): each point is matched to its own step, so Enter is asked at the step that
//! can take it.

use super::*;

fn context(values: &[Value]) -> Context<'_> {
    static DOC: std::sync::OnceLock<Document> = std::sync::OnceLock::new();
    Context {
        doc: DOC.get_or_init(Document::default),
        values,
        mode: None,
        command: "pointruntest",
        options: &[],
        settings: &[],
        plane: None,
        held: None,
        previewing: false,
        default_toggle: |_, _| None,
        answered: 0,
        cursor: None,
        set_aside: &[],
        flipped: &[],
        default_number: |_, _, _| None,
    }
}

fn steps_after_one(values: &[Value]) -> Vec<StepDef> {
    point_run_after(&context(values), 1, "first", "next", "more", 1)
}

#[test]
fn the_first_point_after_a_choice_is_asked_as_the_first_point() {
    // The choice answered its own step: the run asks for the first point, once.
    let steps = steps_after_one(&[Value::Number(3.0)]);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].prompt, "first");
}

#[test]
fn enter_is_asked_at_the_step_after_one_point_after_a_choice() {
    let steps = steps_after_one(&[Value::Number(3.0), Value::Point([1.0, 2.0, 0.0])]);
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].prompt, "first");
    assert_eq!(steps[1].prompt, "more");
    assert!(steps[1].optional);
}

#[test]
fn an_enter_after_points_after_a_choice_ends_the_run() {
    let steps = steps_after_one(&[
        Value::Number(3.0),
        Value::Point([1.0, 2.0, 0.0]),
        Value::Empty,
    ]);
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[1].prompt, "next");
}
