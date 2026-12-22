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

/// Closing a model whose file another program changed: the question appears, Cancel keeps the
/// window open with the work in it, and the other program's file is left as it is.
pub(super) fn closing_changed() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("save the model to a file", save_to_file),
        Step::Command("Line"),
        Step::Command("0,0"),
        Step::Command("1000,0"),
        Step::Wait(SETTLE),
        Step::Do("another program changes the file", change_file),
        Step::Do("ask the window to close", ask_to_close),
        Step::Wait(SETTLE),
        Step::Check("C4 close with unsaved changes asks first", asking),
        Step::Do("choose Save in the close question", choose_save),
        Step::Wait(SETTLE),
        Step::Check("C5 Save asks about the changed file", changed_question),
        Step::Picture("close-changed-asks.png"),
        Step::Command("Cancel"),
        Step::Wait(SETTLE),
        Step::Check("C6 Cancel keeps the window and the work", cancel_kept),
    ]
}

fn changed_file(run: &UiChecks) -> std::path::PathBuf {
    run.folder.join("changed.curva")
}

fn save_to_file(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let path = changed_file(run);
    c.doc.save(&path).map_err(|e| e.to_string())?;
    Ok(format!("saved to {}", path.display()))
}

fn change_file(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    std::fs::write(changed_file(run), b"another program's work").map_err(|e| e.to_string())?;
    Ok("file written by another program".to_owned())
}

fn choose_save(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    // What the close question's Save button does.
    c.window_closing = Closing::Saving;
    c.processor.submit(&mut c.doc, "save");
    Ok(format!("command waiting {}", c.processor.is_running()))
}

fn changed_question(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let (waiting, state) = (
        c.processor.waiting_on_overwrite_question(),
        c.window_closing,
    );
    verdict(
        waiting && state == Closing::Saving,
        format!("question shown {waiting}, closing {state:?}"),
    )
}

fn cancel_kept(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let state = c.window_closing;
    let objects = c.doc.state().objects.len();
    let bytes = std::fs::read(changed_file(run)).unwrap_or_default();
    verdict(
        state == Closing::Idle && objects == 1 && bytes == b"another program's work",
        format!(
            "closing {state:?}, objects {objects}, file kept {}",
            bytes == b"another program's work"
        ),
    )
}
