//! Waiting a frame at a time for what the app's own clock decides: `Step::WaitUntil`.

use super::*;

/// Runs one [`Step::WaitUntil`]: `act` is asked every frame until it returns Ok, and is reported
/// as failed once `frames` frames have passed without it. Returns whether the next step may run
/// in this frame.
pub(super) fn wait_until(
    c: &mut Curva,
    ui: &egui::Ui,
    run: &mut UiChecks,
    name: &'static str,
    act: Act,
    frames: u32,
) -> bool {
    match act(c, ui, run) {
        Ok(measured) => {
            let waited = std::mem::take(&mut run.waited);
            let measured = format!("waited {waited} frame(s): {measured}");
            run.report(false, name, Ok(measured));
            true
        }
        Err(measured) if run.waited >= frames => {
            run.waited = 0;
            let why = format!("not within {frames} frames: {measured}");
            run.report(true, name, Err(why));
            true
        }
        Err(_) => {
            run.waited += 1;
            // The same step is tried again next frame.
            run.next -= 1;
            run.wait = 0;
            false
        }
    }
}
