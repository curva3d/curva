//! The start-up smoke check: an empty start, the first changes to a model, sheets, a save and a
//! reopen, and a close. It has no pictures and no timing; a panic anywhere fails the run.

use super::*;

/// Empty start, then a wall and a door made with commands while no sheet exists, a move undone,
/// a sheet added and left, the file saved and opened again, and the window closed.
pub(super) fn startup_smoke() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Wait(6),
        Step::Command("Door"),
        Step::Command("2000,300"),
        Step::Wait(6),
        Step::Command("Undo"),
        Step::Wait(6),
        Step::Command("Layout"),
        Step::Wait(SETTLE),
        Step::Escape,
        Step::Wait(6),
        Step::Do("save the model", save_smoke_file),
        Step::Wait(6),
        Step::Do("open the file again", open_smoke_file),
        Step::Wait(SETTLE),
        Step::Check("S1 the reopened model has objects", reopened),
        Step::Do("ask the window to close", close_window),
        Step::Wait(SETTLE),
    ]
}

fn save_smoke_file(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let path = run.folder.join("smoke.curva");
    c.processor.submit(&mut c.doc, "Save");
    c.processor
        .submit(&mut c.doc, &format!("\"{}\"", path.display()));
    verdict(path.exists(), format!("saved {}", path.display()))
}

fn open_smoke_file(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let path = run.folder.join("smoke.curva");
    c.open_for_benchmark(&path);
    Ok(format!("opened {}", path.display()))
}

fn reopened(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    verdict(objects > 0, format!("objects {objects}"))
}

fn close_window(_c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    Ok("close sent".to_owned())
}
