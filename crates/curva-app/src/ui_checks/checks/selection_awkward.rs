//! Selection on awkward models: objects on a hidden layer and on a locked layer must not be
//! picked by a click or by a window around them.

use super::*;

const EDGE: [f64; 3] = [1000.0, 0.0, 0.0];

pub(super) fn selection_awkward() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("A0 add a rectangle on a second layer", add_on_second_layer),
        Step::Do("frame the view on it", frame_it),
        Step::Wait(SETTLE),
        Step::Do("A1 hide the second layer", hide_second),
        Step::Wait(SETTLE),
        Step::Click(Spot::Model(VIEW, EDGE), false),
        Step::Wait(SETTLE),
        Step::Check(
            "A1 a click on a hidden object's edge selects nothing",
            nothing_selected,
        ),
        Step::Drag(
            Spot::Pane(VIEW, 0.115, 0.02),
            Spot::Pane(VIEW, 0.97, 0.95),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "A1 a window around a hidden object selects nothing",
            nothing_selected,
        ),
        Step::Do("A2 show it again and lock it", show_and_lock),
        Step::Wait(SETTLE),
        Step::Click(Spot::Model(VIEW, EDGE), false),
        Step::Wait(SETTLE),
        Step::Check(
            "A2 a click on a locked object's edge selects nothing",
            nothing_selected,
        ),
        Step::Drag(
            Spot::Pane(VIEW, 0.115, 0.02),
            Spot::Pane(VIEW, 0.97, 0.95),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "A2 a window around a locked object selects nothing",
            nothing_selected,
        ),
    ]
}

fn add_on_second_layer(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let first = c.doc.layers().first().map_or(0, |l| l.id);
    let second = c.doc.add_layer("Awkward".to_owned());
    c.doc.set_current_layer(second);
    let id = c.doc.add(rectangle()?);
    c.doc.set_current_layer(first);
    c.doc.move_to_layer(&[id], second);
    run.ids = vec![id, second];
    Ok(format!("rectangle {id} on layer {second}"))
}

fn frame_it(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    frame_rectangle(c, ui, run)
}

fn hide_second(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    c.doc.set_layer_visible(run.ids[1], false);
    Ok("hidden".to_owned())
}

fn show_and_lock(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    c.doc.set_layer_visible(run.ids[1], true);
    c.doc.set_layer_locked(run.ids[1], true);
    Ok("shown and locked".to_owned())
}

fn nothing_selected(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let n = c.doc.selection().len();
    verdict(n == 0, format!("{n} selected"))
}
