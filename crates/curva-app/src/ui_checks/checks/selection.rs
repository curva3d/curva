//! Selection checks: a click on an object's edge selects it, a click on empty space clears the
//! selection, and a window drag around an object selects it.

use super::*;

pub(super) fn selection() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do(
            "S0 add a closed rectangle, not selected",
            add_unselected_rectangle,
        ),
        Step::Do("frame the view on it", frame_rectangle),
        Step::Wait(SETTLE),
        Step::Click(Spot::Model(VIEW, [1000.0, 0.0, 0.0]), false),
        Step::Wait(SETTLE),
        Step::Check(
            "S1 a click on the rectangle's edge selects it",
            rectangle_selected,
        ),
        Step::Click(Spot::Pane(VIEW, 0.02, 0.02), false),
        Step::Wait(SETTLE),
        Step::Check(
            "S2 a click on empty space clears the selection",
            nothing_selected,
        ),
        Step::Drag(
            Spot::Pane(VIEW, 0.115, 0.02),
            Spot::Pane(VIEW, 0.97, 0.95),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "S3 a window drag around the rectangle selects it",
            rectangle_selected,
        ),
        Step::Picture("selection-window.png"),
    ]
}

fn add_unselected_rectangle(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let id = c.doc.add(rectangle()?);
    run.ids = vec![id];
    Ok(format!("rectangle {id} added"))
}

fn rectangle_selected(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let selected = c.doc.selection().to_vec();
    verdict(
        run.ids.iter().all(|id| selected.contains(id)) && !selected.is_empty(),
        format!("selected {selected:?}, rectangle {:?}", run.ids),
    )
}

fn nothing_selected(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let n = c.doc.selection().len();
    verdict(n == 0, format!("{n} selected"))
}
