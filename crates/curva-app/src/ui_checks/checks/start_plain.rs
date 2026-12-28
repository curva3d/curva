//! A plain start, with no click first: the first keys typed reach the command line, and the
//! window is still at the end, with nothing else on screen to change.

use super::*;

pub(super) fn start_plain() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Type("box"),
        Step::Check(
            "1 typed on a plain start, with no click first: the command line reads box",
            command_line_reads_lower_box,
        ),
        Step::Escape,
        Step::Wait(2),
    ]
}

fn command_line_reads_lower_box(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    verdict(
        c.typed == "box",
        format!("command line reads {:?}", c.typed),
    )
}
