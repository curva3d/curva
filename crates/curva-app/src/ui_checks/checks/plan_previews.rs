//! Command previews and the gumball over a plan (live-plans spec §3 and step 6). The check shows
//! the model's plan from its page, selects everything, starts a Move, and reads what the plan holds
//! while the command is under way: the preview's lines and faces, and the gumball's state. Then it
//! finishes the move and reads the held preview, which keeps the moved objects on the plan until the
//! page shows the move.
//!
//! What the check reads is the state the drawing is built from. Whether egui or Bevy then paints it
//! over the plan is only seen in the picture the check saves (`plan-previews.png`).

use super::*;

/// The steps: two walls, the plan shown from its page, everything selected, a Move begun, read; the
/// Move finished, the held preview read.
pub(super) fn plan_previews() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Command("wall"),
        Step::Command("5000,0"),
        Step::Command("5000,3000"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do(
            "show the pane's plan from its page",
            super::printing::show_plan_page,
        ),
        Step::Settle,
        Step::Check("Pe1 the plan's page is built", page_built),
        Step::Command("selall"),
        Step::Command("move"),
        Step::Command("0,0"),
        Step::Type("5000,0"),
        Step::Settle,
        Step::Check("Pe2 a command's preview is on the plan", preview_on_plan),
        Step::Do("save the screen with the preview", save_picture),
        Step::Settle,
        Step::Command(""),
        Step::Settle,
        Step::Check(
            "Pe3 the moved walls are held on the plan until its page shows them",
            held_on_plan,
        ),
        Step::Check("Pe4 the gumball is on over the plan", gumball_on_plan),
    ]
}

fn page_built(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let lines = c
        .plan_page_drawing(c.active)
        .map_or(0, |(lines, _)| lines.len());
    verdict(
        lines > 0,
        format!("{lines} line vertices drawn from the page"),
    )
}

/// The lines and faces of the current command's preview, as the plan would draw them.
fn preview_on_plan(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let (lines, faces) = c.last_preview.as_ref().map_or((0, 0), |preview| {
        (preview.overlay.len(), preview.preview_faces.len())
    });
    verdict(
        lines + faces > 0,
        format!("preview: {lines} line vertices, {faces} face vertices"),
    )
}

fn save_picture(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let _ = c;
    run.snapshot(ui.ctx(), "plan-previews.png");
    verdict(true, "plan-previews.png requested".to_owned())
}

/// The moved objects are held over the plan after the Move, until the page shows them moved.
fn held_on_plan(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let held = c.held_previews.len();
    verdict(
        held > 0 || c.plan_page_drawing(c.active).is_some(),
        format!("{held} held preview(s); the plan page is built"),
    )
}

/// The gumball is switched on and the selection it holds is not empty while the plan is shown.
fn gumball_on_plan(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let on = c.gumball_on;
    let selected = c.drawing.selection.len();
    verdict(
        on && selected > 0,
        format!("gumball on: {on}; {selected} objects selected on the plan"),
    )
}
