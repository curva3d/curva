//! Dragging a selected object by its own line moves it (sheet and model), one undo step.

use super::*;

pub(super) fn move_line() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a rectangle and frame it", add_and_frame),
        Step::Wait(SETTLE),
        Step::Click(Spot::Model(VIEW, [0.0, 300.0, 0.0]), false),
        Step::Wait(SETTLE),
        Step::Drag(
            Spot::Model(VIEW, [0.0, 300.0, 0.0]),
            Spot::Model(VIEW, [400.0, 300.0, 0.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "M1 dragging a selected object by its line moves it",
            moved_right,
        ),
        Step::Picture("move-model.png"),
        Step::Command("Undo"),
        Step::Wait(SETTLE),
        Step::Check("M2 one undo puts it back", back_at_zero),
        Step::Click(Spot::Model(VIEW, [0.0, 300.0, 0.0]), false),
        Step::Wait(SETTLE),
        Step::Check(
            "M3 a plain click on a selected line keeps it selected and moves nothing",
            still_selected_and_still,
        ),
    ]
}

fn add_and_frame(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let id = c.doc.add(rectangle()?);
    c.frame_all([-500.0, -500.0, 0.0], [2500.0, 1500.0, 0.0]);
    Ok(format!("rectangle {id}"))
}

fn moved_right(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let low = c
        .doc
        .state()
        .objects
        .iter()
        .filter_map(|o| o.curve())
        .filter_map(|k| k.sample().ok())
        .flatten()
        .map(|p| p[0])
        .fold(f64::INFINITY, f64::min);
    verdict(low > 100.0, format!("lowest x now {low}"))
}

fn back_at_zero(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let low = c
        .doc
        .state()
        .objects
        .iter()
        .filter_map(|o| o.curve())
        .filter_map(|k| k.sample().ok())
        .flatten()
        .map(|p| p[0])
        .fold(f64::INFINITY, f64::min);
    verdict(
        (low - 0.0).abs() < 1e-6,
        format!("lowest x after undo {low}"),
    )
}

fn still_selected_and_still(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let low = c
        .doc
        .state()
        .objects
        .iter()
        .filter_map(|o| o.curve())
        .filter_map(|k| k.sample().ok())
        .flatten()
        .map(|p| p[0])
        .fold(f64::INFINITY, f64::min);
    let selected = c.doc.selection().len();
    verdict(
        (low - 0.0).abs() < 1e-6 && selected == 1,
        format!("lowest x {low}, selected {selected}"),
    )
}
