//! The close check: closing the window with unsaved changes asks first (#996).

use super::*;
use crate::close_prompt::Closing;

/// Draws a line, asks to close, and reads that the window is held with its question; Escape keeps
/// the model, and `New` asks too.
pub(super) fn closing() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Line"),
        Step::Command("0,0"),
        Step::Command("1000,0"),
        Step::Wait(SETTLE),
        Step::Do("ask the window to close", ask_to_close),
        Step::Wait(SETTLE),
        Step::Check("C1 close with unsaved changes asks first", asking),
        Step::Picture("close-asks.png"),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Check("C2 Escape keeps the window and the model", kept),
        Step::Command("New"),
        Step::Wait(SETTLE),
        Step::Check("C3 New asks to save first", new_asks),
        Step::Picture("new-asks.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

fn ask_to_close(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    Ok(format!("objects {}", c.doc.state().objects.len()))
}

fn asking(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let state = c.window_closing;
    verdict(state == Closing::Asking, format!("closing {state:?}"))
}

fn kept(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let (state, objects) = (c.window_closing, c.doc.state().objects.len());
    verdict(
        state == Closing::Idle && objects == 1,
        format!("closing {state:?}, objects {objects}"),
    )
}

fn new_asks(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let (running, objects) = (c.processor.is_running(), c.doc.state().objects.len());
    verdict(
        running && objects == 1,
        format!("command waiting {running}, objects {objects}"),
    )
}
