//! More selection checks: Shift adds to the selection, Ctrl takes away, and an object on a locked
//! layer cannot be picked. (Escape during a window drag is not asserted: Rhino's behaviour is not
//! confirmed here.)

use super::*;

const LEFT_EDGE_A: [f64; 3] = [1000.0, 0.0, 0.0];
const LEFT_EDGE_B: [f64; 3] = [3000.0, 500.0, 0.0];

pub(super) fn selection_more() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("M0 add two rectangles, none selected", add_two),
        Step::Do("frame the view on both", frame_both),
        Step::Wait(SETTLE),
        Step::Click(Spot::Model(VIEW, LEFT_EDGE_A), false),
        Step::Wait(SETTLE),
        Step::Do("M1 Shift-click the second rectangle's edge", shift_click_b),
        Step::Wait(SETTLE),
        Step::Check("M1 Shift adds: both rectangles are selected", both_selected),
        Step::Do("M2 Ctrl-click the first rectangle's edge", ctrl_click_a),
        Step::Wait(SETTLE),
        Step::Check(
            "M2 Ctrl takes away: only the second is selected",
            only_b_selected,
        ),
        Step::Do("M3 clear the selection", clear_selection),
        Step::Wait(SETTLE),
        Step::Do(
            "M5 clear, then lock the first rectangle's layer",
            lock_layer_of_a,
        ),
        Step::Wait(SETTLE),
        Step::Click(Spot::Model(VIEW, LEFT_EDGE_A), false),
        Step::Wait(SETTLE),
        Step::Check(
            "M5 an object on a locked layer cannot be picked",
            nothing_selected_more,
        ),
    ]
}

fn add_two(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let a = c.doc.add(rectangle()?);
    let b = c.doc.add(rectangle()?.translated([3000.0, 0.0, 0.0]));
    run.ids = vec![a, b];
    Ok(format!("rectangles {a} and {b} added"))
}

fn frame_both(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    frame_rectangle(c, ui, run)
}

/// Pushes a click at `spot` with `modifiers` held, one event per frame, as the harness does.
fn modified_click(
    c: &mut Curva,
    ui: &egui::Ui,
    run: &mut UiChecks,
    spot: Spot,
    modifiers: egui::Modifiers,
) -> Result<String, String> {
    let at = c
        .resolve(ui.ctx(), spot)
        .ok_or("the spot is not on screen")?;
    run.timed.push((0, egui::Event::PointerMoved(at)));
    run.timed.push((
        1,
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
        },
    ));
    run.timed.push((
        3,
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers,
        },
    ));
    Ok(format!("clicked {at:?} with {modifiers:?}"))
}

fn shift_click_b(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    modified_click(
        c,
        ui,
        run,
        Spot::Model(VIEW, LEFT_EDGE_B),
        egui::Modifiers::SHIFT,
    )
}

fn ctrl_click_a(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    modified_click(
        c,
        ui,
        run,
        Spot::Model(VIEW, LEFT_EDGE_A),
        egui::Modifiers::COMMAND,
    )
}

fn both_selected(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let s = c.doc.selection().to_vec();
    verdict(
        run.ids.iter().all(|id| s.contains(id)) && s.len() == 2,
        format!("selected {s:?}, objects {:?}", run.ids),
    )
}

fn only_b_selected(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let s = c.doc.selection().to_vec();
    verdict(
        s == vec![run.ids[1]],
        format!("selected {s:?}, second {}", run.ids[1]),
    )
}

fn clear_selection(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.doc.select(&[]);
    Ok("cleared".to_owned())
}

fn nothing_selected_more(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let n = c.doc.selection().len();
    verdict(n == 0, format!("{n} selected"))
}

fn lock_layer_of_a(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    c.doc.select(&[]);
    // The current layer cannot be locked, as in Rhino, so A moves to another layer, which is
    // made current only to be left behind.
    let other = c.doc.add_layer("Locked test".to_owned());
    c.doc.move_to_layer(&[run.ids[0]], other);
    c.doc
        .set_current_layer(c.doc.layers().first().map_or(0, |l| l.id));
    c.doc.set_layer_locked(other, true);
    let locked = c.doc.layers().iter().any(|l| l.id == other && l.locked);
    verdict(locked, format!("layer {other} locked: {locked}"))
}
